//! Fenster, in denen nichts gewählt wurde: „OK“, „Abbrechen“ und Esc lassen die Map, wie sie ist.

use super::buttons::Probe;
use super::*;

/// Hier fügt „OK“ schon mit der Vorgabe etwas ein, sortiert oder rechnet, wie in Word.
const ACTS: [&str; 11] = [
    "Farben", "Formel", "Tabelle einfügen", "Zellen einfügen", "Zellen löschen", "Zellen teilen", "Tabellenformel", "Tabelle in Text", "Zahlen hochrechnen", "Reihe fortsetzen",
    "Ansicht speichern",
];
/// Ein angefangener Kommentar bleibt bei Esc als Entwurf stehen.
const KEEPS: [&str; 1] = ["Kommentar-Entwurf"];

/// Drückt `end` in jedem Fenster, das diese Schaltfläche hat, und nennt die, in denen sich etwas tat.
fn changed_by(end: &str) -> (usize, Vec<String>) {
    let (mut seen, mut bad) = (0, Vec::new());
    for (name, setup) in surfaces::SURFACES {
        let mut p = surfaces::start(*setup);
        if end != "Esc" && !p.shows(end) {
            continue;
        }
        if end == "Esc" && !p.shows("Abbrechen") {
            continue;
        }
        seen += 1;
        let state = |p: &Probe| (p.app.s.map.clone(), p.app.s.undo.len());
        let before = state(&p);
        if end == "Esc" {
            p.frame(vec![egui::Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
            p.frames(vec![], 3);
        } else {
            p.press(end);
        }
        if end != "OK" && p.shows("Abbrechen") && !KEEPS.contains(name) {
            bad.push(format!("{name}: bleibt offen"));
        }
        let after = state(&p);
        if (after.0 != before.0 || after.1 != before.1) && !(end == "OK" && ACTS.contains(name)) {
            bad.push(format!("{name}: Verlauf {} → {}, Map {}", before.1, after.1, if after.0 == before.0 { "gleich" } else { "anders" }));
        }
    }
    (seen, bad)
}

#[test]
fn ok_without_a_choice_changes_nothing() {
    let (seen, bad) = changed_by("OK");
    assert!(seen > 10 && bad.is_empty(), "{seen} Fenster\n{}", bad.join("\n"));
}

#[test]
fn cancel_changes_nothing() {
    let (seen, bad) = changed_by("Abbrechen");
    assert!(seen > 10 && bad.is_empty(), "{seen} Fenster\n{}", bad.join("\n"));
}

#[test]
fn escape_closes_and_changes_nothing() {
    let (seen, bad) = changed_by("Esc");
    assert!(seen > 10 && bad.is_empty(), "{seen} Fenster\n{}", bad.join("\n"));
}

/// Krumme Werte, wie sie aus Dateien, per MCP oder vom Ziehen mit der Maus kommen.
fn odd(p: &mut Probe) {
    let id = p.app.s.sel;
    for (cmd, params) in [
        ("node.font", json!({"id": id, "size": 13.37, "family": "Lato", "underline": "dotDash", "letterSpacing": 0.37, "strike": "double", "caps": "small", "align": "center", "color": "#123456"})),
        ("node.lineSpacing", json!({"id": id, "value": 1.234})),
        ("node.size", json!({"id": id, "width": 123.456, "height": 45.678, "padding": 7.77})),
        ("node.fill", json!({"id": id, "color": "#abcdef", "gradient": "vertical", "transparency": 33.3})),
        ("node.border", json!({"id": id, "color": "#654321", "width": 1.23})),
        ("node.shadow", json!({"id": id, "shadow": true, "distance": 3.21, "blur": 4.56})),
        ("node.glow", json!({"id": id, "size": 6.54})),
        ("style.set", json!({"watermark": "Entwurf", "watermarkLook": {"size": 77.7}, "spacing": 1.13})),
        ("style.canvas", json!({"handDrawn": true, "texture": "linen", "fill": "crosshatch", "gradient": "#ddeeff"})),
    ] {
        p.app.s.execute(cmd, params).unwrap_or_else(|e| panic!("{cmd}: {e}"));
    }
    p.frames(vec![], 3);
}

#[test]
fn odd_values_survive_ok() {
    let mut bad = Vec::new();
    for id in ["dialog.font", "dialog.paragraph", "dialog.topic", "dialog.mapLook", "dialog.fillEffects", "dialog.watermark", "dialog.zoom", "dialog.gantt", "dialog.ganttBars"] {
        let mut p = surfaces::start(odd);
        let before = (p.app.s.map.clone(), p.app.s.undo.len(), p.app.zoom);
        p.app.run(id);
        p.frames(vec![], 3);
        if !p.shows("OK") {
            continue;
        }
        p.press("OK");
        if (&p.app.s.map, p.app.s.undo.len(), p.app.zoom) != (&before.0, before.1, before.2) {
            let n = |m: &Map| format!("{:?} {:?}", m.nodes[p.app.s.sel], m.style);
            let (a, b) = (n(&before.0), n(&p.app.s.map));
            let at = a.bytes().zip(b.bytes()).position(|(x, y)| x != y).unwrap_or(0);
            let cut = |s: &str| s.chars().skip(at.saturating_sub(60)).take(160).collect::<String>();
            bad.push(format!("{id}: Verlauf {} → {}\n  vorher  {}\n  nachher {}", before.1, p.app.s.undo.len(), cut(&a), cut(&b)));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Während ein Fenster offen ist, ändert sich die Mindmap in einem zweiten Fenster: Es stürzt nicht
/// ab, weder beim Zeichnen noch bei „OK“. Ergebnis: wo „OK“ danach noch etwas geändert hat.
fn meanwhile(change: fn(&mut mindfrei_core::engine::Session)) -> Vec<&'static str> {
    let mut acted = Vec::new();
    for (name, setup) in surfaces::SURFACES {
        let run = std::panic::catch_unwind(|| {
            let mut p = surfaces::start(*setup);
            let mut other = p.app.s.clone();
            change(&mut other);
            p.app.take_twin(&other, &None);
            p.frames(vec![], 3);
            let before = p.app.s.map.clone();
            if p.shows("OK") {
                p.press("OK");
            }
            p.frames(vec![], 2);
            p.app.s.map != before
        });
        match run {
            Err(_) => panic!("{name}: Absturz"),
            Ok(true) => acted.push(*name),
            Ok(false) => {}
        }
    }
    acted
}

#[test]
fn topics_may_vanish_behind_an_open_window() {
    meanwhile(|s| {
        s.map = Map::new("Klein");
        s.sel = s.map.root;
    });
}

/// Auf der anderen Seite steht unter derselben Kennung ein anderer Punkt.
#[test]
fn no_window_acts_on_another_page() {
    let acted = meanwhile(|s| {
        s.execute("page.add", json!({"title": "Andere"})).unwrap();
    });
    assert_eq!(acted, ["Ansicht speichern"], "gilt der Seite, die man sieht");
}

/// Hinter einem Fenster bleibt die Mindmap, wie sie ist: Tippen und „Entf“ gelten nur dem Fenster.
#[test]
fn keys_never_reach_the_map_behind_a_window() {
    let mut wrong = Vec::new();
    for (name, setup) in surfaces::SURFACES {
        let mut p = surfaces::start(*setup);
        p.frames(vec![], 3);
        if p.ctx.memory(|m| m.top_modal_layer()).is_none() || p.app.present.is_some() {
            continue;
        }
        if let Some(f) = p.ctx.memory(|m| m.focused()) {
            p.ctx.memory_mut(|m| m.surrender_focus(f));
        }
        let texts = |p: &Probe| p.app.s.map.preorder().into_iter().map(|i| p.app.s.map.nodes[i].text.clone()).collect::<Vec<_>>();
        let before = texts(&p);
        p.frames(vec![egui::Event::Text("ü".into())], 3);
        let edits = p.app.edit.is_some();
        p.app.edit = None;
        p.frames(vec![egui::Event::Key { key: Key::Delete, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }], 3);
        if edits || texts(&p) != before {
            wrong.push((*name, edits, p.app.modal_open()));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Was man einstellt und mit „OK“ bestätigt, steht beim nächsten Öffnen genauso da: Ein zweites „OK“
/// ändert nichts mehr. Zufällige Klicks und Zahlen; mehr davon mit `DLG_COUNT` und `DLG_SEED`.
#[test]
fn what_was_set_is_shown_again() {
    use crate::app::ribbon::{IM_TAB, TD_TAB};
    let var = |name: &str, or: u64| std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(or);
    let windows = [
        (0, "dialog.fillEffects"), (0, "dialog.font"), (0, "dialog.gantt"), (0, "dialog.ganttBars"), (0, "dialog.mapLook"), (0, "dialog.paragraph"), (0, "dialog.watermark"), (0, "dialog.topic"),
        (0, "dialog.sums"), (0, "node.formulaEdit"), (0, "node.remindEdit"), (0, "node.valueEdit"), (0, "view.sheetFields"), (TD_TAB, "table.margins"), (TD_TAB, "table.props"), (IM_TAB, "image.cropEdit"),
    ];
    let first = var("DLG_SEED", 1);
    let jobs: Vec<(usize, &str, u64)> = (first..first + var("DLG_COUNT", 3)).flat_map(|s| windows.iter().map(move |&(tab, id)| (tab, id, s))).collect();
    let key = |key, modifiers| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
    let runs = std::sync::atomic::AtomicUsize::new(0);
    let bad = super::buttons::each(&jobs, |&(tab, id, seed)| {
        let mut p = Probe::new(tab);
        let mut r = id.bytes().fold(seed, |r, b| r.wrapping_mul(31).wrapping_add(b.into()));
        let mut next = |n: usize| {
            r = r.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (r >> 33) as usize % n
        };
        let open = |p: &mut Probe| {
            p.app.run(id);
            p.frames(vec![], 3);
            p.app.modal_open() && p.shows("OK")
        };
        open(&mut p);
        let mut did = String::new();
        for _ in 0..2 + next(5) {
            let texts = p.frames(vec![], 1).1;
            let all: Vec<_> = p.targets().into_iter().filter(|t| t.layer.order != egui::Order::Background && p.on_top(t)).collect();
            if all.is_empty() {
                break;
            }
            let at = all[next(all.len())].rect;
            let name = texts.iter().filter(|(r, _)| at.expand(1.0).contains_rect(*r)).map(|(_, s)| s.as_str()).collect::<Vec<_>>().join(" ");
            if ["OK", "Abbrechen"].contains(&name.as_str()) {
                continue;
            }
            did += &format!(" › {name} {:?}", at.center());
            p.click(at.center());
            p.frames(vec![], 2);
            if p.ctx.text_edit_focused() && next(2) == 0 {
                let n = ["7", "12", "3,5", "150", "0", "-4"][next(6)];
                p.frame(vec![key(Key::A, Modifiers { ctrl: !cfg!(target_os = "macos"), ..Modifiers::COMMAND })]);
                p.frames(vec![egui::Event::Text(n.into())], 2);
                did += &format!(" = {n}");
            }
        }
        for _ in 0..2 {
            if egui::Popup::is_any_open(&p.ctx) {
                p.frames(vec![key(Key::Escape, Modifiers::NONE)], 3);
            }
        }
        if !p.app.modal_open() || !p.shows("OK") {
            return vec![];
        }
        let start = (p.app.s.map.clone(), p.app.s.undo.len());
        p.press("OK");
        // alles aus einem Fenster ist ein Schritt, und der nimmt es ganz zurück
        let steps = p.app.s.undo.len().saturating_sub(start.1);
        if steps > 0 {
            let map = p.app.s.map.clone();
            p.app.run("edit.undo");
            if steps > 1 || p.app.s.map != start.0 {
                return vec![format!("{id} (Startwert {seed}): {steps} Schritte{did}")];
            }
            p.app.run("edit.redo");
            if p.app.s.map != map {
                return vec![format!("{id} (Startwert {seed}): Wiederholen ergibt anderes{did}")];
            }
            p.frames(vec![], 2);
        }
        // eine Eingabe, die nicht geht, lässt das Fenster offen
        if p.app.modal_open() || !open(&mut p) {
            return vec![];
        }
        runs.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let before = (p.app.s.map.clone(), p.app.s.undo.len());
        p.press("OK");
        if (&p.app.s.map, p.app.s.undo.len()) == (&before.0, before.1) { vec![] } else { vec![format!("{id} (Startwert {seed}){did}")] }
    });
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    assert!(runs.into_inner() > jobs.len() / 2, "zu wenige Fenster kamen bis zum zweiten „OK“");
}
