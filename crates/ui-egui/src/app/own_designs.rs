//! Eigene Designs in „Alle Designs“: Karten mit Vorschau, speichern, löschen, als Datei weitergeben.
//! Gespeichert werden sie im Kern ([`mindfrei_core::designs`]), damit Kommandozeile und MCP dieselben haben.

use super::*;
use crate::app::icons::Icon;
use crate::i18n::{tr, trf};
use egui::Ui;
use mindfrei_core::designs::{self, OwnDesign};
use egui::Vec2;
use ribbon::{color_gallery::colors_of, gallery_card_of, map_thumb, sample_map, Tok, GALLERY_CARD};
use sheet_ui::office::{self, Lead};

/// Karten je Zeile; neben jeder stehen zwei kleine Schaltflächen.
const PER_ROW: usize = 2;

const APPLY: &str = "Dieses Design auf die Map anwenden";

enum Do {
    Apply(&'static str, serde_json::Value),
    Export(String),
    Delete(String),
}

impl Mindfrei {
    /// Befehle der Oberfläche; `true`, wenn `id` dazugehört.
    pub(super) fn run_own_designs(&mut self, id: &str) -> bool {
        match id {
            "view.designImport" => self.pick_designs(),
            "view.designExport" => self.export_design(None),
            _ => return false,
        }
        true
    }

    /// Ein eigenes Design oder (`None`) das der Map als Datei speichern.
    fn export_design(&mut self, own: Option<&str>) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let name = own.map_or_else(|| self.title_text(), String::from);
            let file = format!("{}.{}", designs::file_stem(&name), designs::EXT);
            let Some(p) = native::FileDlg::new().add_filter(tr("Mindfrei-Design"), &[designs::EXT]).set_file_name(file).save_file() else { return };
            let mut q = json!({"path": p.to_string_lossy()});
            match own {
                Some(n) => q["own"] = json!(n),
                // so heißt es beim Empfänger wie die Datei
                None => q["name"] = json!(p.file_stem().map(|s| s.to_string_lossy()).unwrap_or_default()),
            }
            if self.exec("style.export", q).is_some() {
                self.status = trf("Design exportiert: {}", &[&p.display()]);
            }
        }
        #[cfg(target_arch = "wasm32")]
        let _ = own;
    }

    fn pick_designs(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(files) = native::FileDlg::new().add_filter(tr("Mindfrei-Design"), &[designs::EXT]).pick_files() {
            self.import_designs(&files);
        }
    }

    /// Nimmt Designdateien auf. Eine einzelne gilt gleich für die Map (Rückgängig nimmt das zurück).
    pub(super) fn import_designs(&mut self, files: &[PathBuf]) {
        self.commit_edit();
        let one = files.len() == 1;
        let (mut names, mut errors, mut fonts) = (Vec::new(), Vec::new(), Vec::new());
        for f in files {
            match self.s.execute("style.import", json!({"path": f.to_string_lossy(), "apply": one})) {
                Ok(v) => {
                    names.extend(v["name"].as_str().map(String::from));
                    fonts.extend(v["missingFont"].as_str().map(String::from));
                }
                Err(e) if one => errors.push(crate::i18n::tr_dyn(&e)),
                Err(e) => errors.push(format!("{}: {}", f.file_name().unwrap_or_default().to_string_lossy(), crate::i18n::tr_dyn(&e))),
            }
        }
        match names.as_slice() {
            [] => {}
            [n] if one => self.status = trf("Design „{}“ importiert und angewendet", &[n]),
            _ => self.status = trf("{} Designs importiert. Sie stehen unter Layout › Alle Designs.", &[&names.len()]),
        }
        fonts.dedup();
        if !errors.is_empty() {
            self.failed(&errors.join("\n"));
        } else if !fonts.is_empty() {
            self.no_change(Some("Design importieren"), &trf("Die Schrift „{}“ ist hier nicht installiert, Mindfrei zeigt eine ähnliche.", &[&fonts.join(", ")]));
        }
    }

    /// Bis 0.7.2 standen eigene Designs in den Einstellungen; ergibt, was sich nicht ablegen ließ.
    pub(super) fn move_designs(old: Vec<(String, String)>) -> Vec<(String, String)> {
        let Some(dir) = designs::dir() else { return old };
        old.into_iter().filter(|(n, st)| designs::add(&dir, OwnDesign::new(n, &crate::model::MapStyle::decode(st), None)).is_err()).collect()
    }
}

/// Abschnitt „Eigene Designs“ der Galerien. `only_colors`: im Fenster „Farben“, dort übernimmt ein Klick nur
/// ihre Farben; Designs ohne passende Farben fehlen.
pub(super) fn section(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, only_colors: bool) {
    let style = app.s.map.style.clone();
    let mut list = designs::list().to_vec();
    if only_colors {
        list.retain(|d| colors_of(&style, d).is_some());
    }
    let chosen = mindfrei_core::design_groups::load();
    let open = ribbon::design_groups::head(app, ui, k, &chosen, mindfrei_core::design_groups::OWN, list.len());
    ui.add_space(3.0);
    if !open {
        return;
    }
    let now = OwnDesign::of("", &app.s.map);
    let mut act = None;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        for row in list.chunks(PER_ROW) {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                for d in row {
                    let colors = if only_colors { colors_of(&style, d) } else { None };
                    act = tile(app, ui, k, d, &now, colors).or(act.take());
                }
            });
        }
    });
    ui.add_space(4.0);
    // passt die Schaltfläche nicht daneben, steht sie darunter
    ui.horizontal_wrapped(|ui| {
        ui.add_space(8.0);
        syslook::menu_fields(ui, |ui| ui.add(egui::TextEdit::singleline(&mut app.design_name).hint_text(tr("Name")).desired_width(110.0)));
        let name = app.design_name.trim().to_string();
        if ui.button_if(gate(!name.is_empty(), "Zuerst einen Namen eingeben"), "Aktuelles Design speichern").clicked() && app.exec("style.save", json!({"name": name, "overwrite": true})).is_some() {
            app.design_name.clear();
        }
    });
    #[cfg(not(target_arch = "wasm32"))]
    {
        if office::menu_row(ui, k, Lead::Icon(Icon::Import), tr("Design importieren …"), "", false, true).clicked() {
            ui.close();
            app.run("view.designImport");
        }
        if office::menu_row(ui, k, Lead::Icon(Icon::Export), tr("Aktuelles Design exportieren …"), "", false, true).clicked() {
            ui.close();
            app.run("view.designExport");
        }
    }
    match act {
        Some(Do::Apply(cmd, arg)) => {
            app.exec(cmd, arg);
            ui.close();
        }
        Some(Do::Export(n)) => {
            ui.close();
            app.export_design(Some(&n));
        }
        Some(Do::Delete(n)) => {
            ui.close();
            app.ask_to_drop_design(&n);
        }
        None => {}
    }
}

/// Karte eines eigenen Designs, in der Galerie wie vorne im Menüband.
pub(super) fn card(app: &Mindfrei, ui: &mut Ui, k: &Tok, d: &OwnDesign, on: bool, size: Vec2) -> egui::Response {
    card_with(app, ui, k, d, on, size).tip(tr(APPLY))
}

fn card_with(app: &Mindfrei, ui: &mut Ui, k: &Tok, d: &OwnDesign, on: bool, size: Vec2) -> egui::Response {
    gallery_card_of(ui, k, &d.name, on, size, |p, rect| {
        let mut m = sample_map(&d.style);
        let root = m.root;
        m.nodes[root].set_prop(crate::model::P_BG_IMAGE, d.image.as_deref());
        map_thumb(app, p, rect, &m);
    })
}

/// `colors`: nur diese Farben übernehmen (siehe [`colors_of`]).
fn tile(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, d: &OwnDesign, now: &OwnDesign, colors: Option<(&'static str, serde_json::Value, crate::model::MapStyle)>) -> Option<Do> {
    let mut act = None;
    let whole = colors.is_none();
    let (cmd, arg, look) = match colors {
        Some((cmd, arg, style)) => (cmd, arg, OwnDesign { name: d.name.clone(), style, image: None }),
        None => ("style.apply", json!({"name": d.name}), d.clone()),
    };
    let on = look.style == now.style && (!whole || look.image == now.image);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
        let r = card_with(app, ui, k, &look, on, GALLERY_CARD).tip(tr(if whole { APPLY } else { "Nur die Farben dieses Designs übernehmen" }));
        if whole {
            ribbon::design_favorites::mark(app, ui, k, &r, &d.name, true);
        }
        if r.hovered() {
            app.offer_map(cmd, arg.clone());
        }
        if r.clicked() {
            act = Some(Do::Apply(cmd, arg.clone()));
        }
        ui.vertical(|ui| {
            let mut small = |icon, tip| chrome::icon_button(ui, k, icon, k.text, tip, vec2(24.0, 24.0)).clicked();
            if cfg!(not(target_arch = "wasm32")) && small(Icon::Export, "Dieses Design als Datei exportieren") {
                act = Some(Do::Export(d.name.clone()));
            }
            if small(Icon::Close, "Dieses Design löschen") {
                act = Some(Do::Delete(d.name.clone()));
            }
        });
    });
    act
}

#[cfg(test)]
mod tests;
