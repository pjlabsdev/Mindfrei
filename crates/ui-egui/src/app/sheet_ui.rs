//! Normblätter in der Oberfläche: Vorlagen verwalten, als Vorlage speichern, importieren
//! und exportieren, Vorschau eines Blatts mit Rahmen und Schriftkopf.

use super::*;
use crate::i18n::{tr, tr_dyn};
use mindfrei_core::sheet::{self, SheetTemplate};
use serde_json::json;

mod fields;
mod manage;
pub(super) mod office;
mod save;

pub(super) use fields::{FieldsDlg, SPANS};
pub(super) use manage::Manager;
#[cfg(test)]
pub(super) use manage::Sub;

/// Offener Dialog der Normblätter.
pub(super) enum SheetDlg {
    /// Vorlagen verwalten (wie „Vorlagen verwalten“ in Office)
    Manage(Manager),
    /// Schriftkopf und Rahmen der Map als Vorlage speichern
    Save { name: String, description: String, paper: bool, make_default: bool, msg: Option<String> },
    /// Alle Felder des Schriftkopfs als Tabelle bearbeiten
    Fields(FieldsDlg),
}

fn load() -> (Vec<SheetTemplate>, Option<String>) {
    let dir = sheet::library_dir();
    (sheet::all_templates(dir.as_deref()), dir.as_deref().and_then(sheet::default_template))
}

/// Name einer Vorlage in der Sprache der Oberfläche (eigene bleiben, wie sie heißen).
pub(super) fn template_name(t: &SheetTemplate) -> String {
    if t.builtin {
        tr_dyn(&t.name)
    } else {
        t.name.clone()
    }
}

impl Mindfrei {
    pub(super) fn open_sheet_manager(&mut self, sel: Option<String>) {
        let (list, default) = load();
        let ps = self.page_setup();
        let sel = sel.or_else(|| list.iter().find(|t| t.matches(&ps)).map(|t| t.id.clone())).or_else(|| list.first().map(|t| t.id.clone()));
        self.sheet_dlg = Some(SheetDlg::Manage(Manager::new(list, default, sel)));
    }

    pub(super) fn open_sheet_save(&mut self) {
        let ps = self.page_setup();
        let (list, _) = load();
        // passt die Map zu einer eigenen Vorlage, deren Namen vorschlagen (zum Ersetzen)
        let name = list.iter().find(|t| !t.builtin && t.matches(&ps)).map_or_else(|| tr("Eigene Vorlage").to_string(), |t| t.name.clone());
        self.sheet_dlg = Some(SheetDlg::Save { name, description: String::new(), paper: false, make_default: false, msg: None });
    }

    /// Dialog „Felder des Schriftkopfs“
    pub(super) fn open_fields_dialog(&mut self) {
        self.commit_tb_edit();
        let tb = self.page_setup().title_block;
        self.sheet_dlg = Some(SheetDlg::Fields(FieldsDlg::new(&tb, self.tb_sel)));
    }

    pub(super) fn page_setup(&self) -> crate::page::PageSetup {
        self.s.map.style.page.as_deref().map(crate::page::PageSetup::decode).unwrap_or_default()
    }

    /// Blatt ändern. Von Datei › Drucken und Exportieren aus bleibt die Arbeitsfläche dabei, wie sie
    /// ist: Wer ein Gantt-Diagramm mit Schriftkopf ausgibt, will deshalb kein Blatt um die Mindmap.
    pub(super) fn set_paper(&mut self, mut p: serde_json::Value) -> Option<serde_json::Value> {
        if self.backstage.is_some() {
            p["canvas"] = json!(self.page_setup().canvas);
        }
        self.exec("style.paper", p)
    }

    /// Normblatt-Vorlage anwenden (Arbeitsfläche wie bei [`Self::set_paper`]).
    pub(super) fn apply_sheet(&mut self, id: &str) {
        let canvas = self.page_setup().canvas;
        if self.backstage.is_none() {
            self.exec("sheet.apply", json!({"id": id}));
        } else if let Some(t) = sheet::find_template(sheet::library_dir().as_deref(), id) {
            let mut ps = self.page_setup();
            t.apply(&mut ps);
            ps.canvas = canvas;
            self.exec("style.set", json!({"page": ps.encode()}));
        }
    }

    /// Schriftkopf und Rahmen der Map als Datei weitergeben.
    pub(super) fn export_sheet(&mut self, id: Option<&str>) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let base = match id.and_then(|i| sheet::find_template(sheet::library_dir().as_deref(), i)) {
                Some(t) => template_name(&t),
                None => self.title_text(),
            };
            let Some(p) = super::native::FileDlg::new().add_filter(tr("Normblatt-Vorlage"), &[sheet::EXT]).set_file_name(format!("{base}.{}", sheet::EXT)).save_file() else { return };
            let mut q = json!({"path": p.to_string_lossy()});
            match id {
                Some(i) => q["id"] = json!(i),
                None => q["name"] = json!(base),
            }
            if self.exec("sheet.export", q).is_some() {
                self.status = crate::i18n::trf("Vorlage exportiert: {}", &[&p.display()]);
            }
        }
        #[cfg(target_arch = "wasm32")]
        let _ = id;
    }

    /// Vorlagendatei in die eigenen Vorlagen aufnehmen und gleich anwenden.
    pub(super) fn import_sheet(&mut self) -> Option<String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let p = super::native::FileDlg::new().add_filter(tr("Normblatt-Vorlage"), &[sheet::EXT, "json"]).pick_file()?;
            self.commit_tb_edit();
            let r = self.exec("sheet.import", json!({"path": p.to_string_lossy(), "apply": true}))?;
            let name = r["name"].as_str().unwrap_or_default().to_string();
            self.status = crate::i18n::trf("Vorlage importiert: {}", &[&name]);
            r["id"].as_str().map(String::from)
        }
        #[cfg(target_arch = "wasm32")]
        None
    }

    pub(super) fn sheet_window(&mut self, ctx: &egui::Context) {
        let Some(mut dlg) = self.sheet_dlg.take() else { return };
        let keep = match &mut dlg {
            SheetDlg::Save { name, description, paper, make_default, msg } => save::window(self, ctx, name, description, paper, make_default, msg),
            SheetDlg::Manage(m) => m.window(self, ctx),
            SheetDlg::Fields(f) => f.window(self, ctx),
        };
        if keep && self.sheet_dlg.is_none() {
            self.sheet_dlg = Some(dlg);
        }
    }
}

/// Kleines Blatt mit Rahmen und Schriftkopf (Vorschau in der Verwaltung).
pub(super) fn paint_sheet_preview(p: &egui::Painter, rect: Rect, ps: &crate::page::PageSetup, k: &ribbon::Tok) {
    let mut o = ps.clone();
    // Vorschau immer quer, damit Rahmen und Kasten gut zu sehen sind
    o.orientation = crate::page::Orientation::Landscape;
    let sheet = o.page_pt(2.0, 1.0);
    let s = (rect.width() / sheet.0).min(rect.height() / sheet.1) * 0.96;
    let size = vec2(sheet.0, sheet.1) * s;
    let top = rect.center() - size / 2.0;
    let paper = Rect::from_min_size(top, size);
    p.rect_filled(paper.translate(vec2(2.0, 3.0)), 1.0, Color32::from_black_alpha(40));
    p.rect_filled(paper, 1.0, Color32::WHITE);
    p.rect_stroke(paper, 1.0, Stroke::new(1.0, k.border), StrokeKind::Outside);
    let ink = Color32::from_gray(40);
    super::draw::paint_frame(p, &o, sheet, top, s, ink);
    if o.title_block.visible() {
        let vars = crate::page::PageVars { title: tr("Titel").to_string(), date: chrono::Local::now().format("%d.%m.%Y").to_string(), page: 1, pages: 1, scale: "1:1".into(), format: tr_dyn(&o.short_label_for(sheet)), ..Default::default() };
        super::draw::paint_title_block(p, &o, sheet, top, s, &vars, Color32::WHITE, ink);
        // Felder ohne lesbare Schrift: Bezeichnungen als feine Striche andeuten
        if crate::page::TB_LABEL_PT * s < 3.0 {
            let (_, cells) = o.title_cells(sheet);
            for c in cells {
                let a = top + vec2(c.x + 1.5 * crate::page::MM_TO_PT, c.y + c.h * 0.62) * s;
                let w = (c.w * 0.55 * s).min(c.w * s - 4.0).max(2.0);
                p.line_segment([a, a + vec2(w, 0.0)], Stroke::new(if c.big { 2.0 } else { 1.0 }, ink.gamma_multiply(if c.big { 0.8 } else { 0.4 })));
            }
        }
    }
}
