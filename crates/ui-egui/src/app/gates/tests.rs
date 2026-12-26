//! Was nicht geht, sagt warum: Jede ausgegraute Schaltfläche nennt ihren Grund, und jeder Befehl
//! ändert entweder etwas oder gibt einen Hinweis.

use super::super::buttons::{all_tabs, each, Probe};
use super::super::effects::{diff, snapshot, State, STATES};
use super::*;

/// Ausgangslagen, in denen besonders viel nicht geht
const MORE: [State; 4] = [
    ("gesperrt", |a| {
        a.s.execute("node.lock", json!({"id": 3, "locked": true})).unwrap();
    }),
    ("Beziehung", |a| a.pick_arrow(0)),
    ("kleinste Schrift", |a| {
        a.s.execute("node.font", json!({"id": 3, "size": 8})).unwrap();
    }),
    ("Tabelle", |a| {
        a.s.execute("node.table", json!({"id": 3, "cells": [["a", "1"], ["b", "2"]]})).unwrap();
        a.select_cells(3, (1, 0), (1, 0));
    }),
];

fn states() -> impl Iterator<Item = State> {
    STATES.iter().copied().chain(MORE)
}

#[test]
fn every_grey_button_says_why() {
    let jobs: Vec<State> = states().collect();
    let bad = each(&jobs, |&(state, setup)| {
        let (mut out, mut seen) = (Vec::new(), std::collections::HashSet::new());
        for tab in all_tabs() {
            let mut p = Probe::new(tab);
            setup(&mut p.app);
            p.still();
            let (_, texts) = p.frames(vec![], 1);
            let grey = p.grey();
            for t in grey {
                let r = t.rect;
                // Titelleiste, Seitenleiste und Statusleiste stehen bei jedem Register gleich
                if !seen.insert((ribbon::tab_label(p.app.ribbon_tab), r.min.x as i32, r.min.y as i32)) || r.min.x > p.size.x - 330.0 && tab != 0 {
                    continue;
                }
                p.app.notice = None;
                let map = p.app.s.map.clone();
                p.click(r.center());
                let why = p.app.notice.as_ref().map(|n| n.why.clone()).unwrap_or_default();
                if std::env::var_os("GREY").is_some() || !p.said_why() || p.app.s.map != map {
                    let mark = if p.app.s.map != map { "ÄNDERT ETWAS " } else if p.said_why() { "" } else { "OHNE GRUND " };
                    p.app.notice = None;
                    let name = p.name_of(&t, &texts);
                    out.push(format!("{mark}{state} – {}: {name} → {why}", ribbon::tab_label(tab)));
                }
            }
        }
        out
    });
    for b in &bad {
        eprintln!("{b}");
    }
    let bad: Vec<_> = bad.into_iter().filter(|b| b.starts_with("ÄNDERT") || b.starts_with("OHNE")).collect();
    assert!(bad.is_empty(), "{bad:#?}");
}

/// Ausgegraut wird nur über `Gate`, damit es immer einen Grund gibt. Ausnahmen haben in der Zeile
/// davor einen Kommentar „ohne Hinweis: warum“.
#[test]
fn nothing_is_greyed_out_without_a_gate() {
    fn walk(dir: &std::path::Path, out: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
                continue;
            }
            let name = p.to_string_lossy().replace('\\', "/");
            // hier wird aus dem Grund die ausgegraute Schaltfläche
            if !name.ends_with(".rs") || name.ends_with("syslook/gate.rs") || name.ends_with("tests.rs") {
                continue;
            }
            // unter Windows stehen im Quelltext andere Zeilenenden
            let text = std::fs::read_to_string(&p).unwrap().replace("\r\n", "\n");
            let text = text.split("#[cfg(test)]\nmod tests").next().unwrap_or_default();
            let mut before = "";
            for (i, line) in text.lines().enumerate() {
                let grey = ["add_enabled(", "add_enabled_ui(", ".disable()", "set_enabled("].iter().any(|w| line.contains(w));
                if grey && !line.contains("gate.open()") && !before.contains("// ohne Hinweis: ") {
                    out.push(format!("{}:{}: {}", name.rsplit("/src/").next().unwrap_or(&name), i + 1, line.trim()));
                }
                before = line;
            }
        }
    }
    let mut found = Vec::new();
    walk(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut found);
    assert!(found.is_empty(), "ohne Grund ausgegraut, stattdessen `Gated` benutzen: {found:#?}");
}

/// Auswahl aus einer Galerie oder Liste: Ist der Wert schon gewählt, zeigt das die Galerie.
const CHOICES: [&str; 18] = [
    "view.ui", "view.paper", "view.map", "style.shape.", "style.line.", "style.texture.", "layout.", "node.shape.", "format.marker.", "format.style.",
    "format.lineSpacing.", "arrow.", "node.home", "grid.preset.", "grid.kind.", "grid.major.", "grid.anchor.", "track.markup.",
];

#[test]
fn every_command_does_something_or_says_why() {
    let only = std::env::var("COMMAND").unwrap_or_default();
    let ids: Vec<&str> = chrome::COMMANDS.iter().map(|c| c.1).filter(|id| id.contains(&only)).collect();
    let jobs: Vec<(State, &str)> = states().flat_map(|s| ids.iter().map(move |&id| (s, id))).collect();
    let bad = each(&jobs, |&((state, setup), id)| {
        let begin = |mut p: Probe| {
            setup(&mut p.app);
            // sonst wäre der Formatbereich schon offen
            p.app.pane_page = inspector::Page::Content;
            p.app.notice = None;
            p.outside.clear();
            native::take_requests();
            p
        };
        let mut found = String::new();
        // ohne gezeichnetes Bild geht es schnell; nur was dort nichts tut, noch einmal genau
        for drawn in [false, true] {
            let mut p = begin(if drawn { Probe::new(0) } else { Probe::undrawn(0) });
            let (before, map) = (snapshot(&p.app), p.app.s.map.clone());
            p.app.run(id);
            let told = p.app.notice.clone();
            if drawn {
                p.frames(vec![], 3);
            }
            let mut d = diff(&before, &snapshot(&p.app));
            // die Schreibmarke meldet sich in jedem Bild bei der Eingabemethode
            p.outside.retain(|c| !c.starts_with("IME") && !c.starts_with("Title"));
            d.push_str(&p.outside.join(" "));
            if told.as_ref().is_some_and(|n| n.blocked()) && p.app.s.map != map {
                return vec![format!("GEHT DOCH {state}: {id}: {d}")];
            }
            if !d.is_empty() || !native::take_requests().is_empty() {
                found = told.map_or(format!("Wirkung {d}"), |n| n.why);
            } else if drawn && p.still() != begin(Probe::new(0)).still() {
                found = "nur Bild".into();
            }
            if !found.is_empty() {
                break;
            }
        }
        if !found.is_empty() {
            return if std::env::var_os("GREY").is_some() { vec![format!("ok {state}: {id}: {found}")] } else { vec![] };
        }
        if CHOICES.iter().any(|c| id.starts_with(c)) { vec![] } else { vec![format!("NICHTS {state}: {id}")] }
    });
    for b in &bad {
        eprintln!("{b}");
    }
    let bad: Vec<_> = bad.into_iter().filter(|b| !b.starts_with("ok")).collect();
    assert!(bad.is_empty(), "{bad:#?}");
}

/// Hervorgehoben ist die Ebene, bis zu der die Map gerade genau aufgeklappt ist.
#[test]
fn the_shown_level_is_known() {
    let mut p = super::super::buttons::Probe::new(5);
    // Mitte › Ast B › B1 › B1a: drei Ebenen
    assert_eq!(p.app.current_level(), Some(3));
    for level in [1u8, 2, 3] {
        p.app.run(&format!("view.level.{level}"));
        assert_eq!(p.app.current_level(), Some(level));
    }
    // nur ein Ast zu: keine der Ebenen trifft zu
    let m = &mut p.app.s.map;
    let a = m.preorder().into_iter().find(|&i| m.nodes[i].text == "Ast A").unwrap();
    m.nodes[a].folded = true;
    assert_eq!(p.app.current_level(), None);
}
