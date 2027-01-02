//! Register Überprüfen, aufgebaut wie in Word: Rechtschreibung, Kommentare, Nachverfolgung, Versionen, Schützen.

use super::*;
use crate::app::sheet_ui::office::{self, Lead};
use mindfrei_core::spell::lang_name;

pub(super) fn tab_review(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let open = group_launch(ui, k, "Rechtschreibung", ("spell.options", "Einstellungen der Rechtschreibung: Wörterbuch und AutoKorrektur", app.gate("spell.options")), |ui| {
        if big(ui, k, Icon::Spelling, "Recht-\nschreibung", "Rechtschreibung der ganzen Map prüfen (F7)", false, true).clicked() {
            app.run("spell.dialog");
        }
        column(ui, |ui| {
            if small(ui, k, Icon::Synonyms, "Synonyme", "Andere Wörter mit derselben Bedeutung suchen (⇧F7)", false, true).clicked() {
                app.run("review.synonyms");
            }
            spell_language_button(app, ui, k);
            if small(ui, k, Icon::WordCount, "Wörter zählen", "Punkte, Wörter und Zeichen der Map oder der Auswahl zählen (⇧⌘G)", false, true).clicked() {
                app.run("words.count");
            }
        });
    });
    if open {
        app.run("spell.options");
    }
    group(ui, k, "Lesen", |ui| {
        column(ui, |ui| {
            let tip = if app.reading.is_some() { "Vorlesen beenden (Esc)" } else { "Die ausgewählten Punkte mit ihren Unterpunkten vorlesen, beim zentralen Thema die ganze Map" };
            if small(ui, k, Icon::ReadAloud, "Laut vorlesen", tip, app.reading.is_some(), true).clicked() {
                app.run("speech.toggle");
            }
            speech_rate_button(app, ui, k);
            let tip = "Prüfen, ob alle die Mindmap gut lesen können, auch mit einem Vorleseprogramm: Bilder ohne Alternativtext, schwer lesbare Farben, kleine Schrift";
            if small(ui, k, Icon::Accessibility, "Barrierefreiheit", tip, app.access_open(), true).clicked() {
                app.run("review.access");
            }
        });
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
            if small(ui, k, Icon::CommentsShow, "Alle anzeigen", "Alle Kommentare der Map rechts als Liste zeigen", app.review.comments, true).clicked() {
                app.run("view.comments");
            }
        });
    });
    group(ui, k, "Nachverfolgung", |ui| {
        if big(ui, k, Icon::TrackChanges, "Änderungen\nnachverfolgen", "Jede Änderung an Punkten mit Name und Datum festhalten, bis sie angenommen oder abgelehnt ist (⇧⌘E)", app.is_on("track.set"), true).clicked() {
            app.run("track.set");
        }
        column(ui, |ui| {
            markup_button(app, ui, k);
            if small(ui, k, Icon::ReviewPane, "Überarbeitungen", "Alle Änderungen links als Liste zeigen", app.review.changes, true).clicked() {
                app.run("view.changes");
            }
            all_changes_button(app, ui, k);
        });
    });
    group(ui, k, "Änderungen", |ui| {
        if big(ui, k, Icon::ChangeAccept, "Annehmen", "Änderung am ausgewählten Punkt annehmen und zur nächsten gehen", false, app.gate("track.accept")).clicked() {
            app.run("track.accept");
        }
        column(ui, |ui| {
            if small(ui, k, Icon::ChangeReject, "Ablehnen", "Änderung am ausgewählten Punkt zurücknehmen und zur nächsten gehen", false, app.gate("track.reject")).clicked() {
                app.run("track.reject");
            }
            if small(ui, k, Icon::ChangePrev, "Vorherige", "Zur vorigen Änderung", false, app.gate("track.prev")).clicked() {
                app.run("track.prev");
            }
            if small(ui, k, Icon::ChangeNext, "Nächste", "Zur nächsten Änderung", false, app.gate("track.next")).clicked() {
                app.run("track.next");
            }
        });
    });
    group(ui, k, "Versionen und Schutz", |ui| {
        column(ui, |ui| {
            #[cfg(not(target_arch = "wasm32"))]
            {
                versions_button(app, ui, k);
                if small(ui, k, Icon::CompareMaps, "Vergleichen", "Zeigen, was gegenüber einer anderen Datei neu, geändert, verschoben oder gelöscht ist", false, true).clicked() {
                    app.run("review.compare");
                }
            }
            protect_button(app, ui, k);
        });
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
    egui::ScrollArea::vertical().max_height(420.0).follow(ui, |ui| {
        for (name, lang) in dicts {
            if office::menu_row(ui, &k, Lead::None, &name, "", app.spell_lang.as_deref() == Some(lang.as_str()), true).clicked() {
                app.spell_lang = Some(lang);
            }
        }
    });
}
