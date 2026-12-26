//! Wie Angeklicktes im Protokoll heißt: Felder nach ihrer Beschriftung, Schalter mit ihrem Zustand,
//! Balken und Treffer nach ihrem Punkt.

use super::super::super::buttons::Probe;
use super::super::*;
use super::{actions, has, first, since, Bench};

type Lines = Vec<(Kind, String)>;

fn text(p: &mut Probe, text: &str) -> Rect {
    let (_, texts) = p.frames(vec![], 1);
    texts.iter().rev().find(|t| t.1 == text).unwrap_or_else(|| panic!("„{text}“ fehlt: {:?}", texts.iter().map(|t| &t.1).collect::<Vec<_>>())).0
}

/// Das Bedienelement Nummer `n` rechts neben einer Beschriftung, von links nach rechts und von oben
/// nach unten gezählt.
fn right_of(p: &mut Probe, label: &str, n: usize) -> Pos2 {
    let l = text(p, label);
    let mut all: Vec<Rect> = p.all_targets().iter().map(|t| t.rect).filter(|r| r.left() >= l.right() && (r.center().y - l.center().y).abs() < 10.0).collect();
    all.sort_by(|a, b| a.left().total_cmp(&b.left()).then(a.top().total_cmp(&b.top())));
    all[n].center()
}

/// Öffnet eine Fläche, klickt darin auf `find` und gibt zurück, was dann im Protokoll steht.
fn click(surface: &str, find: impl Fn(&mut Probe) -> Pos2) -> Lines {
    let setup = surfaces::SURFACES.iter().find(|s| s.0 == surface).expect("Fläche fehlt").1;
    let mut p = surfaces::start(setup);
    p.app.beh.dev = DevOptions { on: true, ..Default::default() };
    p.still();
    let at = find(&mut p);
    let from = devlog::last_seq();
    p.click(at);
    p.frames(vec![], 6);
    let l = since(from);
    devlog::stop();
    l
}

#[track_caller]
fn called(l: &Lines, name: &str) {
    assert!(first(l).0 == Kind::Click && first(l).1.starts_with(name), "erwartet: {name}\n{l:?}");
}

/// In einer Tabelle steht die Beschriftung nur über der ersten Zeile.
#[test]
fn fields_in_a_table_are_called_by_their_column() {
    for (head, name) in [("Bezeichnung", "Eingabefeld „Bezeichnung“ ·"), ("Inhalt", "Eingabefeld „Inhalt“ ·"), ("Breite", "Auswahlliste „Breite“ (Ein Viertel) ·")] {
        // die dritte Zeile
        let l = click("Felder des Schriftkopfs", |p| text(p, head).left_center() + vec2(12.0, 88.0));
        called(&l, name);
    }
    // der Text im Feld darüber beschriftet es nicht, auch wenn er zu lang für sein Feld ist
    let l = click("Felder des Schriftkopfs", |p| {
        let Some(sheet_ui::SheetDlg::Fields(f)) = &mut p.app.sheet_dlg else { panic!("Fenster fehlt") };
        f.set_value(1, "Abmessungen für neue Tabellen speichern");
        text(p, "Inhalt").left_center() + vec2(12.0, 88.0)
    });
    called(&l, "Eingabefeld „Inhalt“ ·");
}

#[test]
fn number_fields_have_a_name_a_value_and_two_arrows() {
    // die Spaltenanzahl ist beim Öffnen schon aktiv
    let l = click("Tabelle einfügen", |p| right_of(p, "Zeilenanzahl:", 0));
    called(&l, "Zahlenfeld „Zeilenanzahl“ (2) · Fenster „Tabelle einfügen“");
    assert!(l.iter().any(|e| e.0 == Kind::Effect && e.1 == "Eingabefeld aktiv: „Spaltenanzahl“ → „Zeilenanzahl“"), "{l:?}");
    for (n, what, effect) in [
        (1, "Pfeil nach oben", "Die Anzeige hat sich geändert: „5“ → „6“"),
        (2, "Pfeil nach unten", "Die Anzeige hat sich geändert: „5“ → „4“"),
    ] {
        let l = click("Tabelle einfügen", |p| right_of(p, "Spaltenanzahl:", n));
        called(&l, &format!("Zahlenfeld „Spaltenanzahl“ ({what}) · Fenster „Tabelle einfügen“"));
        assert!(l.iter().any(|e| e.0 == Kind::Effect && e.1 == effect), "{l:?}");
    }
}

/// Kästchen und Abschnitte nennen ihren neuen Zustand, Schalter den bisherigen, Auswahl die Wahl.
#[test]
fn switches_say_their_state() {
    for (surface, on, name) in [
        ("Tabelle einfügen", "Abmessungen für neue Tabellen speichern", "„Abmessungen für neue Tabellen speichern“ → an ·"),
        ("Tabelle einfügen", "Optimale Breite: Inhalt", "„Optimale Breite: Inhalt“ (gewählt) ·"),
        ("Tabelle einfügen", "Optimale Breite: Fenster", "„Optimale Breite: Fenster“ · Fenster"),
        ("Bild zuschneiden", "Original", "„Original“ (gewählt) ·"),
        ("Seitenleiste Schriftkopf", "Felder", "„Felder“ → geschlossen · Seitenleiste"),
    ] {
        called(&click(surface, |p| text(p, on).center()), name);
    }
    // ohne Text daneben nach dem Infotext
    let l = click("Felder des Schriftkopfs", |p| text(p, "Groß").left_center() + vec2(8.0, 88.0));
    called(&l, "„Groß setzen“ → an · Fenster „Felder des Schriftkopfs“");
}

/// Ein Text, der über seine Schaltfläche hinausragt, gehört trotzdem zu ihr, der daneben nicht.
#[test]
fn a_text_that_sticks_out_belongs_to_its_button() {
    let ctx = egui::Context::default();
    let mut read = painted::Painted::default();
    let mut out = ctx.run_ui(Default::default(), |ui| {
        for (i, texts) in [&[(46.0, "Ein ziemlich langer Name")][..], &[(46.0, "Kurz"), (138.0, "Daneben")]].iter().enumerate() {
            let r = Rect::from_min_size(pos2(40.0, 40.0 + 40.0 * i as f32), vec2(100.0, 28.0));
            ui.interact(r, egui::Id::unique(i), Sense::click());
            for (x, t) in *texts {
                ui.painter().text(pos2(*x, r.center().y), egui::Align2::LEFT_CENTER, *t, egui::FontId::proportional(13.0), Color32::BLACK);
            }
        }
        read = painted::Painted::now(ui.ctx(), None);
    });
    out.textures_delta.clear();
    let on = |i: usize| read.on(&ctx.viewport(|v| v.prev_pass.widgets.get(egui::Id::unique(i)).copied()).expect("Schaltfläche"));
    assert_eq!((on(0), on(1)), (vec!["Ein ziemlich langer Name".to_string()], vec!["Kurz".to_string()]));
}

/// Ändert sich sonst nichts, sagt das Protokoll, was jetzt anders zu lesen ist.
#[test]
fn what_changed_on_screen_is_quoted() {
    let ctx = egui::Context::default();
    let draw = |texts: &[(f32, &str)]| {
        let mut read = painted::Painted::default();
        let mut out = ctx.run_ui(Default::default(), |ui| {
            for (y, t) in texts {
                ui.painter().text(pos2(40.0, *y), egui::Align2::LEFT_CENTER, *t, egui::FontId::proportional(14.0), Color32::BLACK);
            }
            read = painted::Painted::now(ui.ctx(), None);
        });
        out.textures_delta.clear();
        read
    };
    let show = |t: &painted::Text| if t.2.text().starts_with("Mein") { Err("‹4 Zeichen›".to_string()) } else { Ok(t.2.text().to_string()) };
    let changes = |a: &[(f32, &str)], b: &[(f32, &str)]| draw(a).changes(&draw(b), show).join(", ");
    let list = [(20.0, "5"), (50.0, "6"), (80.0, "Rand")];
    assert_eq!(changes(&list, &list), "");
    assert_eq!(changes(&list, &[(20.0, "6"), (50.0, "6"), (80.0, "Rand")]), "„5“ → „6“");
    // gerollt: dieselben Texte an anderer Stelle
    assert_eq!(changes(&list, &[(31.0, "5"), (61.0, "6"), (91.0, "Rand")]), "");
    assert_eq!(changes(&list, &[(20.0, "5"), (80.0, "Rand"), (110.0, "Kopf")]), "+ „Kopf“, − „6“");
    assert_eq!(changes(&[], &[(20.0, "a"), (50.0, "b"), (80.0, "c"), (110.0, "d")]), "+ „a“, + „b“, + „c“, …");
    // von eigenen Texten bleibt nur die Länge; zwei davon sagen nichts mehr
    assert_eq!(changes(&[(20.0, "Mein")], &[(20.0, "Leer")]), "„‹4 Zeichen›“ → „Leer“");
    assert_eq!(changes(&[(20.0, "Mein")], &[(20.0, "Meins")]), "");
    assert_eq!(changes(&[], &[(20.0, "Mein")]), "");
}

/// Texte aus der Mindmap stehen nicht da, der Punkt schon.
#[test]
fn what_belongs_to_a_topic_is_called_by_it() {
    for (surface, on, below, name) in [("Trefferleiste", "Ergebnisse", 30.0, "Treffer an Punkt 1 · Seitenleiste"), ("Kommentarleiste", "Kommentare", 50.0, "Kommentar an Punkt 3 · Seitenleiste")] {
        called(&click(surface, |p| text(p, on).left_bottom() + vec2(20.0, below)), name);
    }
}

/// Ein Fenster sperrt alles dahinter: Der Klick löst nichts aus, und das Protokoll sagt, warum.
#[test]
fn a_click_behind_a_window_names_the_window() {
    let l = click("Zoom", |p| text(p, "Gestalten").center());
    called(&l, "„Gestalten“ · Register Start");
    assert!(has(&l, Kind::Blocked, "Gesperrt, solange das Fenster „Zoom“ offen ist") && !l.iter().any(|e| e.0 == Kind::Effect), "{l:?}");
    // ein Symbol ohne Text heißt auch dann nach seinem Infotext
    let l = click("Zoom", |p| pos2(text(p, "Fokus").left() - 14.0, text(p, "Fokus").center().y));
    called(&l, "„Fokus“ · Statusleiste");
    let l = click("Zoom", |p| pos2(text(p, "Fokus").right() + 28.0, text(p, "Fokus").center().y));
    called(&l, "„Mindmap“ · Statusleiste");
    assert!(has(&l, Kind::Blocked, "Gesperrt, solange das Fenster „Zoom“ offen ist"), "{l:?}");
}

/// Wer nur noch Probleme mitschreibt, sieht im Protokoll, ab wann.
#[test]
fn switching_to_problems_only_is_the_last_thing_said() {
    // auf einem ausgelasteten Rechner ist ein langsames Bild selbst ein Problem und steht mit seinem
    // Klick im Protokoll: dann noch einmal
    let run = || {
        let mut b = Bench::on();
        let from = devlog::last_seq();
        b.app.beh.dev.detail = Detail::Problems;
        b.click_on("Einfügen");
        b.click_on("Start");
        since(from)
    };
    let mut l = run();
    for _ in 0..5 {
        if has(&l, Kind::System, "Langsam: ") {
            l = run();
        }
    }
    assert!(l.len() == 1 && has(&l, Kind::Effect, "Umfang: Nur Probleme"), "{l:?}");
}

/// Eine klickbare Beschriftung ist eine Schaltfläche, kein Text zum Markieren.
#[test]
fn a_clickable_label_is_a_button() {
    let mut b = Bench::on();
    let from = devlog::last_seq();
    b.click_on("● Protokoll");
    let l = since(from);
    called(&l, "„● Protokoll“ · Statusleiste");
    assert!(has(&l, Kind::Effect, "Fenster geöffnet: Protokoll"), "{l:?}");
}

/// Ein Untermenü öffnet sich schon beim Zeigen; der Klick danach hat nichts mehr zu tun.
#[test]
fn a_submenu_that_is_already_open_is_no_problem() {
    let l = click("Rechtsklick Punkt", |p| {
        // links Platz für das Symbol
        let at = text(p, "       Hinzufügen").center();
        p.frames(vec![egui::Event::PointerMoved(at)], 12);
        at
    });
    called(&l, "„Hinzufügen“ · Menü");
    assert!(has(&l, Kind::Effect, "Das Untermenü war schon offen") && !l.iter().any(|e| e.0 == Kind::Blocked), "{l:?}");
}

/// Ein Regler meldet sich in jedem Bild; im Protokoll ist das Ziehen eine Handlung.
#[test]
fn dragging_a_slider_is_one_action() {
    let mut b = Bench::on();
    let label = b.texts.iter().find(|t| t.1 == "100%").expect("Zoom in der Statusleiste").0;
    let at = pos2(label.left() - 90.0, label.center().y);
    let from = devlog::last_seq();
    b.drag(at, at + vec2(30.0, 0.0));
    let l = since(from);
    assert!(first(&l).0 == Kind::Drag && first(&l).1.starts_with("Regler „Zoom“ · Statusleiste"), "{l:?}");
    assert!(has(&l, Kind::Effect, "Zoom: 100 % → ") && actions(from).len() == 1, "{l:?}");
}
