//! Kontext-Register „Papierformat“ öffnen und schließen, Einrasten am Raster, Dialog „Raster“.

use super::dialog::{Dialog, Role};
use super::syslook::{SysUi as _, Tips as _};
use super::*;
use crate::i18n::tr;
use mindfrei_core::grid::{Anchor, GridKind, GridSetup, MAJOR_MAX, PRESETS, STEP_MM};

/// Offener Dialog „Raster“: Änderungen gelten erst mit OK.
pub(super) struct GridDlg {
    setup: GridSetup,
    show: bool,
    /// als Raster neuer Maps merken
    default: bool,
}

impl Mindfrei {
    /// Register „Papierformat“ zeigen (wie „Schriftkopf“ nur, solange man damit arbeitet).
    pub(super) fn open_page_tools(&mut self) {
        self.commit_edit();
        if self.tb_tools {
            self.close_title_block();
        }
        self.page_tools = true;
        self.ribbon_tab = ribbon::PP_TAB;
        self.ribbon_collapsed = false;
    }

    pub(super) fn close_page_tools(&mut self) {
        self.page_tools = false;
        if self.ribbon_tab == ribbon::PP_TAB {
            self.ribbon_tab = 2;
        }
    }

    /// Befehle der Oberfläche zu Papier und Raster; `true`, wenn `id` dazugehört.
    pub(super) fn run_page_tools(&mut self, id: &str) -> bool {
        match id {
            "view.pageTools" => self.open_page_tools(),
            "view.gridSettings" => self.open_grid_dialog(),
            "style.gridSnap" => {
                let on = !self.s.map.style.grid_setup.snap;
                self.exec("grid.set", json!({"snap": on}));
            }
            "grid.align" => {
                // ohne Auswahl (oder nur mit dem zentralen Thema) die ganze Map
                let root = self.s.map.root;
                let ids: Vec<NodeId> = self.targets().into_iter().filter(|&i| i != root).collect();
                let p = if ids.is_empty() || self.no_topic() { json!({"all": true}) } else { json!({"ids": ids}) };
                self.align_to_grid(p);
            }
            "grid.alignAll" => self.align_to_grid(json!({"all": true})),
            _ => return false,
        }
        true
    }

    fn align_to_grid(&mut self, p: serde_json::Value) {
        self.commit_edit();
        if let Some(v) = self.exec("grid.align", p) {
            match v["moved"].as_u64().unwrap_or(0) {
                0 => self.no_change(gates::name_of("grid.align"), "Liegt schon am Raster"),
                n => self.status = crate::i18n::trf("Am Raster ausgerichtet: {}", &[&n]),
            }
        }
    }

    /// Schritt beim freien Ziehen mit „Am Raster ausrichten“: nur ganze Rasterschritte, ohne
    /// andere Punkte zu überfahren. Der Rest des Mausweges bleibt für das nächste Bild.
    pub(super) fn grid_drag(&mut self, layout: &Layout, id: NodeId, d: Vec2, fixed: &[layout::Rect]) -> (f32, f32) {
        let g = &self.s.map.style.grid_setup;
        let (dx, dy) = layout::drag_on_grid(&self.s.map, layout, id, (d.x, d.y), fixed, g);
        let step = g.step();
        self.drag_snap_rest = vec2((d.x - dx).clamp(-step, step), (d.y - dy).clamp(-step, step));
        (dx, dy)
    }

    /// Raster der Einstellung „Standard für neue Maps“ auf die eben angelegte Map übertragen.
    pub(super) fn apply_default_grid(&mut self) {
        let Some(d) = self.beh.grid.as_deref() else { return };
        let (show, setup) = d.split_once('|').unwrap_or(("true", d));
        self.s.map.style.grid = show != "false";
        self.s.map.style.grid_setup = GridSetup::decode(setup);
    }

    pub(super) fn open_grid_dialog(&mut self) {
        self.commit_edit();
        let st = &self.s.map.style;
        self.grid_dlg = Some(GridDlg { setup: st.grid_setup.clone(), show: st.grid, default: false });
    }

    pub(super) fn grid_window(&mut self, ctx: &egui::Context) {
        let Some(mut dlg) = self.grid_dlg.take() else { return };
        let k = ribbon::Tok::of(self.theme());
        let paper = self.view_theme();
        let mut pick = None;
        let below = self.color_dlg.is_some();
        let other = gate(dlg.setup != GridSetup::default() || !dlg.show, "Es sind schon die Standardwerte eingestellt");
        let r = Dialog::new(tr("Raster")).passive(below).width(560.0).button_if("Standardwerte", Role::Aside, other).button("OK", Role::Default).button("Abbrechen", Role::Cancel).show(ctx, |ui| {
            ui.set_max_width(560.0);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(340.0);
                    pick = dlg.fields(self, ui, &k, &paper);
                });
                ui.add_space(16.0);
                ui.vertical(|ui| {
                    ui.label(tr("Vorschau"));
                    let (rect, _) = ui.allocate_exact_size(vec2(200.0, 200.0), Sense::hover());
                    let p = ui.painter().with_clip_rect(rect);
                    p.rect_filled(rect, 2.0, paper.background);
                    if dlg.show {
                        draw::paint_grid(&p, rect, rect.center(), 1.0, &dlg.setup, &paper);
                    }
                    ui.painter().rect_stroke(rect, 2.0, Stroke::new(1.0, k.border), StrokeKind::Inside);
                });
            });
        });
        if r.is("Standardwerte") {
            (dlg.setup, dlg.show) = (GridSetup::default(), true);
        }
        if r.is("OK") {
            let g = &dlg.setup;
            if *g != self.s.map.style.grid_setup || dlg.show != self.s.map.style.grid {
                self.exec("grid.set", json!({"show": dlg.show, "kind": g.kind.id(), "step": g.step_mm, "major": g.major, "color": g.color, "strength": g.strength, "snap": g.snap, "anchor": g.anchor.id(), "print": g.print}));
            }
            if dlg.default {
                self.beh.grid = (*g != GridSetup::default() || !dlg.show).then(|| format!("{}|{}", dlg.show, g.encode()));
            }
        } else if !r.cancel {
            self.grid_dlg = Some(dlg);
            if let Some(p) = pick {
                let cur = self.grid_dlg.as_ref().and_then(|d| d.setup.color.clone());
                self.apply_pick(colors_ui::ColorTarget::Grid, cur.as_deref(), p);
            }
        }
    }
}

impl GridDlg {
    /// Farbe aus dem Farbmenü oder dem Fenster „Farben“; `None` = passend zum Papier.
    pub(super) fn set_color(&mut self, color: Option<&str>) {
        self.setup.color = color.filter(|c| !theme::is_no_color(Some(c))).map(str::to_string);
    }

    /// Felder des Dialogs; gibt die Wahl im Farbmenü zurück.
    fn fields(&mut self, app: &mut Mindfrei, ui: &mut egui::Ui, k: &ribbon::Tok, paper: &Theme) -> Option<colors_ui::Pick> {
        let mut pick = None;
        let g = &mut self.setup;
        let head = |ui: &mut egui::Ui, t: &str| {
            ui.add_space(6.0);
            ui.label(egui::RichText::new(tr(t)).strong());
            ui.add_space(2.0);
        };
        ui.sys_checkbox(&mut self.show, tr("Raster anzeigen"));
        head(ui, "Aussehen");
        egui::Grid::new("pj_grid_look").num_columns(2).spacing(vec2(12.0, 8.0)).show(ui, |ui| {
            ui.label(tr("Vorlage"));
            let name = PRESETS.iter().find(|p| g.is_preset(p.0)).map_or("Eigenes Raster", |p| p.1);
            syslook::combo("pj_grid_preset").width(220.0).selected_text(tr(name)).show_ui(ui, |ui| {
                for (id, name, kind, step, major) in PRESETS {
                    if ui.selectable_label(g.is_preset(id), tr(name)).clicked() {
                        (g.kind, g.step_mm, g.major) = (kind, step, major);
                        self.show = true;
                    }
                }
            });
            ui.end_row();
            ui.label(tr("Darstellung"));
            ui.horizontal(|ui| {
                for (kind, _, name) in GridKind::ALL {
                    ui.sys_radio_value(&mut g.kind, kind, crate::i18n::trc("Raster", name));
                }
            });
            ui.end_row();
            ui.label(tr("Abstand"));
            syslook::spin(ui, &mut g.step_mm, STEP_MM.0..=STEP_MM.1, 0.5, 80.0, |d| d.max_decimals(1).suffix(" mm")).tip(tr("Gemessen bei Maßstab 1:1"));
            ui.end_row();
            ui.label(tr("Hauptlinien"));
            let major = |n: u32| if n == 0 { tr("Keine").to_string() } else { crate::i18n::trf("Jede {}. Linie", &[&n]) };
            syslook::combo("pj_grid_major").width(130.0).selected_text(major(g.major)).show_ui(ui, |ui| {
                for n in [0, 2, 4, 5, 8, 10, MAJOR_MAX] {
                    ui.selectable_value(&mut g.major, n, major(n));
                }
            });
            ui.end_row();
            ui.label(tr("Farbe"));
            ui.horizontal(|ui| {
                if ui.sys_radio(g.color.is_none(), tr("Passend zum Papier")).clicked() {
                    g.color = None;
                }
                let own = g.color.as_deref().and_then(parse_hex);
                if ui.sys_radio(own.is_some(), tr("Eigene:")).clicked() && own.is_none() {
                    g.color = Some(to_hex(paper.link));
                }
                let b = colors_ui::wheel(ui, own);
                syslook::popup(&b).show(|ui| {
                    pick = pick.take().or_else(|| app.color_grid(ui, g.color.as_deref(), colors_ui::MenuOpts::default()));
                    if pick.is_some() {
                        ui.close();
                    }
                });
            });
            ui.end_row();
            ui.label(tr("Deckkraft"));
            ui.add(syslook::Slider::new(&mut g.strength, 10..=100).integer().suffix(" %"));
            ui.end_row();
        });
        ui.sys_checkbox(&mut g.print, tr("In Druck, PDF und Bildern zeigen"));
        head(ui, "Ausrichten");
        ui.sys_checkbox(&mut g.snap, tr("Punkte beim Ziehen am Raster ausrichten"));
        ui.horizontal(|ui| {
            ui.label(tr("Am Raster liegt:"));
            for (a, _, name) in Anchor::ALL {
                ui.sys_radio_value(&mut g.anchor, a, tr(name));
            }
        });
        ui.label(egui::RichText::new(keys("Gilt beim freien Verschieben. ⌘ + Ziehen setzt es aus.")).small().color(k.dim));
        ui.add_space(6.0);
        ui.sys_checkbox(&mut self.default, tr("Auch als Standard für neue Maps verwenden"));
        pick
    }
}

/// Lage aller Punkte ohne Fenster, für Befehle im Kern, die sie brauchen (`grid.align`).
pub(super) fn measure_headless(s: &Session) -> Vec<mindfrei_core::grid::Spot> {
    render::with_headless(s, |app, ctx| {
        let painter = egui::Painter::new(ctx.clone(), egui::LayerId::background(), Rect::EVERYTHING);
        let lines = app.compute_lines(&painter);
        // gebraucht werden nur die Plätze der Themen, keine Umwege der Linien
        let was = route::set_quick(true);
        let layout = app.make_layout(&painter, &lines, app.s.map.root);
        route::set_quick(was);
        layout.placed.iter().map(|p| mindfrei_core::grid::Spot { id: p.id, rect: p.rect, callout: p.callout }).collect()
    })
}
