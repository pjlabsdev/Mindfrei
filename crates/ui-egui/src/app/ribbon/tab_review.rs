//! Register Überprüfen, aufgebaut wie in Word: Rechtschreibung, Kommentare, Versionen, Schützen.

use super::*;
use crate::app::sheet_ui::office::{self, Lead};
use mindfrei_core::spell::lang_name;

pub(super) fn tab_review(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    group(ui, k, "Rechtschreibung", |ui| {
        if big(ui, k, Icon::Spelling, "Recht-\nschreibung", "Rechtschreibung der ganzen Map prüfen (F7)", false, true).clicked() {
            app.run("spell.dialog");
        }
        column(ui, |ui| {
            if check(ui, "Beim Schreiben prüfen", "Falsch geschriebene Wörter beim Bearbeiten rot unterstreichen", app.spell_check) {
                app.run("spell.toggle");
            }
            spell_language_button(app, ui, k);
            if small(ui, k, Icon::WordCount, "Wörter zählen", "Punkte, Wörter und Zeichen der Map oder der Auswahl zählen", false, true).clicked() {
                app.run("words.count");
            }
        });
    });
    group(ui, k, "Sprachausgabe", |ui| {
        let tip = if app.reading.is_some() { "Vorlesen beenden (Esc)" } else { "Die ausgewählten Punkte mit ihren Unterpunkten vorlesen, beim zentralen Thema die ganze Map" };
        if big(ui, k, Icon::ReadAloud, "Laut\nvorlesen", tip, app.reading.is_some(), true).clicked() {
            app.run("speech.toggle");
        }
    });
    group(ui, k, "Kommentare", |ui| {
        if big(ui, k, Icon::Comment, "Neuer\nKommentar", "Kommentar mit Name und Datum an den ausgewählten Punkt hängen", false, app.gate("node.commentEdit")).clicked() {
            app.run("node.commentEdit");
        }
        column(ui, |ui| {
            comment_delete_button(app, ui, k);
            let done = app.current_thread().is_some_and(|t| t.resolved());
            if small(ui, k, Icon::CommentResolve, "Auflösen", "Thread auflösen oder erneut öffnen", done, app.gate("comment.resolve")).clicked() {
                app.run("comment.resolve");
            }
        });
        column(ui, |ui| {
            if small(ui, k, Icon::CommentPrev, "Vorheriger", "Zum vorigen Kommentar", false, app.gate("comment.prev")).clicked() {
                app.run("comment.prev");
            }
            if small(ui, k, Icon::CommentNext, "Nächster", "Zum nächsten Kommentar", false, app.gate("comment.next")).clicked() {
                app.run("comment.next");
            }
        });
        if big(ui, k, Icon::CommentsShow, "Kommentare\nanzeigen", "Alle Kommentare der Map rechts als Liste zeigen", app.review.comments, true).clicked() {
            app.run("view.comments");
        }
    });
    #[cfg(not(target_arch = "wasm32"))]
    group(ui, k, "Versionen", |ui| {
        if big(ui, k, Icon::Compare, "Versionen", "Frühere Stände der Datei ansehen und wiederherstellen", false, app.gate("file.versions")).clicked() {
            app.run("file.versions");
        }
        if big(ui, k, Icon::Save, "Version\nsichern", "Jetzigen Stand der Datei als Version behalten", false, app.gate("file.backup")).clicked() {
            app.run("file.backup");
        }
    });
    group(ui, k, "Schützen", |ui| {
        protect_button(app, ui, k);
    });
}

/// Wörterbücher dieses Rechners, wie unter Einstellungen › Rechtschreibung.
pub(super) fn language_menu(app: &mut Mindfrei, ui: &mut Ui) {
    let chosen = app.spell_lang.take();
    let auto = crate::i18n::trf("Automatisch ({})", &[&lang_name(&app.spell_lang())]);
    app.spell_lang = chosen;
    let k = Tok::palette(ui.visuals().dark_mode);
    // so breit wie der längste Eintrag; der Mac kennt rund 40 Sprachen
    ui.set_max_width(200.0);
    if office::menu_row(ui, &k, Lead::None, &auto, "", app.spell_lang.is_none(), true).clicked() {
        app.spell_lang = None;
    }
    let mut dicts: Vec<(String, String)> = mindfrei_core::spell::available().into_iter().map(|d| (lang_name(&d.lang), d.lang)).collect();
    dicts.sort();
    egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
        for (name, lang) in dicts {
            if office::menu_row(ui, &k, Lead::None, &name, "", app.spell_lang.as_deref() == Some(lang.as_str()), true).clicked() {
                app.spell_lang = Some(lang);
            }
        }
    });
}
