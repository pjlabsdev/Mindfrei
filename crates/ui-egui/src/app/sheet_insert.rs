//! Rahmen und Schriftkopf einfügen: Danach ist das Blatt auch zu sehen, gleich von welcher
//! Schaltfläche und in welchem Zustand (unbegrenzte Arbeitsfläche, große Map, Fokus) es kam.

use super::*;
use crate::page::PageSetup;

impl Mindfrei {
    /// Befehl ausführen, der Rahmen oder Schriftkopf setzt (`style.paper`, `sheet.apply`,
    /// `sheet.import`). Kommt damit erst ein Blatt auf die Arbeitsfläche und die Map ist größer,
    /// wird sie auf das eine Blatt verkleinert (wie bisher beim Drucken), statt in Kacheln
    /// zerlegt zu werden, deren Rahmen und Schriftköpfe mitten durch die Map laufen.
    pub(super) fn exec_sheet(&mut self, id: &str, mut params: serde_json::Value) -> Option<serde_json::Value> {
        let before = self.page_setup();
        if !before.canvas && !before.fit_one && !before.fit_width && self.needs_more_sheets(id, &params) {
            params["fitOne"] = json!(true);
        }
        let out = self.exec(id, params)?;
        let now = self.page_setup();
        let title = now.canvas && now.title_block.visible() && !(before.canvas && before.title_block.visible());
        let frame = now.canvas && now.frame.on() && !(before.canvas && before.frame.on());
        if title || frame {
            self.show_sheet();
        }
        Some(out)
    }

    /// Ganzes Blatt in die Ansicht holen. Der Fokus auf einen Zweig zeigt kein Blatt und endet deshalb.
    fn show_sheet(&mut self) {
        self.view_root = None;
        (self.fit_next, self.fit_sheet) = (true, true);
        if self.view != View::Map {
            self.status = crate::i18n::tr("Eingefügt. Das Blatt erscheint in Vorschau, Druck und Export jeder Ansicht, beim Arbeiten nur in der Mindmap.").to_string();
        }
    }

    /// Schaltfläche „Schriftkopf“: einfügen, sein Register zeigen und ihn ins Bild holen.
    pub(super) fn insert_title_block(&mut self) {
        let there = self.view_root.is_none() && self.canvas_rect.is_some_and(|a| self.tb_cells.iter().any(|(r, _)| a.intersects(*r)));
        self.open_title_block(None);
        if !there {
            self.show_sheet();
        }
    }

    /// Bräuchte die Map mit dem Befehl mehr als ein Blatt?
    fn needs_more_sheets(&mut self, id: &str, params: &serde_json::Value) -> bool {
        let Some(ctx) = self.ctx.clone() else { return false };
        // Probe an einer Kopie; der Import legt eine Datei an und wird nicht probiert
        let mut ps = self.page_setup();
        if id != "sheet.import" {
            let mut trial = Session::new(self.s.map.clone());
            if mindfrei_core::watch::unwatched(|| trial.execute(id, params.clone())).is_err() {
                return false;
            }
            ps = trial.map.style.page.as_deref().map(PageSetup::decode).unwrap_or_default();
        }
        ps.canvas = true;
        ps.pin = None;
        let painter = egui::Painter::new(ctx, egui::LayerId::background(), Rect::EVERYTHING);
        let (lines, layout) = self.cached_layout(&painter, self.s.map.root);
        let page = self.s.map.style.page.replace(ps.encode());
        let focus = self.view_root.take();
        let many = self.sheet_for(&painter, &lines, &layout).is_some_and(|s| s.sheets.count() > 1);
        self.s.map.style.page = page;
        self.view_root = focus;
        many
    }
}

#[cfg(test)]
mod tests;
