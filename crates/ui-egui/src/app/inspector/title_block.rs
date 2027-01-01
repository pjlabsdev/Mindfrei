//! Eigenschaftsfenster, solange die Schriftkopf-Werkzeuge offen sind: gewähltes Feld,
//! alle Felder, Vorlage, Lage und Zeichnungsrahmen – wie die Formatieren-Leiste in Office.

use crate::app::sheet_ui::{SPANS, TB_SIZE_TIP};
use crate::i18n::{tr, tr_dyn};
use crate::page::{Corner, FrameKind, PageSetup, TbPages, TitleBlock, HEADER_FIELDS, TB_ROWS_MAX, TB_SIZE_MAX, TB_SIZE_MIN, TB_WIDTH_MAX, TB_WIDTH_MIN};
use crate::app::syslook::{pane_button, pane_button_if, pane_menu, popup, SysUi as _};
use super::*;
use egui::RichText;
use mindfrei_core::sheet::clean_field;

/// Feld des Schriftkopfs direkt im Dokument ändern (wie die übrigen Felder des Eigenschaftsfensters:
/// sofort gespeichert, ein Rückgängig-Schritt je Eingabe über `panel_snap`).
fn set_field(app: &mut Mindfrei, i: usize, label: Option<String>, value: Option<String>) {
    let mut ps = app.s.map.style.page.as_deref().map(PageSetup::decode).unwrap_or_default();
    let Some(f) = ps.title_block.fields.get_mut(i) else { return };
    let mut set = json!({"index": i});
    if let Some(l) = label {
        f.0 = clean_field(&l);
        set["label"] = json!(f.0);
    }
    if let Some(v) = value {
        f.1 = clean_field(&v);
        set["value"] = json!(f.1);
    }
    app.s.map.style.page = Some(ps.encode());
    app.s.rec_typed("style.paper", app.s.sel, json!({"titleBlock": {"set": set}}));
}

impl Mindfrei {
    /// Größe oder Breite live übernehmen, ein Rückgängig-Schritt je Ziehen oder Eingabe.
    fn live_title_block(&mut self, r: &egui::Response, differs: bool, ps: &PageSetup, step: serde_json::Value, change: impl FnOnce(&mut TitleBlock)) {
        self.panel_snap(r);
        if r.changed() && differs {
            let mut p = ps.clone();
            change(&mut p.title_block);
            self.s.rec_typed("style.paper", self.s.sel, json!({ "titleBlock": step }));
            self.s.map.style.page = Some(p.encode());
        }
    }

    pub(super) fn title_block_inspector(&mut self, ui: &mut egui::Ui) {
        let k = ribbon::Tok::of(self.theme());
        let ps = self.s.map.style.page.as_deref().map(PageSetup::decode).unwrap_or_default();
        let sel = self.tb_sel.filter(|&i| i < ps.title_block.fields.len());
        // Vorlage, die zur Map passt
        let dir = mindfrei_core::sheet::library_dir();
        let current = mindfrei_core::sheet::all_templates(dir.as_deref()).into_iter().find(|t| t.matches(&ps));
        let name = current.as_ref().map_or_else(|| tr("Eigene Aufteilung").to_string(), crate::app::sheet_ui::template_name);
        if pane_head(ui, "Schriftkopf", |ui| parts::card(ui, &k, k.accent, &name, tr("Vorlage"))) {
            self.show_panel = false;
        }
        scroll(ui, |ui| self.title_block_sections(ui, &k, &ps, sel));
    }

    fn title_block_sections(&mut self, ui: &mut egui::Ui, k: &ribbon::Tok, ps: &PageSetup, sel: Option<usize>) {
        let tb = &ps.title_block;
        let n = tb.fields.len();
        let spans = tb.spans();
        if pane_button(ui, None, tr("Vorlagen …")).tip(tr("Vorlagen ansehen, anwenden, umbenennen, löschen, als Standard festlegen, importieren und exportieren")).clicked() {
            self.commit_tb_edit();
            self.open_sheet_manager(None);
        }
        ui.add_space(4.0);

        // gewähltes Feld
        section(ui, "Gewähltes Feld", Sec::open(), |ui| {
            match sel {
                None => {
                    ui.label(RichText::new(tr("Auf ein Feld im Schriftkopf klicken, um es hier zu bearbeiten.")).size(12.0).color(k.dim));
                }
                Some(i) => {
                    let (label, value) = tb.fields[i].clone();
                    caption(ui, "Bezeichnung");
                    let shown = tr_dyn(&label);
                    let mut l = shown.clone();
                    let r = ui.add(egui::TextEdit::singleline(&mut l).desired_width(f32::INFINITY));
                    self.panel_snap(&r);
                    if r.changed() {
                        self.tb_edit = None;
                        // unverändert übersetzte Bezeichnung behält den Schlüssel
                        set_field(self, i, Some(if l == shown { label.clone() } else { l }), None);
                    }
                    crate::app::syslook::field_row(ui, |ui| {
                        caption(ui, "Inhalt");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let ph = pane_menu(ui, tr("Platzhalter")).tip(tr("Automatischen Inhalt in das gewählte Feld einfügen: Titel, Datum, Seite …"));
                            popup(&ph).show(|ui| {
                                for (f, tip) in HEADER_FIELDS {
                                    if ui.button(format!("{}   {f}", tr(tip))).clicked() {
                                        self.tb_edit = None;
                                        self.exec("style.paper", json!({"titleBlock": {"set": {"index": i, "value": format!("{value}{f}")}}}));
                                        ui.close();
                                    }
                                }
                            });
                        });
                    });
                    let mut v = value.clone();
                    let r = ui.add(egui::TextEdit::multiline(&mut v).desired_rows(2).desired_width(f32::INFINITY).hint_text(if i == 0 { "{titel}" } else { "" }));
                    self.panel_snap(&r);
                    if r.changed() {
                        self.tb_edit = None;
                        set_field(self, i, None, Some(v));
                    }
                    let cur = spans.get(i).copied().unwrap_or_default();
                    row(ui, tr("Breite"), |ui| {
                        let name = SPANS.iter().find(|s| s.0 == cur.span).map_or_else(|| format!("{}/12", cur.span), |s| tr(s.1).to_string());
                        crate::app::syslook::combo("pj_tb_insp_span").truncate().selected_text(name).show_ui(ui, |ui| {
                            for (s, label) in SPANS {
                                if ui.selectable_label(cur.span == s, tr(label)).clicked() && cur.span != s {
                                    self.exec("style.paper", json!({"titleBlock": {"set": {"index": i, "span": s}}}));
                                }
                            }
                        });
                        let mut big = cur.big;
                        if ui.sys_checkbox(&mut big, tr("Groß")).tip(tr("Gewähltes Feld groß setzen (z. B. Titel, Zeichnungsnummer); die Zeile wird höher")).changed() {
                            self.exec("style.paper", json!({"titleBlock": {"set": {"index": i, "big": big}}}));
                        }
                    });
                    row(ui, tr("Zeilen"), |ui| {
                        crate::app::syslook::combo("pj_tb_insp_rows").selected_text(cur.rows.to_string()).show_ui(ui, |ui| {
                            for r in 1..=TB_ROWS_MAX {
                                if ui.selectable_label(cur.rows == r, r.to_string()).clicked() && cur.rows != r {
                                    self.exec("style.paper", json!({"titleBlock": {"set": {"index": i, "rows": r}}}));
                                }
                            }
                        });
                    });
                    ui.horizontal_wrapped(|ui| {
                        if pane_button_if(ui, self.gate("titleBlock.fieldForward"), Icon::Up, "", tr("Gewähltes Feld eine Stelle nach vorne (das erste Feld ist der Titel)")).clicked() {
                            self.exec("style.paper", json!({"titleBlock": {"move": {"from": i, "to": i - 1}}}));
                            self.tb_sel = Some(i - 1);
                        }
                        if pane_button_if(ui, self.gate("titleBlock.fieldBack"), Icon::Down, "", tr("Gewähltes Feld eine Stelle nach hinten")).clicked() {
                            self.exec("style.paper", json!({"titleBlock": {"move": {"from": i, "to": i + 1}}}));
                            self.tb_sel = Some(i + 1);
                        }
                        if pane_button_if(ui, self.gate("titleBlock.fieldRemove"), Icon::Delete, tr("Entfernen"), tr("Gewähltes Feld aus dem Schriftkopf entfernen")).clicked() {
                            self.tb_edit = None;
                            self.exec("style.paper", json!({"titleBlock": {"remove": i}}));
                            self.tb_sel = Some(i.min(n.saturating_sub(2)));
                        }
                    });
                }
            }
        });

        // alle Felder als Liste zum Auswählen
        section(ui, "Felder", Sec::open(), |ui| {
            for (i, (l, v)) in tb.fields.iter().enumerate() {
                // Inhalt grau daneben (Platzhalter wie {datum} bleiben, wie sie sind)
                let picked = parts::pick_row(ui, k, sel == Some(i), &tr_dyn(l), v.lines().next().unwrap_or(""));
                if picked {
                    self.commit_tb_edit();
                    self.tb_sel = Some(i);
                }
            }
            ui.horizontal_wrapped(|ui| {
                if pane_button_if(ui, self.gate("titleBlock.fieldAdd"), Icon::Plus, tr("Feld hinzufügen"), tr("Neues Feld hinter dem gewählten Feld (oder am Ende) und gleich beschriften")).clicked() {
                    self.commit_tb_edit();
                    let at = sel.map_or(n, |i| i + 1);
                    if self.exec("style.paper", json!({"titleBlock": {"add": [tr("Feld").to_string(), ""], "at": at}})).is_some() {
                        self.tb_sel = Some(at);
                    }
                }
                if pane_button(ui, Icon::Fields, tr("Alle Felder …")).tip(tr("Alle Felder als Tabelle bearbeiten: Bezeichnung, Inhalt, Breite, Größe, Reihenfolge")).clicked() {
                    self.open_fields_dialog();
                }
            });
        });

        // Lage und Größe
        section(ui, "Position", Sec::open(), |ui| {
            row(ui, tr("Ecke"), |ui| {
                let cname = Corner::ALL.iter().find(|c| c.0 == tb.corner).map_or("", |c| c.2);
                crate::app::syslook::combo("pj_tb_insp_corner").truncate().selected_text(tr(cname)).show_ui(ui, |ui| {
                    for (c, id, name) in Corner::ALL {
                        if ui.selectable_label(tb.corner == c, tr(name)).clicked() && tb.corner != c {
                            self.exec("style.paper", json!({"titleBlock": {"corner": id}}));
                        }
                    }
                });
            });
            row(ui, tr("Blätter"), |ui| {
                let pname = TbPages::ALL.iter().find(|c| c.0 == tb.pages).map_or("", |c| c.2);
                crate::app::syslook::combo("pj_tb_insp_pages").truncate().selected_text(tr(pname)).show_ui(ui, |ui| {
                    for (pg, id, name) in TbPages::ALL {
                        if ui.selectable_label(tb.pages == pg, tr(name)).clicked() && tb.pages != pg {
                            self.exec("style.paper", json!({"titleBlock": {"pages": id}}));
                        }
                    }
                });
            });
            row(ui, tr("Größe"), |ui| {
                let mut z = tb.size_pct;
                let r = crate::app::syslook::spin(ui, &mut z, TB_SIZE_MIN..=TB_SIZE_MAX, 5.0, 84.0, |d| d.max_decimals(0).suffix(" %")).tip(tr(TB_SIZE_TIP));
                self.live_title_block(&r, (z - tb.size_pct).abs() > 0.01, ps, json!({"size": z}), |t| t.resize(z));
            });
            row(ui, tr("Breite"), |ui| {
                let mut w = tb.box_mm();
                let f = tb.size_pct / 100.0;
                let r = crate::app::syslook::spin(ui, &mut w, TB_WIDTH_MIN * f..=TB_WIDTH_MAX * f, 5.0, 84.0, |d| d.max_decimals(1).suffix(" mm")).tip(tr("Nur die Breite des Schriftkopfs; Schrift und Zeilenhöhe bleiben"));
                self.live_title_block(&r, (w - tb.box_mm()).abs() > 0.01, ps, json!({"width": w}), |t| t.set_box_mm(w));
            });
        });

        // Zeichnungsrahmen
        section(ui, "Zeichnungsrahmen", Sec::open(), |ui| {
            row(ui, tr("Art"), |ui| {
                crate::app::syslook::combo("pj_tb_insp_frame").truncate().selected_text(tr(ps.frame.kind.name())).show_ui(ui, |ui| {
                    for (kind, id, name) in FrameKind::ALL {
                        if ui.selectable_label(ps.frame.kind == kind, tr(name)).clicked() && (ps.frame.kind != kind || !ps.canvas) {
                            self.exec_sheet("style.paper", json!({"frame": id}));
                        }
                    }
                });
            });
            let mut filing = ps.frame.filing;
            if ui.gated(self.gate("titleBlock.filing"), "Heftrand", |ui| ui.sys_checkbox(&mut filing, tr("Heftrand"))).inner.tip(tr("Linker Rand 20 mm zum Abheften (sonst 10 mm)")).changed() {
                self.exec("style.paper", json!({"frame": {"filing": filing}}));
            }
            let mut zones = ps.frame.zones;
            if ui.gated(self.gate("titleBlock.zones"), "Feldeinteilung", |ui| ui.sys_checkbox(&mut zones, tr("Feldeinteilung"))).inner.changed() {
                self.exec("style.paper", json!({"frame": {"zones": zones}}));
            }
        });

        if pane_button(ui, Icon::Close, tr("Schriftkopf schließen")).tip(tr("Zurück zur Map (Esc oder Klick neben den Schriftkopf)")).clicked() {
            self.close_title_block();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Getippte Felder des Schriftkopfs kommen ins Makro, jedes mit seinem letzten Stand.
    #[test]
    fn typed_fields_are_recorded() {
        let mut a = crate::app::headless::app(Map::new("Plan"));
        a.exec("style.paper", json!({"paper": "A4", "titleBlock": {"on": true, "preset": "standard"}}));
        let before = a.s.clone();
        a.run("macro.record");
        a.s.checkpoint("Eigenschaften");
        for t in ["F", "Fi", "Firma"] {
            set_field(&mut a, 1, Some(t.into()), None);
        }
        a.s.checkpoint("Eigenschaften");
        for t in ["PJ", "PJ Labs\nWien"] {
            set_field(&mut a, 1, None, Some(t.into()));
        }
        let r = a.s.recorder.as_ref().unwrap();
        assert_eq!((r.len(), r.skipped()), (2, 0), "{:?}", r.steps());
        let mut again = before;
        for step in r.steps() {
            again.execute(&step.cmd, step.params).unwrap();
        }
        assert!(again.map == a.s.map);
        let f = &a.s.map.style.page.as_deref().map(PageSetup::decode).unwrap().title_block.fields[1];
        assert_eq!((f.0.as_str(), f.1.as_str()), ("Firma", "PJ Labs Wien"));
    }
}
