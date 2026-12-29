//! Nach jedem Befehl gespeichert und wieder geöffnet: Es fehlt nichts, was vorher eingestellt war.

use super::headless::app;
use super::smoke::{full, sample, SKIP};
use super::*;
use crate::model::Node;

fn tenth((x, y): (f32, f32)) -> (f32, f32) {
    ((x * 10.0).round() / 10.0 + 0.0, (y * 10.0).round() / 10.0 + 0.0)
}

/// Alles, was an einem Thema eingestellt ist, ohne Kennungen und Nachbarn.
fn plain(m: &Map, i: NodeId) -> String {
    let mut n = Node { uid: String::new(), parent: None, children: Vec::new(), changes: Vec::new(), ..m.nodes[i].clone() };
    n.extra_attrs.sort();
    // die Seite gilt nur für Hauptäste, alles darunter liegt auf derselben
    if m.nodes[i].parent != Some(m.root) {
        n.side = crate::model::Side::Right;
    }
    // die Datei rundet Lagen auf ein Zehntel und die Schriftgröße auf vier Stellen
    n.free = n.free.map(tenth);
    n.offset = n.offset.map(tenth);
    n.bend = n.bend.map(|b| b.map(tenth));
    n.font_scale = n.font_scale.map(|f| (f * 10000.0).round() / 10000.0);
    format!("{n:?}")
}

/// Ein Thema nach dem anderen von oben nach unten, ohne Kennungen.
fn all_of(m: &Map) -> Vec<String> {
    let mut out = vec![format!("{:?} {:?} {}", m.style, m.page_title, m.pages.len())];
    let mut order = Vec::new();
    let mut open = vec![m.root];
    while let Some(i) = open.pop() {
        order.push(i);
        open.extend(m.nodes[i].children.iter().rev());
    }
    let at = |i: NodeId| order.iter().position(|&x| x == i);
    for &i in &order {
        out.push(plain(m, i));
    }
    // Beziehungen stehen in der Datei bei ihrem Anfang, ihre Reihenfolge untereinander ist gleich
    let mut arrows: Vec<_> = m.arrows.iter().map(|a| format!("{:?} {:?} {:?} {:?} {:?} {:?}", at(a.from), at(a.to), a.label, a.color, a.bend.map(|b| b.map(tenth)), a.look)).collect();
    arrows.sort();
    out.extend(arrows);
    out
}

/// `check` an allen Befehlen, auf alle Kerne verteilt.
fn over_all(check: &(dyn Fn(&str) -> Vec<String> + Sync)) {
    let alike = |id: &str| ["node.icon.", "node.clipart.", "palette.", "design."].iter().any(|p| id.starts_with(p));
    let other = |id: &str| SKIP.contains(&id) || ["file.", "window.", "edit.undo", "edit.redo", "view."].iter().any(|p| id.starts_with(p));
    let ids: Vec<&str> = chrome::COMMANDS.iter().map(|(_, id)| *id).filter(|id| !other(id)).enumerate().filter(|(i, id)| !alike(id) || i.is_multiple_of(12)).map(|x| x.1).collect();
    let workers = std::thread::available_parallelism().map_or(2, |n| n.get());
    let bad: Vec<String> = std::thread::scope(|s| {
        let parts: Vec<_> = (0..workers).map(|w| s.spawn({
            let ids = &ids;
            move || ids.iter().skip(w).step_by(workers).flat_map(|id| check(id)).collect::<Vec<_>>()
        })).collect();
        parts.into_iter().flat_map(|p| p.join().unwrap()).collect()
    });
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
#[ignore = "langer Lauf über alle Befehle"]
fn every_command_survives_saving() {
    let check = |id: &str| {
        let mut bad = Vec::new();
        for (sel, multi) in [(3, &[][..]), (1, &[2][..]), (0, &[][..])] {
            let mut app = app(sample());
            full(&mut app, 1360.0);
            app.s.sel = sel;
            app.multi = multi.iter().copied().collect();
            app.run(id);
            full(&mut app, 1360.0);
            app.commit_edit();
            let was = all_of(&app.s.map);
            let now = match crate::mm::parse(&crate::mm::write(&app.s.map)) {
                Ok(m) => all_of(&m),
                Err(e) => vec![e.to_string()],
            };
            if let Some((a, b)) = was.iter().zip(&now).find(|(a, b)| a != b) {
                // ab der ersten Stelle, die abweicht
                let k = a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count().saturating_sub(40);
                let cut = |s: &str| s.chars().skip(k).take(110).collect::<String>();
                bad.push(format!("{id} an {sel}+{multi:?}: vorher {} | danach {}", cut(a), cut(b)));
            } else if was.len() != now.len() {
                bad.push(format!("{id} an {sel}+{multi:?}: {} statt {} Teile", now.len(), was.len()));
            }
        }
        bad
    };
    over_all(&check);
}

/// Kopiert und eingefügt oder dupliziert sieht ein Thema nach jedem Befehl aus wie vorher.
#[test]
#[ignore = "langer Lauf über alle Befehle"]
fn a_copy_keeps_everything_a_command_sets() {
    let check = |id: &str| {
        let mut bad = Vec::new();
        for way in ["edit.paste", "edit.duplicate", "node.copyInto"] {
            let mut app = app(sample());
            full(&mut app, 1360.0);
            app.s.sel = 3;
            app.run(id);
            full(&mut app, 1360.0);
            app.commit_edit();
            if app.s.map.nodes.get(3).is_none_or(|n| !n.alive) || app.s.map.nodes.get(6).is_none_or(|n| !n.alive) {
                continue;
            }
            // eine Kopie bekommt am neuen Platz ihre eigene Lage
            let look = |m: &Map, i: NodeId| {
                let mut m = m.clone();
                (m.nodes[i].free, m.nodes[i].offset) = (None, None);
                plain(&m, i)
            };
            let was = look(&app.s.map, 3);
            let s = &mut app.s;
            let done = match way {
                "edit.paste" => s.execute("edit.copy", json!({"id": 3})).and_then(|_| s.execute(way, json!({"id": 6}))),
                "edit.duplicate" => s.execute(way, json!({"id": 3})),
                _ => s.execute(way, json!({"id": 3, "to": 6})),
            };
            if let Err(e) = done {
                bad.push(format!("{id}, {way}: {e}"));
                continue;
            }
            let now = look(&s.map, s.sel);
            if was != now {
                let k = was.chars().zip(now.chars()).take_while(|(x, y)| x == y).count().saturating_sub(40);
                let cut = |s: &str| s.chars().skip(k).take(130).collect::<String>();
                bad.push(format!("{id}, {way}: vorher {} | Kopie {}", cut(&was), cut(&now)));
            }
        }
        bad
    };
    over_all(&check);
}
