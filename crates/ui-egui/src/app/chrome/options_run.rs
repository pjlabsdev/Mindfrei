//! Auswahlen aus Galerien und Menüs ausführen und ihren Zustand abfragen.

use super::options::{action, Do};
use super::*;
use mindfrei_core::look::ArrowLook;
use serde_json::Value;

impl Mindfrei {
    /// Auswahl aus einer Galerie oder einem Menü ausführen; `false`: nicht zuständig.
    pub(in crate::app) fn run_option(&mut self, id: &str) -> bool {
        let Some(what) = action(id) else { return false };
        match what {
            Do::Sel(cmd @ "node.changeCase", p) => self.exec_sel_or(id, cmd, p.clone(), "Der Text ist schon so geschrieben"),
            Do::Sel(cmd, p) => self.exec_sel(cmd, p.clone()),
            Do::Map(cmd, p) => {
                self.commit_edit();
                self.exec(cmd, p.clone());
            }
            Do::Fit(cmd, p) if *cmd == "view.showLevel" => {
                self.commit_edit();
                self.fold_by(cmd, p.clone());
            }
            Do::Fit(cmd, p) => {
                self.commit_edit();
                self.exec(cmd, p.clone());
                self.fit_next = true;
            }
            Do::Picture(cmd, p) => {
                if self.targets().iter().any(|&i| self.s.map.nodes[i].image.is_some()) {
                    self.exec_sel(cmd, p.clone());
                } else {
                    self.refuse(gates::name_of(id), gates::NO_PICTURE);
                }
            }
            Do::Relation(p) => {
                if let Some(i) = self.need_arrow(id) {
                    let mut p = p.clone();
                    p["index"] = json!(i);
                    self.exec("arrow.style", p);
                }
            }
            Do::Cells(cmd, p) => {
                if self.has_table(id) {
                    self.exec_cells(cmd, p.clone());
                }
            }
            Do::Own => return self.run_switch(id),
        }
        true
    }

    /// Ist eine Tabelle gewählt? Sonst sagt ein Hinweis, was dem Befehl fehlt.
    fn has_table(&mut self, id: &str) -> bool {
        let ok = self.table_target().is_some();
        if !ok {
            self.refuse(gates::name_of(id), gates::NO_TABLE);
        }
        ok
    }

    /// Ausgewählte Beziehung; sonst sagt ein Hinweis, was dem Befehl fehlt.
    fn need_arrow(&mut self, id: &str) -> Option<usize> {
        let i = self.picked_arrow();
        if i.is_none() {
            self.refuse(gates::name_of(id), gates::NO_RELATION);
        }
        i
    }

    /// Schritte an der ausgewählten Beziehung
    fn relation_step(&mut self, id: &str, what: &str) {
        let Some(i) = self.need_arrow(id) else { return };
        let lk = ArrowLook::of(&self.s.map.arrows[i]);
        match what {
            "tip.start" => drop(self.exec("arrow.style", json!({"index": i, "start": !lk.start}))),
            "tip.end" => drop(self.exec("arrow.style", json!({"index": i, "end": !lk.end}))),
            "resetBend" => {
                if self.s.map.arrows[i].bend.is_some() {
                    self.exec("arrow.set", json!({"index": i, "bend": null}));
                }
                if !lk.via.is_empty() {
                    self.exec("arrow.style", json!({"index": i, "via": null}));
                }
            }
            "waypoint" => self.add_waypoint(i, None),
            "waypointClear" => drop(self.exec("arrow.style", json!({"index": i, "via": null}))),
            "reverse" => self.reverse_arrow(i),
            _ => self.remove_arrow(i),
        }
    }

    fn run_switch(&mut self, id: &str) -> bool {
        let st = self.s.map.style.clone();
        let ps = self.page_setup();
        let paper = |app: &mut Self, p: Value| {
            app.exec("style.paper", p);
        };
        match id {
            "style.coloredLines" => drop(self.exec("style.set", json!({"coloredLines": !st.colored_lines}))),
            "style.rainbow" => drop(self.exec("style.set", json!({"rainbow": !st.rainbow}))),
            "style.handDrawn" => drop(self.exec("style.canvas", json!({"handDrawn": !st.hand_drawn}))),
            "style.watermark.none" => drop(self.exec("style.set", json!({"watermark": null}))),
            "page.fitOne" => {
                paper(self, json!({"fitOne": !ps.fit_one}));
                self.fit_next = true;
            }
            "page.fitWidth" => {
                paper(self, json!({"fitWidth": !ps.fit_width}));
                self.fit_next = true;
            }
            "page.printColor" => paper(self, json!({"printColor": !ps.background})),
            "page.guide.margin" => paper(self, json!({"guides": {"margin": !ps.guides.margin}})),
            "page.guide.breaks" => paper(self, json!({"guides": {"breaks": !ps.guides.breaks}})),
            "page.guide.info" => paper(self, json!({"guides": {"info": !ps.guides.info}})),
            "page.close" => self.close_page_tools(),
            "titleBlock.filing" => paper(self, json!({"frame": {"filing": !ps.frame.filing}})),
            "titleBlock.zones" => paper(self, json!({"frame": {"zones": !ps.frame.zones}})),
            "titleBlock.toggle" => {
                self.commit_tb_edit();
                self.exec_sheet("style.paper", json!({"titleBlock": {"on": !ps.title_block.on}}));
            }
            "titleBlock.auto" => paper(self, json!({"titleBlock": {"autoLayout": true}})),
            "titleBlock.close" => self.close_title_block(),
            _ => {
                if let Some(w) = id.strip_prefix("style.watermark.") {
                    self.exec("style.set", json!({"watermark": crate::i18n::tr(w)}));
                } else if let Some(slot) = id.strip_prefix("page.number.") {
                    let at = (slot.starts_with("bottom"), slot.rsplit('.').next().and_then(|i| i.parse().ok()).unwrap_or(1));
                    let total = ps.header.iter().chain(&ps.footer).any(|t| t.contains("{seiten}"));
                    let p = self.page_number_params(Some(at), total);
                    paper(self, p);
                } else if let Some(what) = id.strip_prefix("titleBlock.field") {
                    self.field_step(what);
                } else if let Some(what) = id.strip_prefix("arrow.") {
                    self.relation_step(id, what);
                } else if let Some(q) = id.strip_prefix("table.quick.") {
                    self.quick_table(q);
                } else if let Some(which) = id.strip_prefix("table.border.") {
                    if self.has_table(id) {
                        self.set_border(id, which);
                    }
                } else if let Some(key) = id.strip_prefix("table.option.") {
                    if self.has_table(id) {
                        let on = self.table_option(key);
                        let id = self.table_target().map(|t| t.0);
                        self.exec("table.style", json!({"id": id, key: !on}));
                    }
                } else {
                    return false;
                }
            }
        }
        true
    }

    fn table_option(&self, key: &str) -> bool {
        let Some(o) = self.table_target().and_then(|t| self.table_of(t.0)).map(|t| t.fmt.options) else { return false };
        match key {
            "header" => o.header,
            "total" => o.total,
            "bandRows" => o.band_rows,
            "bandCols" => o.band_cols,
            "firstCol" => o.first_col,
            _ => o.last_col,
        }
    }

    /// Schritte am gewählten Feld des Schriftkopfs, auch für das Register Schriftkopf.
    pub(in crate::app) fn field_step(&mut self, what: &str) {
        let tb = self.page_setup().title_block;
        let n = tb.fields.len();
        let sel = self.tb_sel.filter(|&i| i < n);
        if what == "Add" {
            if n >= crate::page::TITLE_BLOCK_MAX {
                return self.refuse(gates::name_of("titleBlock.fieldAdd"), gates::FIELDS_FULL);
            }
            self.commit_tb_edit();
            let at = sel.map_or(n, |i| i + 1);
            if self.exec("style.paper", json!({"titleBlock": {"add": [crate::i18n::tr("Feld").to_string(), ""], "at": at}})).is_some() {
                self.start_tb_edit(at);
            }
            return;
        }
        let id = format!("titleBlock.field{what}");
        let Some(i) = sel else {
            return self.refuse(gates::name_of(&id), gates::NO_FIELD);
        };
        let to = match what {
            "Edit" => return self.start_tb_edit(i),
            "Remove" if n > 1 => {
                self.tb_edit = None;
                self.exec("style.paper", json!({"titleBlock": {"remove": i}}));
                self.tb_sel = Some(i.min(n - 2));
                return;
            }
            "Big" => {
                self.commit_tb_edit();
                let big = tb.spans().get(i).is_some_and(|c| c.big);
                self.exec("style.paper", json!({"titleBlock": {"set": {"index": i, "big": !big}}}));
                return;
            }
            "Forward" if i > 0 => i - 1,
            "Back" if i + 1 < n => i + 1,
            _ => {
                self.allowed(&id);
                return;
            }
        };
        self.commit_tb_edit();
        self.exec("style.paper", json!({"titleBlock": {"move": {"from": i, "to": to}}}));
        self.tb_sel = Some(to);
    }

    /// Gilt diese Auswahl gerade (eingerastet im Schnellzugriff)?
    pub(in crate::app) fn option_on(&self, id: &str) -> bool {
        let st = &self.s.map.style;
        let ends = |p: &str, v: &str| id.strip_prefix(p) == Some(v);
        match id {
            "style.coloredLines" => st.colored_lines,
            "style.rainbow" => st.rainbow,
            "style.handDrawn" => st.hand_drawn,
            "page.fitOne" => self.page_setup().fit_one,
            "page.fitWidth" => self.page_setup().fit_width,
            "page.printColor" => self.page_setup().background,
            "page.guide.margin" => self.page_setup().guides.margin,
            "page.guide.breaks" => self.page_setup().guides.breaks,
            "page.guide.info" => self.page_setup().guides.info,
            "titleBlock.toggle" => self.page_setup().title_block.on,
            "table.gridlines" => self.tbl.gridlines,
            "grid.print" => st.grid_setup.print,
            "style.gridSnap" => st.grid_setup.snap,
            "help.palette" => self.palette.is_some(),
            _ => {
                if let Some(key) = id.strip_prefix("table.option.") {
                    return self.table_option(key);
                }
                if let Some(what) = id.strip_prefix("arrow.") {
                    let Some(i) = self.picked_arrow() else { return false };
                    let lk = ArrowLook::of(&self.s.map.arrows[i]);
                    return match what {
                        "tip.start" => lk.start,
                        "tip.end" => lk.end,
                        _ => match what.split_once('.') {
                            Some(("shape", v)) => ribbon::LINE_SHAPES.iter().any(|s| s.1 == v && s.2 == lk.shape),
                            Some(("width", v)) => v.parse() == Ok(lk.width),
                            Some(("dash", v)) => v == lk.dash.id(),
                            _ => false,
                        },
                    };
                }
                if let Some(name) = id.strip_prefix("design.") {
                    return self.current_design().as_deref() == Some(name);
                }
                st.grid_setup.is_preset(id.strip_prefix("grid.preset.").unwrap_or_default())
                    || ends("grid.kind.", st.grid_setup.kind.id())
                    || ends("grid.anchor.", st.grid_setup.anchor.id())
                    || ends("grid.major.", &st.grid_setup.major.to_string())
                    || ends("style.shape.", st.one_shape().map_or("-", |s| s.id())) || ends("style.line.", st.line.id()) || ends("layout.kind.", st.layout.id()) || ends("style.texture.", st.texture.as_deref().unwrap_or("-"))
            }
        }
    }
}
