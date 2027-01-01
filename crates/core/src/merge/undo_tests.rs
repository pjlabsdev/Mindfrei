//! Zwei Personen an einer Mindmap mit mehreren Seiten: Rückgängig und Wiederholen nehmen nur eigene
//! Schritte mit, was die andere Person geschrieben hat, steht danach noch da, und zwar einmal.

use super::tests::*;
use crate::engine::Session;
use crate::model::{Map, NodeId};
use serde_json::{json, Value};

/// Alle Texte aller Seiten.
fn texts(m: &Map) -> Vec<String> {
    (0..m.page_count()).filter_map(|i| m.page(i)).flat_map(|p| p.preorder().into_iter().map(|i| p.nodes[i].text.clone()).collect::<Vec<_>>()).collect()
}

/// Marken einer Person („B12.“) und wie oft sie höchstens auf einer Seite stehen: Kopierte Seiten haben
/// dieselben noch einmal.
fn marks(s: &Session, of: char) -> Vec<(String, usize)> {
    let mut most = std::collections::BTreeMap::<String, usize>::new();
    for page in (0..s.map.page_count()).filter_map(|i| s.map.page(i)) {
        let mut here = std::collections::BTreeMap::<String, usize>::new();
        for i in page.preorder() {
            for w in page.nodes[i].text.split(' ').filter(|w| w.starts_with(of) && w.ends_with('.')) {
                *here.entry(w.to_string()).or_default() += 1;
            }
        }
        for (w, n) in here {
            let m = most.entry(w).or_default();
            *m = n.max(*m);
        }
    }
    most.into_iter().collect()
}

fn under(m: &Map, id: NodeId) -> Vec<&str> {
    let mut v = vec![m.nodes[id].text.as_str()];
    for &c in &m.nodes[id].children {
        v.extend(under(m, c));
    }
    v
}

/// Weitere Läufe mit `UNDO_SEED` und `UNDO_COUNT`.
#[test]
fn undo_never_takes_what_others_wrote() {
    let env = |k: &str, d: u64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let first = env("UNDO_SEED", 1);
    let mut bad = Vec::new();
    for seed in first..first + env("UNDO_COUNT", 60) {
        let d = Dir::new(&format!("zurueck-{seed}"));
        let f = d.file("plan.mm");
        let mut a = Session::new(Map::new("Plan"));
        a.save_to(f.clone()).unwrap();
        let b = Session::open(&f).unwrap();
        let mut both = [a, b];
        let mut n = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut pick = |max: usize| {
            n ^= n << 13;
            n ^= n >> 7;
            n ^= n << 17;
            (n >> 11) as usize % max
        };
        let mut said: Vec<String> = Vec::new();
        // was seine Verfasser selbst einmal weggenommen haben, darf fehlen
        let mut dropped: Vec<String> = Vec::new();
        for step in 0..80 {
            let who = pick(2);
            let (me, other) = [('A', 'B'), ('B', 'A')][who];
            let s = &mut both[who];
            let (before, own) = (marks(s, other), marks(s, me));
            let all = s.map.preorder();
            let at = all[pick(all.len())];
            let mine = s.map.nodes[at].text.starts_with(me);
            let free = !under(&s.map, at).iter().any(|t| t.contains(&format!("{other}")));
            let (cmd, p): (&str, Value) = match pick(16) {
                0..=2 => ("node.addChild", json!({"id": at, "text": format!("{me}{step}.")})),
                3 if mine => ("node.edit", json!({"id": at, "newText": format!("{} neu{step}", s.map.nodes[at].text)})),
                4 => ("node.edit", json!({"id": s.map.root, "newText": format!("Thema {step}")})),
                5 if mine && free && at != s.map.root => ("node.delete", json!({"id": at})),
                6 if mine && at != s.map.root => ("node.reparent", json!({"id": at, "parent": all[pick(all.len())]})),
                7 => ("page.add", json!({"title": format!("Seite {me}{step}")})),
                8 => ("page.switch", json!({"index": pick(s.map.page_count())})),
                9 => ("page.rename", json!({"title": format!("Name {me}{step}")})),
                13 if s.map.page_count() < 5 => ("page.add", json!({"copy": true, "title": format!("Kopie {me}{step}")})),
                10 | 11 => ("edit.undo", json!({})),
                12 => ("edit.redo", json!({})),
                _ => {
                    let data = std::fs::read(&f).unwrap();
                    if s.disk_print() != Some(Session::print(&data)) {
                        if let Err(e) = s.take_over(&data) {
                            bad.push(format!("Startwert {seed}, {me}: {e} nach {said:#?}"));
                            break;
                        }
                        said.push(format!("{me} übernimmt: {:?}", texts(&s.map)));
                    }
                    if s.dirty {
                        run(s, "file.save", json!({}));
                        said.push(format!("{me} speichert"));
                    }
                    ("", json!({}))
                }
            };
            let words = |s: &Session| {
                let mut n = std::collections::BTreeMap::<String, usize>::new();
                texts(&s.map).iter().flat_map(|t| t.split(' ')).filter(|w| w.starts_with(me) && w.ends_with('.')).for_each(|w| *n.entry(w.into()).or_default() += 1);
                n
            };
            let had = words(s);
            if !cmd.is_empty() {
                let ok = s.execute(cmd, p.clone()).is_ok();
                // auf einer kopierten Seite kann es noch stehen, bis jemand die Kopie zurücknimmt
                let has = words(s);
                dropped.extend(had.into_iter().filter(|(w, n)| has.get(w).is_none_or(|m| m < n)).map(|(w, _)| w));
                said.push(format!("{me} {cmd} {p} {ok}: {:?}", texts(&s.map)));
            }
            let (after, left) = (marks(s, other), marks(s, me));
            dropped.extend(own.into_iter().map(|(w, _)| w).filter(|w| !left.iter().any(|(x, _)| x == w)));
            let gone: Vec<_> = before.iter().filter(|(w, _)| !dropped.contains(w) && !after.iter().any(|(x, _)| x == w)).collect();
            let twice: Vec<_> = after.iter().chain(&left).filter(|(_, n)| *n > 1).collect();
            if !gone.is_empty() || !twice.is_empty() {
                bad.push(format!("Startwert {seed}: weg {gone:?}, doppelt {twice:?} nach {:#?}", &said[said.len().saturating_sub(30)..]));
                break;
            }
        }
    }
    assert!(bad.is_empty(), "{} Läufe: {}", bad.len(), bad[0]);
}
