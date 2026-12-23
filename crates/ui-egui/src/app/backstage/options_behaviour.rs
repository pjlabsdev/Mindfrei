//! Optionen für einstellbares Verhalten: Start, Doppelklick ins Leere, Einfügen von Text, Links,
//! Bilder, zuletzt verwendete Dateien und Rückgängig.

use crate::app::behaviour::{CopyWhat, EmptyDoubleClick, PasteImage, PasteOwn, PasteText, RootDrag, StartWith};
use crate::app::syslook::SysUi as _;
use super::*;

/// Auswahl aus wenigen Möglichkeiten nebeneinander.
fn choice<T: PartialEq + Copy>(ui: &mut Ui, cur: &mut T, options: &[(T, &'static str)]) {
    ui.horizontal_wrapped(|ui| {
        for &(v, l) in options {
            if ui.sys_radio(*cur == v, crate::i18n::tr(l)).clicked() {
                *cur = v;
            }
        }
    });
}

/// Datei › Optionen › Allgemein: was beim Start erscheint.
pub(super) fn opt_start(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    section(ui, k, "Beim Start");
    for (v, l) in [
        (StartWith::LastFile, "Zuletzt geöffnete Datei wieder öffnen"),
        (StartWith::StartPage, "Startseite mit den zuletzt verwendeten Dateien zeigen"),
        (StartWith::Blank, "Neue, leere Mindmap anlegen"),
    ] {
        if ui.sys_radio(app.beh.start == v, crate::i18n::tr(l)).clicked() {
            app.beh.start = v;
        }
    }
    hint(ui, k, "Eine Datei, die beim Start übergeben wird (z. B. per Doppelklick im Dateimanager), öffnet sich immer.");
}

/// Datei › Optionen › Allgemein: zuletzt geöffnete Mindmaps ein- und ausschalten.
pub(super) fn opt_recent(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    section(ui, k, "Zuletzt geöffnete Mindmaps");
    ui.sys_checkbox(&mut app.beh.recent_on, crate::i18n::tr("Zuletzt geöffnete Mindmaps merken und anzeigen"));
    crate::app::syslook::field_row(ui, |ui| {
        ui.add_enabled_ui(app.beh.recent_on, |ui| {
            ui.label(crate::i18n::tr("Anzahl zuletzt verwendeter Dateien:"));
            crate::app::syslook::spin(ui, &mut app.beh.recent_max, 1..=50, 1.0, 64.0, |d| d);
        });
        ui.add_space(12.0);
        if ui.add_enabled(!app.recent.is_empty(), egui::Button::new(crate::i18n::tr("Liste leeren"))).clicked() {
            app.clear_recent();
        }
    });
    hint(ui, k, "Ausgeschaltet verschwindet die Liste überall und neue Dateien kommen nicht dazu. „Liste leeren“ löscht auch die bisherigen Einträge, die Dateien selbst bleiben. Favoriten bleiben erhalten.");
}

/// Datei › Optionen › Allgemein: Infotexte unter der Maus, für Schaltflächen und Symbole getrennt.
pub(super) fn opt_tips(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    section(ui, k, "Infotexte");
    ui.sys_checkbox(&mut app.beh.tip_buttons, crate::i18n::tr("Infotext über Schaltflächen mit Beschriftung zeigen"));
    ui.sys_checkbox(&mut app.beh.tip_icons, crate::i18n::tr("Infotext über Symbolen ohne Beschriftung zeigen"));
    ui.add_enabled_ui(app.beh.tip_buttons || app.beh.tip_icons, |ui| {
        crate::app::syslook::field_row(ui, |ui| {
            ui.label(crate::i18n::tr("Erscheint nach"));
            crate::app::syslook::spin(ui, &mut app.beh.tip_delay, 0.0..=3.0, 0.1, 64.0, |d| d.max_decimals(1));
            ui.label(crate::i18n::tr("Sekunden"));
        });
    });
    hint(ui, k, "Der Infotext erklärt, was eine Schaltfläche oder ein Symbol tut, sobald die Maus darüber ruht.");
}

/// Datei › Optionen › Bearbeiten und Auswahl: Doppelklick, Einfügen, Links, Bilder.
pub(super) fn opt_editing_behaviour(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    section(ui, k, "Doppelklick auf eine leere Stelle");
    ui.horizontal_wrapped(|ui| {
        for (v, l) in [(EmptyDoubleClick::Topic, "Freies Thema anlegen"), (EmptyDoubleClick::Fit, "Map einpassen"), (EmptyDoubleClick::Nothing, "Nichts tun")] {
            if ui.sys_radio(app.beh.empty_dblclick == v, crate::i18n::tr(l)).clicked() {
                app.beh.empty_dblclick = v;
            }
        }
    });
    ui.add_space(10.0);
    section(ui, k, "Ziehen am zentralen Thema");
    choice(ui, &mut app.beh.root_drag, &[(RootDrag::Topic, "Nur das Thema verschieben"), (RootDrag::Map, "Ganze Map verschieben"), (RootDrag::Canvas, "Arbeitsfläche verschieben")]);
    hint(ui, k, "Mit Umschalt gilt das jeweils andere: Thema oder ganze Map. Blatt und Raster bleiben dabei liegen. Bei Zeitachse, Fischgräte, Tabelle und Ringen bewegt sich immer die ganze Map. Ist „Freie Lage“ aus, bleibt das Thema fest und nur Umschalt + Ziehen verschiebt.");
    ui.add_space(10.0);
    section(ui, k, "Kopieren umfasst");
    choice(ui, &mut app.beh.copy_what, &[(CopyWhat::Branch, "Thema mit Unterpunkten"), (CopyWhat::Topic, "Nur das Thema"), (CopyWhat::Text, "Nur Text")]);
    ui.add_space(10.0);
    section(ui, k, "Kopierte Themen einfügen");
    choice(ui, &mut app.beh.paste_own, &[(PasteOwn::All, "Alles beibehalten"), (PasteOwn::Target, "Format des Ziels"), (PasteOwn::Text, "Nur Text")]);
    hint_keys(ui, k, "Gilt für ⌘C und ⌘V. Für einen einzelnen Vorgang: „Kopieren als“ und „Einfügen als“ im Kontextmenü oder unter Start › Zwischenablage.");
    ui.add_space(10.0);
    section(ui, k, "Bild aus der Zwischenablage einfügen");
    choice(ui, &mut app.beh.paste_image, &[(PasteImage::Topic, "In das gewählte Thema"), (PasteImage::Child, "Als neuer Unterpunkt")]);
    ui.add_space(10.0);
    section(ui, k, "Text aus anderen Programmen einfügen");
    choice(ui, &mut app.beh.paste_text, &[(PasteText::Outline, "Als Gliederung"), (PasteText::One, "Als ein Punkt"), (PasteText::Ask, "Jedes Mal fragen")]);
    hint(ui, k, "Als Gliederung wird jede Zeile ein Punkt, eingerückte Zeilen werden Unterpunkte. Text aus Mindfrei selbst behält immer seine Punkte.");
    ui.add_space(10.0);
    section(ui, k, "Links öffnen");
    ui.sys_checkbox(&mut app.beh.link_mark_opens, crate::i18n::tr("Klick auf das Link-Zeichen öffnet den Link"));
    hint(ui, k, "Alt-Klick auf den Punkt öffnet den Link immer.");
    ui.add_space(10.0);
    section(ui, k, "Bilder");
    let mut shrink = app.beh.image_edge > 0;
    if ui.sys_checkbox(&mut shrink, crate::i18n::tr("Große Bilder beim Einfügen verkleinern")).changed() {
        app.beh.image_edge = if shrink { crate::media::MAX_EMBED_EDGE } else { 0 };
    }
    if shrink {
        crate::app::syslook::field_row(ui, |ui| {
            ui.label(crate::i18n::tr("Längste Seite höchstens"));
            crate::app::syslook::spin(ui, &mut app.beh.image_edge, 200..=8000, 100.0, 78.0, |d| d);
            ui.label(crate::i18n::tr("Pixel"));
        });
    }
    hint(ui, k, "Bilder werden in der Map-Datei gespeichert. Verkleinern hält die Datei klein; ohne bleibt die volle Auflösung erhalten.");
}

/// Datei › Optionen › Erweitert: Rückgängig.
pub(super) fn opt_advanced_behaviour(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    section(ui, k, "Anzeige und Verlauf");
    egui::Grid::new("opt_history").num_columns(2).spacing(vec2(18.0, 10.0)).show(ui, |ui| {
        ui.label(crate::i18n::tr("Schritte für Rückgängig:"));
        crate::app::syslook::spin(ui, &mut app.beh.undo_max, 10..=1000, 10.0, 70.0, |d| d);
        ui.end_row();
    });
    hint(ui, k, "Mehr Schritte für Rückgängig brauchen bei großen Maps mehr Arbeitsspeicher.");
    ui.add_space(18.0);
}

/// Akzentfarbe: wie das System, Türkis von Mindfrei oder eigene Farbe (Auswahl wie in den
/// Systemeinstellungen plus Farbwähler).
pub(super) fn accent_choice(app: &mut Mindfrei, ui: &mut Ui) {
    use crate::app::accent;
    ui.vertical(|ui| {
        ui.horizontal_wrapped(|ui| {
            if ui.sys_radio(app.ui_accent.is_none(), crate::i18n::tr("Wie das System")).clicked() {
                app.ui_accent = None;
            }
            if ui.sys_radio(app.ui_accent.as_deref() == Some(accent::MINDFREI), crate::i18n::tr("Türkis (Mindfrei)")).clicked() {
                app.ui_accent = Some(accent::MINDFREI.into());
            }
        });
        ui.horizontal_wrapped(|ui| {
            let cur = app.ui_accent.as_deref().and_then(accent::parse_hex);
            for (name, v) in accent::SWATCHES {
                let c = egui::Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8);
                let (rect, resp) = ui.allocate_exact_size(vec2(20.0, 20.0), egui::Sense::click());
                let p = ui.painter();
                p.circle_filled(rect.center(), 8.0, c);
                if cur == Some(c) {
                    p.circle_stroke(rect.center(), 9.5, egui::Stroke::new(1.5, ui.visuals().text_color()));
                    p.circle_filled(rect.center(), 2.5, egui::Color32::WHITE);
                }
                if resp.tip_icon(crate::i18n::tr(name)).clicked() {
                    app.ui_accent = Some(accent::hex(c));
                }
            }
            ui.add_space(6.0);
            let c = cur.unwrap_or_else(accent::system);
            let own = cur.is_some_and(|c| !accent::SWATCHES.iter().any(|(_, v)| accent::hex(c) == format!("#{v:06X}")));
            if ui.sys_radio(own, crate::i18n::tr("Eigene:")).clicked() && !own {
                app.ui_accent = Some(accent::hex(c));
            }
            let hex = accent::hex(c);
            let w = crate::app::colors_ui::wheel(ui, own.then_some(c));
            crate::app::syslook::popup(&w).show(|ui| app.color_menu(ui, crate::app::colors_ui::ColorTarget::Accent, Some(&hex), Default::default()));
        });
    });
}
