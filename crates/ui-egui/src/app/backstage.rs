//! Backstage-Ansicht des Registers „Datei“: eine ganzseitige Ansicht, die Menüband und
//! Arbeitsfläche ersetzt, bis Esc oder „Zurück“ zur Mindmap führt.
//!
//! Aufbau nach dem Vorbild von GridCraft (github.com/storytold/gridcraft, MIT/Apache-2.0):
//! links eine Navigationsspalte in der Fensterfarbe wie im Startfenster von Word, rechts die gewählte Seite.

use super::icons::{self, Icon};
use super::ribbon::Tok;
use super::*;
use egui::{RichText, Ui};

mod print_export;
mod choice;
mod page_setup;
mod preview;
pub use preview::Preview;
use choice::content_choice;
use page_setup::page_setup;
#[cfg(not(target_arch = "wasm32"))]
use preview::preview;
mod pages;
mod templates;
mod recent_list;
mod info;
#[cfg(not(target_arch = "wasm32"))]
mod save_as;
mod options;
mod options_gantt;
pub(in crate::app) use options_gantt::{axis_fields, plan_fields, summary_fields, DIALOG_LABEL_W};
pub use print_export::*;
use pages::*;
use templates::templates;
use info::info;
pub(super) use info::when;
pub use save_as::SavePage;
pub(in crate::app) use save_as::type_name;
use recent_list::recent;
pub(crate) use pages::with_ext;
#[cfg(not(target_arch = "wasm32"))]
pub(in crate::app) use pages::{section, square_button};
pub use options::*;

pub(super) const NAV_W: f32 = 196.0;
const CONTENT_W: f32 = 780.0;
/// Zeilen der linken Spalte und die Abstände dazwischen
const NAV_ROWS: f32 = 13.0;
const NAV_GAPS: f32 = 27.0;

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
    pub(super) fn label(self) -> &'static str {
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
    /// Seite gerade erst geöffnet und noch nichts angesteuert: das wichtigste Feld bekommt den Fokus
    fresh: bool,
    /// das ganze Programm, mit allen Fenstern
    #[cfg(not(target_arch = "wasm32"))]
    quit: bool,
}

/// Bleibt der Bereich „Datei“ offen, wenn `id` von hier aus läuft (Titelleiste, Mac-Menü)? Sonst
/// macht er Platz: Der Befehl wirkt auf der Arbeitsfläche oder öffnet dort ein Fenster.
pub(super) fn stays_for(id: &str) -> bool {
    id.starts_with("view.ui")
        || id.starts_with("dev.")
        || ["file.print", "file.reveal", "file.copyPath", "file.autosave", "help.manual", "help.update", "view.darkMode", "window.minimize", "window.next", "window.prev", "app.quit", "app.close"].contains(&id)
}

/// Zeigt dieses Bild die Seite zum ersten Mal, seit sie offen ist?
fn just_opened(ctx: &egui::Context, page: Page) -> bool {
    let (id, now) = (egui::Id::unique("pj_backstage_open"), ctx.cumulative_frame_nr());
    ctx.data_mut(|d| {
        let last: Option<(Page, u64, u64)> = d.get_temp(id);
        let since = last.filter(|l| l.0 == page && l.1 + 1 >= now).map_or(now, |l| l.2);
        d.insert_temp(id, (page, now, since));
        since == now
    })
}

/// Rahmen um das mit Tabulator oder Pfeiltasten angesteuerte Element: Zeilen, Kacheln und
/// Vorschaubilder malen sich hier selbst und zeigten sonst nicht, was die Eingabetaste auslöst.
fn focus_ring(root: &Ui, k: &Tok) {
    let ctx = root.ctx();
    let Some(id) = ctx.memory(|m| m.focused().filter(|_| m.focused_via().is_some_and(|d| d != egui::FocusDirection::None))) else { return };
    if ctx.text_edit_focused() {
        return;
    }
    let Some(r) = ctx.viewport(|v| v.this_pass.widgets.get(id).filter(|w| w.layer_id == root.layer_id()).map(|w| w.interact_rect)) else { return };
    ctx.layer_painter(root.layer_id()).rect_stroke(r.shrink(1.0), 5.0, Stroke::new(2.0, k.text), StrokeKind::Inside);
}

pub fn show(app: &mut Mindfrei, root: &mut Ui) {
    let Some(page) = app.backstage else { return };
    let list = egui::Popup::is_any_open(root.ctx());
    let k = Tok::of(app.theme());
    let t = app.theme().clone();
    let opened = just_opened(root.ctx(), page);
    if opened {
        app.recent_find.clear();
    }
    let mut out = Out { fresh: opened && !ui_has_focus(root), ..Default::default() };
    if page != Page::Export {
        app.exported = None;
    }
    // die Seite schiebt sich von links herein, beim Wechsel zwischen Seiten blendet nur der Inhalt über
    root.painter().rect_filled(root.available_rect_before_wrap(), 0.0, k.card);
    let come = dialog::entering(root.ctx(), egui::Id::unique("pj_backstage"), motion::SHORT);
    let turn = motion::since(root.ctx(), egui::Id::unique("pj_backstage_page"), &page, motion::SHORT);
    let slide = (-24.0 * (1.0 - come)) as i8;
    egui::Panel::left("backstage_nav")
        .exact_size(NAV_W)
        .resizable(false)
        .show_separator_line(false)
        .frame(egui::Frame::NONE.fill(k.window).inner_margin(egui::Margin { left: slide, right: -slide, top: 10, bottom: 10 }))
        .show(root, |ui| {
            ui.multiply_opacity(come);
            ui.spacing_mut().item_spacing.y = 0.0;
            // niedriges Fenster: die Zeilen rücken zusammen, damit alle zu sehen sind
            ui.spacing_mut().interact_size.y = ((ui.available_height() - NAV_GAPS) / NAV_ROWS).floor().clamp(26.0, 40.0);
            if nav_item(ui, &k, Icon::Back, "Zurück", false).clicked() {
                out.close = true;
            }
            ui.add_space(10.0);
            for p in [Page::Home, Page::New, Page::Open] {
                if nav_item(ui, &k, p.icon(), p.label(), page == p).clicked() {
                    out.page = Some(p);
                }
            }
            nav_separator(ui, &k);
            if nav_item(ui, &k, Icon::Info, "Informationen", page == Page::Info).clicked() {
                out.page = Some(Page::Info);
            }
            if nav_item(ui, &k, Icon::Save, "Speichern", false).clicked() {
                if app.s.path.is_some() {
                    if app.save(false) {
                        out.close = true;
                    }
                } else {
                    out.page = Some(Page::SaveAs);
                }
            }
            for p in [Page::SaveAs, Page::Print, Page::Export] {
                if nav_item(ui, &k, p.icon(), p.label(), page == p).clicked() {
                    out.page = Some(p);
                }
            }
            if nav_item(ui, &k, Icon::Import, "Importieren", false).clicked() {
                app.request(Pending::Import);
                out.close = true;
            }
            if nav_item(ui, &k, Icon::Close, "Schließen", false).clicked() {
                #[cfg(not(target_arch = "wasm32"))]
                app.close_map(ui.ctx());
                #[cfg(target_arch = "wasm32")]
                app.request(Pending::Template(0));
                out.close = true;
            }
            #[cfg(not(target_arch = "wasm32"))]
            ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                if nav_item(ui, &k, Icon::Close, "Beenden", false).clicked() {
                    out.quit = true;
                }
                if nav_item(ui, &k, Page::Options.icon(), "Einstellungen", page == Page::Options).clicked() {
                    out.page = Some(Page::Options);
                }
            });
        });
    egui::CentralPanel::default().frame(egui::Frame::NONE.fill(k.card)).show(root, |ui| {
        ui.multiply_opacity(come.min(turn));
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            egui::Frame::NONE.inner_margin(egui::Margin { left: 44 + slide, right: 32 - slide, top: 26, bottom: 32 }).show(ui, |ui| {
                // Drucken und Exportieren nutzen die ganze Breite für die Vorschau, Neu für die Vorlagen,
                // Einstellungen teilen sie selbst auf
                if !matches!(page, Page::New | Page::Print | Page::Export | Page::Options | Page::SaveAs | Page::Info) {
                    ui.set_max_width(CONTENT_W.min(ui.available_width()));
                }
                let heading = if page == Page::Home { greeting() } else { crate::i18n::tr(page.label()).to_string() };
                ui.label(RichText::new(heading).size(28.0).color(k.text));
                ui.add_space(18.0);
                match page {
                    Page::Home => {
                        section(ui, &k, "Neu");
                        templates(app, ui, &k, &t, &mut out, 3);
                        ui.add_space(26.0);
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
                        recent(app, ui, &k, &mut out);
                    }
                    Page::Info => info(app, ui, &k, &mut out),
                    Page::SaveAs => save_as::save_as_page(app, ui, &k, &mut out),
                    Page::Print => print_page(app, ui, &k, &mut out),
                    Page::Options => options_page(app, ui, &k),
                    Page::Export => export_page(app, ui, &k),
                }
            });
        });
    });

    focus_ring(root, &k);
    if !ui_has_focus(root) && root.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        // eine offene Liste schließt zuerst, die Seite erst beim nächsten Mal
        out.close |= !list;
    }
    if let Some(p) = out.page {
        app.backstage = Some(p);
    }
    if out.close {
        app.backstage = None;
    }
    #[cfg(not(target_arch = "wasm32"))]
    if out.quit {
        app.backstage = None;
        app.quit(root.ctx());
    }
}

#[cfg(test)]
mod tests;
