//! Kontext-Register „Papierformat“ und „Raster“ öffnen und schließen, Einrasten am Raster.

use super::*;
use crate::i18n::tr;
use mindfrei_core::grid::standard;

impl Mindfrei {
    /// Register „Papierformat“ zeigen (wie „Schriftkopf“ nur, solange man damit arbeitet).
    pub(super) fn open_page_tools(&mut self) {
        self.commit_edit();
        if self.tb_tools {
            self.close_title_block();
        }
        self.grid_tools = false;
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

    /// Register „Raster“ zeigen: beim Einschalten des Rasters und über „Raster einstellen“. Es bleibt,
    /// bis man es schließt – Punkte lassen sich dabei auswählen, ziehen und ausrichten.
    pub(super) fn open_grid_tools(&mut self) {
        self.commit_edit();
        if self.tb_tools {
            self.close_title_block();
        }
        self.page_tools = false;
        self.grid_tools = true;
        #[cfg(not(target_arch = "wasm32"))]
        sync_default_grid(&mut self.beh.grid);
        self.ribbon_tab = ribbon::GR_TAB;
        self.ribbon_collapsed = false;
    }

    /// Das Raster gibt es nur in der Mindmap. In den anderen Ansichten ruht sein Register und ist
    /// danach wieder da.
    pub(super) fn grid_tab_shown(&self) -> bool {
        self.grid_tools && self.view == View::Map
    }

    /// Papierformat und Schriftkopf gelten für Druck und Export jeder Ansicht und lassen sich überall
    /// öffnen. Wer die Ansicht wechselt, ist damit fertig: Die Register gehen nicht mit.
    pub(super) fn leave_sheet_tools(&mut self) {
        if self.tb_tools {
            self.close_title_block();
        }
        if self.page_tools {
            self.close_page_tools();
        }
    }

    pub(super) fn close_grid_tools(&mut self) {
        self.grid_tools = false;
        if self.ribbon_tab == ribbon::GR_TAB {
            self.ribbon_tab = ribbon::VIEW_TAB;
        }
    }

    /// Raster ein- oder ausblenden. Einschalten öffnet das Register, Ausschalten räumt es weg,
    /// außer man arbeitet gerade darin.
    pub(super) fn toggle_grid(&mut self) {
        let on = !self.s.map.style.grid;
        self.exec("style.set", json!({"grid": on}));
        if on {
            self.open_grid_tools();
        } else if self.ribbon_tab != ribbon::GR_TAB {
            self.grid_tools = false;
        }
    }

    /// Bekommen neue Maps schon dieses Raster?
    pub(super) fn grid_is_default(&self) -> bool {
        self.beh.grid == standard::of_map(&self.s.map)
    }

    /// Befehle der Oberfläche zu Papier und Raster; `true`, wenn `id` dazugehört.
    pub(super) fn run_page_tools(&mut self, id: &str) -> bool {
        match id {
            "view.pageTools" => self.open_page_tools(),
            "view.gridSettings" => self.open_grid_tools(),
            "grid.close" => self.close_grid_tools(),
            "grid.print" => {
                let on = !self.s.map.style.grid_setup.print;
                self.exec("grid.set", json!({"print": on}));
            }
            "grid.reset" => {
                self.exec("grid.set", json!({"reset": true, "show": true}));
            }
            "grid.default" => {
                // im Browser gibt es keine Dateien: dort gilt nur die Einstellung
                if cfg!(target_arch = "wasm32") || self.exec("grid.setDefault", json!({})).is_some() {
                    self.beh.grid = standard::of_map(&self.s.map);
                    self.status = tr("Neue Maps bekommen dieses Raster").into();
                }
            }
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
        let (dx, dy) = layout::drag_on_grid(&self.s.map, layout, id, &self.dragged(), (d.x, d.y), fixed, g);
        let step = g.step();
        self.drag_snap_rest = vec2((d.x - dx).clamp(-step, step), (d.y - dy).clamp(-step, step));
        (dx, dy)
    }

    /// Raster für neue Maps im Browser einsetzen; sonst macht das `file.new` im Kern.
    #[cfg(target_arch = "wasm32")]
    pub(super) fn apply_default_grid(&mut self) {
        if let Some(d) = self.beh.grid.as_deref() {
            standard::apply(&mut self.s.map, d);
        }
    }
}

/// Standardraster mit der Datei des Kerns abgleichen: Die Datei gilt, weil auch Kommandozeile und
/// MCP sie ändern. Gibt es sie noch nicht, zieht der Wert aus den Einstellungen dorthin um.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn sync_default_grid(grid: &mut Option<String>) {
    let Some(file) = standard::file() else { return };
    if file.exists() {
        *grid = standard::load(&file);
    } else if grid.is_some() {
        let _ = standard::store(&file, grid.as_deref());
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
