//! Seite Einstellungen, aufgebaut wie die Optionen in Word: links die Kategorien, rechts oben ein
//! Satz zum Zweck der Seite, darunter graue Balken je Abschnitt und Zeilen aus Beschriftung und Feld.
//! Bausteine in `options/rows.rs`, die Seiten nach Themen daneben.

use super::*;
use crate::app::syslook::SysUi as _;

mod advanced;
mod autocorrect;
mod developer;
mod editing;
pub(in crate::app) mod find;
mod general;
pub(super) mod rows;
#[cfg(test)]
mod tests;
mod text;
use rows::{band, hint, Row};

/// Kategorien der Einstellungen, in der Reihenfolge der Liste.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum OptCat {
    #[default]
    General,
    Display,
    Editing,
    Spelling,
    Gantt,
    Fonts,
    Saving,
    Language,
    QuickAccess,
    Shortcuts,
    Updates,
    Advanced,
    Developer,
}

impl OptCat {
    pub(crate) const ALL: [OptCat; 13] = [
        OptCat::General,
        OptCat::Display,
        OptCat::Editing,
        OptCat::Spelling,
        OptCat::Gantt,
        OptCat::Fonts,
        OptCat::Saving,
        OptCat::Language,
        OptCat::QuickAccess,
        OptCat::Shortcuts,
        OptCat::Updates,
        OptCat::Advanced,
        OptCat::Developer,
    ];

    pub(in crate::app) fn label(self) -> &'static str {
        match self {
            OptCat::General => "Allgemein",
            OptCat::Display => "Anzeige",
            OptCat::Editing => "Bearbeiten",
            OptCat::Spelling => "Rechtschreibung",
            OptCat::Gantt => "Gantt",
            OptCat::Fonts => "Schriften",
            OptCat::Saving => "Speichern",
            OptCat::Language => "Sprache",
            OptCat::QuickAccess => "Symbolleiste für den Schnellzugriff",
            OptCat::Shortcuts => "Tastenkürzel",
            OptCat::Updates => "Updates",
            OptCat::Advanced => "Erweitert",
            OptCat::Developer => "Entwickler",
        }
    }

    /// Satz oben auf der Seite: was hier eingestellt wird.
    fn about(self) -> &'static str {
        match self {
            OptCat::General => "Name, Aussehen und Start von Mindfrei festlegen.",
            OptCat::Display => "Festlegen, was im Fenster zu sehen ist.",
            OptCat::Editing => "Festlegen, was Maus, Kopieren und Einfügen tun.",
            OptCat::Spelling => "Rechtschreibprüfung und Wörterbuch wählen.",
            OptCat::Gantt => "Zeitachse und Sammelbalken der Gantt-Ansicht einstellen.",
            OptCat::Fonts => "Schriften der Oberfläche und neuer Maps wählen.",
            OptCat::Saving => "Festlegen, wie Mindmaps gespeichert und gesichert werden.",
            OptCat::Language => "Sprache der Menüs, Fenster und der Hilfe wählen.",
            OptCat::QuickAccess => "Befehle für die Symbolleiste für den Schnellzugriff wählen.",
            OptCat::Shortcuts => "Eigene Tastenkürzel vergeben und alle Kürzel nachschlagen.",
            OptCat::Updates => "Festlegen, wann Mindfrei nach neuen Versionen sucht.",
            OptCat::Advanced => "KI-Assistenten verbinden, Einstellungen übertragen oder zurücksetzen.",
            OptCat::Developer => "Alles mitschreiben, was Mindfrei tut, um Fehler zu finden.",
        }
    }

    fn icon(self) -> Icon {
        match self {
            OptCat::General => Icon::Settings,
            OptCat::Display => Icon::Panel,
            OptCat::Editing => Icon::Edit,
            OptCat::Spelling => Icon::Spelling,
            OptCat::Gantt => Icon::Gantt,
            OptCat::Fonts => Icon::TextColor,
            OptCat::Saving => Icon::Save,
            OptCat::Language => Icon::Language,
            OptCat::QuickAccess => Icon::Favorite,
            OptCat::Shortcuts => Icon::Keyboard,
            OptCat::Updates => Icon::Update,
            OptCat::Advanced => Icon::Command,
            OptCat::Developer => Icon::Macro,
        }
    }

    /// Hier beginnt in der Liste eine neue Gruppe (dünne Linie darüber).
    fn starts_group(self) -> bool {
        matches!(self, OptCat::QuickAccess | OptCat::Updates)
    }
}

/// So hoch ist die Liste der Kategorien ungefähr.
const LIST_H: f32 = 512.0;

/// Einstellungen: links die Kategorien, rechts die Seite. Alles wirkt sofort und bleibt gespeichert.
pub(super) fn options_page(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    // im schmalen Fenster stehen die Kategorien als Liste über der Seite
    if ui.available_width() < 640.0 {
        let width = ui.available_width().min(300.0) - 16.0;
        let found = find::search_field(app, ui, k, width);
        ui.add_space(10.0);
        if found {
            find::results(app, ui, k);
            return;
        }
        crate::app::syslook::combo("pj_opt_cat").width(ui.available_width().min(300.0)).selected_text(crate::i18n::tr(app.opt_cat.label())).show_ui(ui, |ui| {
            for c in OptCat::ALL {
                ui.selectable_value(&mut app.opt_cat, c, crate::i18n::tr(c.label()));
            }
        });
        ui.add_space(16.0);
        options_body(app, ui, k);
        return;
    }
    ui.horizontal_top(|ui| {
        let mut found = false;
        ui.allocate_ui_with_layout(vec2(210.0, 400.0), egui::Layout::top_down_justified(egui::Align::Min), |ui| {
            // wie in Word bleiben die Kategorien stehen, wenn die Seite rollt; in ganz niedrigen Fenstern rollen sie mit
            if ui.clip_rect().height() > LIST_H + 90.0 {
                ui.add_space((ui.clip_rect().top() + 26.0 - ui.cursor().top()).max(0.0));
            }
            found = find::search_field(app, ui, k, 194.0);
            ui.add_space(10.0);
            grey_choice(ui, k);
            ui.spacing_mut().button_padding = vec2(10.0, 7.0);
            ui.spacing_mut().item_spacing.y = 2.0;
            for c in OptCat::ALL {
                if c.starts_group() {
                    ui.add_space(5.0);
                    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
                    ui.painter().hline(r.x_range().shrink(10.0), r.center().y, Stroke::new(1.0, k.separator));
                    ui.add_space(5.0);
                }
                if ui.selectable_label(app.opt_cat == c && !found, RichText::new(crate::i18n::tr(c.label())).size(13.5)).clicked() {
                    app.opt_cat = c;
                    app.opt_find.query.clear();
                }
            }
        });
        ui.add_space(6.0);
        ui.separator();
        ui.add_space(10.0);
        ui.vertical(|ui| if found { find::results(app, ui, k) } else { options_body(app, ui, k) });
    });
}

fn options_body(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    // zwei Listen nebeneinander brauchen mehr Platz als Text
    let max: f32 = if app.opt_cat == OptCat::QuickAccess { 720.0 } else { 640.0 };
    ui.set_max_width(max.min(ui.available_width()));
    ui.spacing_mut().item_spacing.y = 6.0;
    let cat = app.opt_cat;
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover());
        icons::paint(ui.painter(), r.shrink(2.0), cat.icon(), k.text, k.accent);
        ui.add_space(4.0);
        ui.add(egui::Label::new(RichText::new(crate::i18n::tr(cat.about())).size(15.0).color(k.text)).wrap());
    });
    page(app, ui, k, cat);
}

/// Der Inhalt einer Seite unter ihrem Satz zum Zweck.
fn page(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, cat: OptCat) {
    match cat {
        OptCat::General => general::general(app, ui, k),
        OptCat::Display => general::display(app, ui, k),
        OptCat::Editing => editing::editing(app, ui, k),
        OptCat::Spelling => text::spelling(app, ui, k),
        OptCat::Gantt => super::options_gantt::opt_gantt(app, ui, k),
        OptCat::Fonts => text::fonts(app, ui, k),
        OptCat::Saving => advanced::saving(app, ui, k),
        OptCat::Language => text::language(app, ui, k),
        OptCat::QuickAccess => {
            band(ui, k, "Symbolleiste anpassen");
            if !find::collecting(ui) {
                app.quick_options(ui);
            }
        }
        OptCat::Shortcuts => advanced::shortcuts(app, ui, k),
        OptCat::Updates => advanced::updates(app, ui, k),
        OptCat::Advanced => advanced::advanced(app, ui, k),
        OptCat::Developer => developer::developer(app, ui, k),
    }
}
