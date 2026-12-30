//! Seiten „Allgemein“ und „Anzeige“.

use super::rows::{check, FIELD_W};
use super::*;
use crate::app::accent;
use crate::app::behaviour::StartWith;
use crate::app::syslook::{self, Tips as _};

pub(super) fn general(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    band(ui, k, "Mindfrei personalisieren");
    Row::new("Name für Kommentare:").show(ui, k, |ui| ui.add(egui::TextEdit::singleline(&mut app.author).desired_width(FIELD_W)));
    Row::new("Darstellung:").select(ui, k, &mut app.ui_mode, &[(UiMode::System, "Wie das System"), (UiMode::Light, "Hell"), (UiMode::Dark, "Dunkel")]);
    Row::new("Arbeitsfläche:")
        .info("Gilt für Mindmaps ohne Designvorlage. Eine Vorlage sieht immer so aus wie gedruckt.")
        .select(ui, k, &mut app.canvas_mode, &[(CanvasMode::Light, "Hell"), (CanvasMode::Dark, "Dunkel"), (CanvasMode::FollowUi, "Wie die Oberfläche")]);
    accent_rows(app, ui, k);

    band(ui, k, "Beim Start");
    Row::new("Mindfrei öffnet:")
        .info("Eine Datei, die beim Start übergeben wird (z. B. per Doppelklick im Dateimanager), öffnet sich immer.")
        .select(ui, k, &mut app.beh.start, &[(StartWith::LastFile, "Zuletzt geöffnete Datei"), (StartWith::StartPage, "Startseite"), (StartWith::Blank, "Neue, leere Mindmap")]);

    #[cfg(not(target_arch = "wasm32"))]
    check(
        ui,
        k,
        &mut app.beh.own_window,
        "Neue und geöffnete Mindmaps in einem eigenen Fenster zeigen",
        Some("So bleiben mehrere Mindmaps nebeneinander offen. Ausgeschaltet ersetzt eine neue oder geöffnete Mindmap die bisherige im selben Fenster."),
    );

    band(ui, k, "Bedienung");
    check(ui, k, &mut app.mini_toolbar, "Kleine Formatleiste über dem ausgewählten Punkt zeigen", None);
    Row::new("Formatleiste erscheint als:")
        .info("Der Kreis verdeckt weniger, ein Klick darauf klappt die Leiste auf. Verschieben lässt sich beides mit der Maus: die Leiste an den Punkten links, der Kreis überall.")
        .under(app.mini_toolbar)
        .select(ui, k, &mut app.beh.mini.folded, &[(false, "Leiste"), (true, "Kreis")]);
    Row::new("Platz der Formatleiste:").under(app.mini_toolbar).show(ui, k, |ui| {
        if ui.button_if(gate(app.beh.mini.place.is_some(), crate::app::gates::MINI_HOME), "Zurück an den Punkt").clicked() {
            app.beh.mini.place = None;
        }
    });
    check(ui, k, &mut app.beh.live_preview, "Livevorschau an der Map zeigen", Some("Schwebt der Zeiger in einem Menü über einer Schrift, einer Farbe oder einem Design, sieht die Map schon so aus. Erst der Klick ändert sie."));
    check(ui, k, &mut app.animations, "Animationen beim Klicken zeigen", Some("Reduziert das System Bewegungen (Bedienungshilfen), bleiben sie auch hier aus. Dann blinkt auch die Schreibmarke nicht."));
    check(ui, k, &mut app.beh.tip_buttons, "Infotext über Schaltflächen mit Beschriftung zeigen", Some("Der Infotext erklärt, was eine Schaltfläche oder ein Symbol tut, sobald die Maus darüber ruht."));
    check(ui, k, &mut app.beh.tip_icons, "Infotext über Symbolen ohne Beschriftung zeigen", None);
    Row::new("Infotext erscheint nach:").under(app.beh.tip_buttons || app.beh.tip_icons).show(ui, k, |ui| {
        syslook::spin(ui, &mut app.beh.tip_delay, 0.0..=3.0, 0.1, 78.0, |d| d.max_decimals(1));
        ui.label(crate::i18n::tr("Sekunden"));
    });

    band(ui, k, "Hinweise");
    check(
        ui,
        k,
        &mut app.beh.hints,
        "Hinweis einblenden, wenn eine Funktion gerade nicht geht",
        Some("Der Hinweis erscheint oben über der Arbeitsfläche und nennt den Grund, etwa einen gesperrten Punkt oder eine fehlende Auswahl. Ausgeschaltet steht der Grund nur in der Statusleiste und im Infotext der Schaltfläche. Fehler erscheinen auch dann, wo keine Statusleiste zu sehen ist."),
    );
    Row::new("Hinweis bleibt stehen:").under(app.beh.hints).select(ui, k, &mut app.beh.hint_secs, &crate::app::notice::TIMES);
}

pub(super) fn display(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    band(ui, k, "Fenster");
    Row::new("Zoom beim Öffnen:").select(ui, k, &mut app.fit_on_open, &[(true, "An Fenster anpassen"), (false, "100 %")]);
    check(
        ui,
        k,
        &mut app.beh.keep_view,
        "Dateien an der zuletzt gezeigten Stelle öffnen",
        Some("Mindfrei merkt sich je Datei Zoom, Ausschnitt und ausgewählten Punkt. Der Zoom beim Öffnen gilt dann nur für Dateien, die Sie zum ersten Mal öffnen. Ohne die Liste der zuletzt geöffneten Mindmaps merkt sich Mindfrei nichts."),
    );
    check(ui, k, &mut app.show_panel, "Seitenleiste mit Text, Notiz und Aufgabe zeigen", None);
    check(
        ui,
        k,
        &mut app.beh.pane_on_click,
        "Seitenleiste beim Anklicken automatisch einblenden",
        Some("Ein Klick auf einen Punkt, eine Beziehung oder den Schriftkopf zeigt dessen Eigenschaften, auch wenn die Seitenleiste geschlossen ist."),
    );
    check(
        ui,
        k,
        &mut app.beh.pane_auto_hide,
        "Seitenleiste automatisch ausblenden, wenn nichts ausgewählt ist",
        Some("Ein Klick auf eine leere Stelle der Map hebt die Auswahl auf und schließt die Seitenleiste. Ausgeschaltet bleibt sie offen, bis Sie sie selbst schließen."),
    );
    check(ui, k, &mut app.minimap, "Übersichtskarte unten rechts zeigen", None);

    band(ui, k, "Designgruppen");
    hint(ui, k, "Diese Gruppen von Designvorlagen zeigt Layout › Alle Designs. Ausgeblendete Designs bleiben an Ihren Mindmaps erhalten.");
    ui.add_space(4.0);
    crate::app::ribbon::design_groups::settings(app, ui);

    band(ui, k, "Zuletzt geöffnete Mindmaps");
    check(
        ui,
        k,
        &mut app.beh.recent_on,
        "Zuletzt geöffnete Mindmaps merken und anzeigen",
        Some("Ausgeschaltet verschwindet die Liste überall und neue Dateien kommen nicht dazu. „Liste leeren“ löscht auch die bisherigen Einträge, die Dateien selbst bleiben. Favoriten bleiben erhalten."),
    );
    Row::new("Anzahl der Einträge:").under(app.beh.recent_on).show(ui, k, |ui| syslook::spin(ui, &mut app.beh.recent_max, 1..=50, 1.0, 78.0, |d| d));
    check(
        ui,
        k,
        &mut app.beh.recent_previews,
        "Vorschaubilder zeigen",
        Some("Neben jeder Datei steht ein kleines Bild der Mindmap, groß beim Darüberfahren. Dateien mit Kennwort, sehr große Dateien und solche, die nur in der Cloud liegen, bekommen keines."),
    );
    Row::new("Bisherige Einträge:").show(ui, k, |ui| {
        if ui.button_if(gate(!app.recent.is_empty(), "Die Liste ist schon leer"), "Liste leeren").clicked() {
            app.ask_clear_recent();
        }
    });
}

/// Akzentfarbe: wie das System, Türkis von Mindfrei oder eigene Farbe. Die Farbfelder darunter
/// stellen gleich auf „Eigene Farbe“ um.
fn accent_rows(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    #[derive(Clone, Copy, PartialEq)]
    enum Kind {
        System,
        Mindfrei,
        Own,
    }
    let kind = |a: &Option<String>| match a.as_deref() {
        None => Kind::System,
        Some(accent::MINDFREI) => Kind::Mindfrei,
        Some(_) => Kind::Own,
    };
    let before = kind(&app.ui_accent);
    let mut now = before;
    Row::new("Akzentfarbe:")
        .info("Schaltflächen, Auswahl, Register und Fortschrittsbalken. „Wie das System“ übernimmt die Farbe aus den Einstellungen des Betriebssystems.")
        .select(ui, k, &mut now, &[(Kind::System, "Wie das System"), (Kind::Mindfrei, "Türkis (Mindfrei)"), (Kind::Own, "Eigene Farbe")]);
    let cur = app.ui_accent.as_deref().and_then(accent::parse_hex);
    if now != before {
        app.ui_accent = match now {
            Kind::System => None,
            Kind::Mindfrei => Some(accent::MINDFREI.into()),
            Kind::Own => Some(accent::hex(cur.unwrap_or_else(accent::system))),
        };
    }
    Row::new("").show(ui, k, |ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for (name, v) in accent::SWATCHES {
            let c = egui::Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8);
            let (rect, resp) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::click());
            let p = ui.painter();
            p.circle_filled(rect.center(), 8.0, c);
            if cur == Some(c) {
                p.circle_stroke(rect.center(), 9.5, Stroke::new(1.5, ui.visuals().text_color()));
                p.circle_filled(rect.center(), 2.5, egui::Color32::WHITE);
            }
            if resp.tip_icon(crate::i18n::tr(name)).clicked() {
                app.ui_accent = Some(accent::hex(c));
            }
        }
        // Farbkreis: jede andere Farbe
        let other = cur.filter(|c| !accent::SWATCHES.iter().any(|(_, v)| accent::hex(*c) == format!("#{v:06X}")));
        let hex = accent::hex(cur.unwrap_or_else(accent::system));
        let w = crate::app::colors_ui::wheel(ui, other).tip_icon(crate::i18n::tr("Weitere Farben"));
        syslook::popup(&w).show(|ui| app.color_menu(ui, crate::app::colors_ui::ColorTarget::Accent, Some(&hex), Default::default()));
    });
}
