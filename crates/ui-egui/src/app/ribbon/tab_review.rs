//! Register Überprüfen, aufgebaut wie in Word: Rechtschreibung, Kommentare, Versionen, Schützen.

use super::*;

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
    group(ui, k, "Kommentare", |ui| {
        if big(ui, k, Icon::Comment, "Neuer\nKommentar", "Kommentar mit Name und Datum an den ausgewählten Punkt hängen", false, app.gate("node.commentEdit")).clicked() {
            app.run("node.commentEdit");
        }
        column(ui, |ui| {
            comment_delete_button(app, ui, k);
            if small(ui, k, Icon::CommentPrev, "Vorheriger", "Zum vorigen Kommentar", false, app.gate("comment.prev")).clicked() {
                app.run("comment.prev");
            }
            if small(ui, k, Icon::CommentNext, "Nächster", "Zum nächsten Kommentar", false, app.gate("comment.next")).clicked() {
                app.run("comment.next");
            }
        });
        let open = app.review_pane() == Some(crate::app::review_ui::Pane::Comments);
        if big(ui, k, Icon::CommentsShow, "Kommentare\nanzeigen", "Alle Kommentare der Map links als Liste zeigen", open, true).clicked() {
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
    let auto = crate::i18n::trf("Automatisch ({})", &[&app.spell_lang()]);
    app.spell_lang = chosen;
    if ui.selectable_label(app.spell_lang.is_none(), auto).clicked() {
        app.spell_lang = None;
    }
    for d in mindfrei_core::spell::available() {
        if ui.selectable_label(app.spell_lang.as_deref() == Some(d.lang.as_str()), &d.lang).clicked() {
            app.spell_lang = Some(d.lang.clone());
        }
    }
}
