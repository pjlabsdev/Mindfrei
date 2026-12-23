//! Register Überprüfen, aufgebaut wie in Word: Rechtschreibung, Kommentare, Versionen, Schützen.

use super::*;
use crate::app::syslook::{icon_item, popup};

pub(super) fn tab_review(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    group(ui, k, "Rechtschreibung", |ui| {
        if big(ui, k, Icon::Spelling, "Recht-\nschreibung", "Rechtschreibung der ganzen Map prüfen (F7)", false, true).clicked() {
            app.run("spell.dialog");
        }
        column(ui, |ui| {
            if check(ui, "Beim Schreiben prüfen", "Falsch geschriebene Wörter beim Bearbeiten rot unterstreichen", app.spell_check) {
                app.run("spell.toggle");
            }
            let b = small_menu(ui, k, Icon::Language, "Sprache", "Wörterbuch für die Rechtschreibprüfung wählen", false, true);
            popup(&b).show(|ui| language_menu(app, ui));
            if small(ui, k, Icon::WordCount, "Wörter zählen", "Punkte, Wörter und Zeichen der Map oder der Auswahl zählen", false, true).clicked() {
                app.run("words.count");
            }
        });
    });
    group(ui, k, "Kommentare", |ui| {
        let any = !app.s.map.all_comments().is_empty();
        let here = !app.s.map.nodes[app.s.sel].comments().is_empty();
        if big(ui, k, Icon::Comment, "Neuer\nKommentar", "Kommentar mit Name und Datum an den ausgewählten Punkt hängen", false, true).clicked() {
            app.run("node.commentEdit");
        }
        column(ui, |ui| {
            let b = small_menu(ui, k, Icon::CommentDelete, "Löschen", "Kommentar löschen, alle des Punkts oder alle der Map", false, any);
            popup(&b).show(|ui| {
                for (label, id, ok) in [("Kommentar löschen", "comment.delete", here), ("Alle Kommentare des Punkts löschen", "comment.deleteTopic", here), ("Alle Kommentare der Map löschen", "comment.deleteAll", any)] {
                    if icon_item(ui, Icon::CommentDelete, label, ok).clicked() {
                        app.run(id);
                        ui.close();
                    }
                }
            });
            if small(ui, k, Icon::CommentPrev, "Vorheriger", "Zum vorigen Kommentar", false, any).clicked() {
                app.run("comment.prev");
            }
            if small(ui, k, Icon::CommentNext, "Nächster", "Zum nächsten Kommentar", false, any).clicked() {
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
        if big(ui, k, Icon::Compare, "Versionen", "Frühere Stände der Datei ansehen und wiederherstellen", false, true).clicked() {
            app.run("file.versions");
        }
        if big(ui, k, Icon::Save, "Version\nsichern", "Jetzigen Stand der Datei als Version behalten", false, true).clicked() {
            app.run("file.backup");
        }
    });
    group(ui, k, "Schützen", |ui| {
        let locked = app.s.map.nodes[app.s.sel].locked();
        let b = big_menu(ui, k, Icon::Protect, "Schützen", "Punkte sperren oder die Datei mit einem Kennwort verschlüsseln", false, true);
        popup(&b).show(|ui| {
            for (icon, label, id) in [
                (Icon::Lock, if locked { "Punkt entsperren" } else { "Punkt sperren" }, "node.lock"),
                (Icon::Selection, "Alle gesperrten Themen", "select.with.locked"),
                (Icon::Protect, "Mit Kennwort schützen …", "file.protect"),
            ] {
                if icon_item(ui, icon, label, true).clicked() {
                    app.run(id);
                    ui.close();
                }
            }
        });
    });
}

/// Wörterbücher dieses Rechners, wie unter Einstellungen › Rechtschreibung.
fn language_menu(app: &mut Mindfrei, ui: &mut Ui) {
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
