//! Der Hinweis erscheint mit seinem Grund, verschwindet wieder, lässt Klicks durch und ist
//! abschaltbar.

use super::super::buttons::Probe;
use super::*;

/// Mitte der Schaltfläche im Menüband, deren Infotext so beginnt (nicht schon die Beschriftung).
fn button_at(p: &mut Probe, tip: &str) -> Pos2 {
    let below = p.app.canvas_rect.map_or(170.0, |c| c.min.y);
    let all: Vec<Rect> = p.ctx.viewport(|v| v.prev_pass.widgets.layers().flat_map(|(_, w)| w.iter()).map(|w| w.interact_rect).collect());
    for r in all.into_iter().filter(|r| r.max.y < below && r.width() < 180.0 && r.height() < 90.0) {
        let (_, t) = p.frames(vec![egui::Event::PointerMoved(r.center())], 3);
        if t.iter().any(|(_, s)| s.starts_with(tip)) {
            return r.center();
        }
    }
    panic!("„{tip}“ steht nicht im Menüband");
}

fn texts(p: &mut Probe) -> Vec<String> {
    p.frames(vec![egui::Event::PointerGone], 3).1.into_iter().map(|t| t.1).collect()
}

fn shows(p: &mut Probe, what: &str) -> bool {
    texts(p).iter().any(|t| t == what)
}

#[test]
fn a_click_on_a_grey_button_says_why() {
    let mut p = Probe::new(0);
    p.app.s.sel = p.app.s.map.root;
    p.frames(vec![], 2);
    let at = button_at(&mut p, "Ausschneiden (");
    assert!(p.app.notice.is_none(), "der Infotext allein ist noch kein Hinweis");
    let before = p.app.s.map.clone();
    p.click(at);
    assert_eq!(p.app.s.map, before);
    let n = p.app.notice.clone().expect("Hinweis");
    assert_eq!((n.kind, n.head.as_str(), n.why.as_str()), (Kind::Blocked, "„Ausschneiden“ geht gerade nicht", "Das zentrale Thema lässt sich nicht ausschneiden."));
    assert_eq!(p.app.status, "Ausschneiden: Das zentrale Thema lässt sich nicht ausschneiden");
    assert!(shows(&mut p, &n.head) && shows(&mut p, &n.why));
    // von selbst wieder weg
    p.frames(vec![], (f64::from(SECS) / p.step) as usize + 4);
    assert!(p.app.notice.is_none() && !shows(&mut p, &n.head));
}

#[test]
fn commands_say_why_from_everywhere() {
    let mut p = Probe::new(0);
    p.app.s.execute("node.lock", json!({"id": 3, "locked": true})).unwrap();
    // Tastatur, gesperrtes Thema: Meldung aus dem Kern
    p.app.run("node.delete");
    let n = p.app.notice.clone().expect("Hinweis");
    assert!(n.head.contains("geht gerade nicht") && n.why.contains("gesperrt") && !n.why.contains("node.delete"), "{n:?}");
    // Befehl ohne passende Auswahl, etwa aus der Befehlssuche oder der Menüleiste
    p.app.run("arrow.front");
    assert_eq!(p.app.notice.as_ref().unwrap().why, "Zuerst eine Beziehung auswählen.");
    // nichts ausgewählt
    p.app.deselected = Some(3);
    p.app.run("node.bold");
    assert!(p.app.notice.as_ref().unwrap().why.contains("nichts ausgewählt"));
    assert!(!p.app.s.map.nodes[3].bold);
}

#[test]
fn the_same_hint_stays_longer_instead_of_starting_over() {
    let mut p = Probe::new(0);
    p.app.refuse(Some("Fett"), "Darum");
    p.frames(vec![], 4);
    let first = p.app.notice.clone().unwrap();
    p.app.refuse(Some("Fett"), "Darum");
    p.frames(vec![], 2);
    let again = p.app.notice.clone().unwrap();
    assert!(again.since == first.since && again.until > first.until);
    // „Bis zum Schließen“ bleibt auch beim zweiten Mal stehen
    p.app.beh.hint_secs = 0;
    p.app.refuse(Some("Fett"), "Darum");
    p.app.refuse(Some("Kursiv"), "Darum");
    p.app.refuse(Some("Kursiv"), "Darum");
    p.frames(vec![], 200);
    assert!(p.app.notice.is_some());
}

#[test]
fn it_can_be_closed_and_leads_to_its_setting() {
    let mut p = Probe::new(0);
    p.app.beh.hint_secs = 0;
    p.app.refuse(Some("Fett"), "Darum");
    p.frames(vec![], 4);
    let buttons = |p: &Probe| {
        let mut b: Vec<Rect> = p.targets().iter().filter(|t| t.layer.order == Order::Tooltip).map(|t| t.rect).collect();
        b.sort_by(|a, b| a.min.x.total_cmp(&b.min.x));
        b
    };
    let b = buttons(&p);
    assert_eq!(b.len(), 2, "Einstellungen und Schließen");
    p.click(b[1].center());
    p.frames(vec![], 4);
    assert!(p.app.notice.is_none());
    p.app.refuse(Some("Fett"), "Darum");
    p.frames(vec![], 4);
    p.click(buttons(&p)[0].center());
    p.frames(vec![], 2);
    assert_eq!(p.app.backstage, Some(backstage::Page::Options));
    assert!(shows(&mut p, "Hinweis einblenden, wenn eine Funktion gerade nicht geht"));
}

#[test]
fn clicks_go_through_the_card() {
    let mut p = Probe::new(0);
    p.app.beh.hint_secs = 0;
    p.app.refuse(None, "Darum");
    p.frames(vec![], 4);
    let c = p.app.canvas_rect.unwrap();
    // eine Stelle auf der Karte, links neben dem Text
    let at = pos2(c.center().x - 60.0, c.top() + 30.0);
    assert!(!p.app.nothing_selected());
    p.click(at);
    p.frames(vec![], 2);
    assert!(p.app.nothing_selected(), "der Klick erreicht die Arbeitsfläche darunter");
}

#[test]
fn switched_off_only_the_status_bar_tells() {
    let mut p = Probe::new(0);
    p.app.beh.hints = false;
    p.app.refuse(Some("Fett"), "Darum");
    assert!(p.app.notice.is_none());
    assert_eq!(p.app.status, "Fett: Darum");
    assert!(!shows(&mut p, "„Fett“ geht gerade nicht"));
}

#[test]
fn messages_of_the_core_lose_their_id() {
    assert_eq!(split_error("node.delete: das Thema ist gesperrt"), (mindfrei_core::engine::find_command("node.delete").map(|c| c.label), "das Thema ist gesperrt"));
    assert_eq!(split_error("Datei fehlt: a.mm"), (None, "Datei fehlt: a.mm"));
    assert_eq!(sentence("das Thema ist gesperrt"), "Das Thema ist gesperrt.");
    assert_eq!(sentence("Zuerst einen Punkt anklicken."), "Zuerst einen Punkt anklicken.");
    assert_eq!(sentence(" "), "");
}

/// Abgeschaltet reicht die Statuszeile. Im Bereich „Datei“ gibt es keine: ein Fehler erscheint dort trotzdem.
#[test]
fn an_error_is_never_lost() {
    let mut p = Probe::new(0);
    p.app.beh.hints = false;
    p.app.failed("Platte voll");
    assert!(p.app.notice.is_none());
    p.app.backstage = Some(backstage::Page::Info);
    p.app.refuse(Some("Fett"), "Darum");
    assert!(p.app.notice.is_none());
    p.app.failed("Platte voll");
    assert!(shows(&mut p, "Platte voll."));
}

/// Tasten heißen wie auf diesem System: ⌘ nur auf dem Mac.
#[test]
fn keys_are_named_as_on_this_system() {
    let mut p = Probe::new(0);
    p.app.refuse(None, gates::NO_FORMAT);
    let why = p.app.notice.as_ref().unwrap().why.clone();
    assert_eq!((why.contains('⌘'), why.contains("Strg+")), (cfg!(target_os = "macos"), !cfg!(target_os = "macos")), "{why}");
}

/// Dateifenster und Rückfragen des Systems halten das Bild an: Die Zeit, die sie offen stehen,
/// darf nicht von der Zeit des Hinweises abgehen, sonst ist er weg, bevor man ihn sieht.
#[test]
fn a_file_window_does_not_use_up_the_time() {
    let mut p = Probe::new(0);
    let broken = std::env::temp_dir().join(format!("mindfrei-kaputt-{}.mm", std::process::id()));
    std::fs::write(&broken, "keine Mindmap").unwrap();
    native::answer(Some(vec![broken.clone()]), false);
    let slow = |p: &mut Probe| {
        p.app.run("file.open");
        p.frame(vec![]);
        // so lange stand das Fenster des Systems offen
        let step = std::mem::replace(&mut p.step, 60.0);
        p.frame(vec![]);
        p.step = step;
        p.frames(vec![], 4);
    };
    slow(&mut p);
    let n = p.app.notice.clone().expect("Hinweis steht noch");
    assert!(n.why.contains("nicht öffnen") && shows(&mut p, &n.why), "{n:?}");
    // dieselbe Datei noch einmal
    slow(&mut p);
    let again = p.app.notice.clone().expect("Hinweis steht noch");
    assert!(again.closing.is_none() && shows(&mut p, &again.why));
    native::answer(None, false);
    let _ = std::fs::remove_file(broken);
    p.frames(vec![], (f64::from(SECS) / p.step) as usize + 8);
    assert!(p.app.notice.is_none());
}
