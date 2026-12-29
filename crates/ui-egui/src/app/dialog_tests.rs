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
