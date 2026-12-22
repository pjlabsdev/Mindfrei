//! Backstage-Ansicht des Registers „Datei“: eine ganzseitige Ansicht, die Menüband und
//! Arbeitsfläche ersetzt, bis Esc oder „Zurück“ zur Mindmap führt.
//!
//! Aufbau nach dem Vorbild von GridCraft (github.com/storytold/gridcraft, MIT/Apache-2.0):
//! links eine Navigationsspalte in der Akzentfarbe, rechts die gewählte Seite.

use super::icons::{self, Icon};
use super::ribbon::Tok;
use super::*;
use egui::{RichText, Ui};

mod print_export;
mod choice;
mod preview;
pub use preview::Preview;
use choice::content_choice;
#[cfg(not(target_arch = "wasm32"))]
use preview::preview;
mod pages;
mod options;
mod options_behaviour;
pub use print_export::*;
use pages::*;
pub(crate) use pages::with_ext;
#[cfg(not(target_arch = "wasm32"))]
pub(in crate::app) use pages::tile_row_text;
pub use options::*;

const NAV_W: f32 = 196.0;
const CONTENT_W: f32 = 780.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Home,
    New,
    Open,
    Info,
    SaveAs,
    Export,
    Print,
    Options,
}

impl Page {
    fn label(self) -> &'static str {
        match self {
            Page::Home => "Start",
            Page::New => "Neu",
            Page::Open => "Öffnen",
            Page::Info => "Informationen",
            Page::SaveAs => "Speichern unter",
            Page::Export => "Exportieren",
            Page::Print => "Drucken",
            Page::Options => "Einstellungen",
        }
    }
    fn icon(self) -> Icon {
        match self {
            Page::Home => Icon::Home,
            Page::New => Icon::New,
            Page::Open => Icon::Open,
            Page::Info => Icon::Info,
            Page::SaveAs => Icon::Save,
            Page::Export => Icon::Export,
            Page::Print => Icon::Print,
            Page::Options => Icon::Settings,
        }
    }
}

pub use crate::templates::TEMPLATES;

#[derive(Default)]
struct Out {
    close: bool,
    page: Option<Page>,
    quit: bool,
}

pub fn show(app: &mut Mindfrei, root: &mut Ui) {
    let Some(page) = app.backstage else { return };
    let k = Tok::of(app.theme());
    let t = app.theme().clone();
    let mut out = Out::default();
    let (nav_bg, nav_text, nav_sel) = if t.dark {
        (Color32::from_rgb(0x12, 0x3d, 0x3f), k.text, Color32::from_white_alpha(30))
    } else {
        (k.accent, Color32::WHITE, Color32::from_black_alpha(46))
    };
    egui::Panel::left("backstage_nav")
        .exact_size(NAV_W)
        .resizable(false)
        .show_separator_line(false)
        .frame(egui::Frame::NONE.fill(nav_bg).inner_margin(egui::Margin { left: 0, right: 0, top: 10, bottom: 10 }))
        .show(root, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            if nav_item(ui, Icon::Back, "Zurück", false, nav_text, nav_sel).clicked() {
                out.close = true;
            }
            ui.add_space(10.0);
            for p in [Page::Home, Page::New, Page::Open] {
                if nav_item(ui, p.icon(), p.label(), page == p, nav_text, nav_sel).clicked() {
                    out.page = Some(p);
                }
            }
            nav_separator(ui, nav_text);
            if nav_item(ui, Icon::Info, "Informationen", page == Page::Info, nav_text, nav_sel).clicked() {
                out.page = Some(Page::Info);
            }
            if nav_item(ui, Icon::Save, "Speichern", false, nav_text, nav_sel).clicked() {
                if app.s.path.is_some() {
                    if app.save(false) {
                        out.close = true;
                    }
                } else {
                    out.page = Some(Page::SaveAs);
                }
            }
            if nav_item(ui, Icon::Import, "Importieren", false, nav_text, nav_sel).clicked() {
                app.request(Pending::Import);
                out.close = true;
            }
            for p in [Page::SaveAs, Page::Print, Page::Export] {
                if nav_item(ui, p.icon(), p.label(), page == p, nav_text, nav_sel).clicked() {
                    out.page = Some(p);
                }
            }
            if nav_item(ui, Icon::Close, "Schließen", false, nav_text, nav_sel).clicked() {
                app.request(Pending::Template(0));
                out.close = true;
            }
            #[cfg(not(target_arch = "wasm32"))]
            ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                if nav_item(ui, Icon::Close, "Beenden", false, nav_text, nav_sel).clicked() {
                    out.quit = true;
                }
                if nav_item(ui, Page::Options.icon(), "Einstellungen", page == Page::Options, nav_text, nav_sel).clicked() {
                    out.page = Some(Page::Options);
                }
            });
        });
    egui::CentralPanel::default().frame(egui::Frame::NONE.fill(k.card)).show(root, |ui| {
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            egui::Frame::NONE.inner_margin(egui::Margin { left: 44, right: 32, top: 26, bottom: 32 }).show(ui, |ui| {
                // Drucken und Exportieren nutzen die ganze Breite für die Vorschau
                if !matches!(page, Page::Print | Page::Export) {
                    ui.set_max_width(CONTENT_W);
                }
                let heading = if page == Page::Home { greeting() } else { crate::i18n::tr(page.label()).to_string() };
                ui.label(RichText::new(heading).size(28.0).color(k.text));
                ui.add_space(18.0);
                match page {
                    Page::Home => {
                        section(ui, &k, "Neu");
                        templates(app, ui, &k, &t, &mut out, 3);
                        ui.add_space(26.0);
                        section(ui, &k, "Zuletzt verwendet");
                        recent(app, ui, &k, &mut out);
                    }
                    Page::New => templates(app, ui, &k, &t, &mut out, TEMPLATES.len()),
                    Page::Open => {
                        #[cfg(not(target_arch = "wasm32"))]
                        if tile_row(ui, &k, Icon::Open, "Durchsuchen …", "Eine .mm-Datei von Freeplane, FreeMind oder Mindfrei öffnen").clicked() {
                            app.request(Pending::Open);
                            out.close = true;
                        }
                        ui.add_space(20.0);
                        section(ui, &k, "Zuletzt verwendet");
                        recent(app, ui, &k, &mut out);
                    }
                    Page::Info => info(app, ui, &k),
                    Page::SaveAs => {
                        let target = app.s.path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| crate::i18n::tr("noch nicht gespeichert").into());
                        ui.label(RichText::new(crate::i18n::trf("Aktuell: {}", &[&target])).color(k.dim));
                        ui.add_space(12.0);
                        #[cfg(not(target_arch = "wasm32"))]
                        if tile_row(ui, &k, Icon::Save, "Speicherort wählen …", "Als .mm speichern – lesbar in Freeplane und FreeMind").clicked()
                            && app.save(true)
                        {
                            out.close = true;
                        }
                    }
                    Page::Print => print_page(app, ui, &k, &mut out),
                    Page::Options => options_page(app, ui, &k),
                    Page::Export => export_page(app, ui, &k),
                }
            });
        });
    });

    if !ui_has_focus(root) && root.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        out.close = true;
    }
    if let Some(p) = out.page {
        app.backstage = Some(p);
    }
    if out.close {
        app.backstage = None;
    }
    if out.quit {
        app.backstage = None;
        root.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
    }
}

