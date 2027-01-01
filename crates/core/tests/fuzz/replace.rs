//! Suchen und Ersetzen mit zufälligen Texten: Die Zahl stimmt mit einer schlichten Zählung überein,
//! nichts bleibt stehen, und Rückgängig führt zurück.

use super::*;

const PARTS: &[&str] = &["a", "A", "b", "ß", "SS", "ä", "Ä", "a\u{308}", "İ", "ı", "ﬁ", "é", "👩‍👧", "😀", ".", "*", "(", "[", "$1", "\\", "\\n", " ", "-", "\n", "Σ", "ς", "1"];

fn text(r: &mut R, n: usize) -> String {
    (0..1 + r.u(n)).map(|_| r.of(PARTS)).collect()
}

/// Jeder Text der offenen Seite, in dem Ersetzen sucht.
fn texts(s: &Session) -> Vec<String> {
    let m = &s.map;
    let mut out: Vec<String> = m.preorder().into_iter().flat_map(|i| [Some(m.nodes[i].text.clone()), Some(m.nodes[i].note.clone()), m.nodes[i].callout.clone()]).flatten().collect();
    out.extend(m.arrows.iter().map(|a| a.label.clone()));
    out
}

#[test]
fn replacing_matches_a_plain_count() {
    let (first, count) = (setting("FUZZ_SEED", 1), setting("FUZZ_COUNT", 600));
    let mut bad = Vec::new();
    for seed in first..first + count {
        let mut r = R(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let mut s = Session::default();
        let root = s.map.root;
        for _ in 0..4 {
            let id = s.map.add_child(root, &text(&mut r, 8));
            s.map.nodes[id].note = text(&mut r, 8);
            s.map.nodes[id].callout = Some(text(&mut r, 5));
        }
        let (a, b) = (s.map.nodes[root].children[0], s.map.nodes[root].children[1]);
        s.execute("arrow.add", json!({"from": a, "to": b, "label": text(&mut r, 5)})).unwrap();
        let (find, rep) = (text(&mut r, 2), ["", "q", "Q$0", "zz"][r.u(4)]);
        let before = texts(&s);
        let plain: usize = before.iter().map(|t| t.matches(find.as_str()).count()).sum();
        let p = |case: bool| json!({"find": find, "replace": rep, "all": true, "matchCase": case, "notes": true});
        // genau geschrieben: dasselbe wie in jeder Programmiersprache
        let mut t = s.clone();
        let got = t.execute("edit.replace", p(true));
        let n = got.as_ref().map(|v| v["replaced"].as_u64().unwrap_or(0) as usize).unwrap_or(0);
        let want: Vec<String> = before.iter().map(|t| t.replace(find.as_str(), rep)).collect();
        if n != plain || texts(&t) != want {
            let d = texts(&t).into_iter().zip(&want).find(|(a, b)| a != *b);
            bad.push(format!("{seed} genau {find:?} -> {rep:?}: {n} statt {plain} ({got:?}), {d:?} in {before:?}"));
        }
        // gleich welche Schreibweise: mindestens so viele, und danach steht nichts mehr da
        let mut t = s.clone();
        let got = t.execute("edit.replace", p(false));
        let n = got.as_ref().map(|v| v["replaced"].as_u64().unwrap_or(0) as usize).unwrap_or(0);
        if n < plain {
            bad.push(format!("{seed} beliebig {find:?}: {n} statt mindestens {plain} ({got:?}) in {before:?}"));
        }
        if n > 0 {
            if !rep.is_empty() {
                if let Ok(v) = t.clone().execute("edit.replace", p(false)) {
                    if v["replaced"].as_u64().unwrap_or(0) > 0 {
                        bad.push(format!("{seed} beliebig {find:?} -> {rep:?}: beim zweiten Mal noch {v}, {:?}", texts(&t)));
                    }
                }
            }
            t.execute("edit.undo", json!({})).unwrap();
            if texts(&t) != before {
                bad.push(format!("{seed} {find:?}: Rückgängig führt nicht zurück"));
            }
        }
    }
    assert!(bad.is_empty(), "{} Funde:\n{}", bad.len(), bad.iter().take(12).cloned().collect::<Vec<_>>().join("\n"));
}
