//! Zufallstests: beliebige Maps in allen Anordnungen und Ausrichtungen, beliebige Befehlsfolgen.
//! Nichts darf abstürzen, keine Koordinate NaN werden, keine Datei unlesbar.

use mindfrei_core::engine::{command_specs, Session};
use mindfrei_core::layout;
use mindfrei_core::model::{Arrow, LayoutKind, Map, Shape};
use serde_json::{json, Value};

struct R(u64);
impl R {
    fn n(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn f(&mut self, a: f32, b: f32) -> f32 {
        a + (self.n() % 10000) as f32 / 10000.0 * (b - a)
    }
    fn u(&mut self, k: usize) -> usize {
        (self.n() % k as u64) as usize
    }
    fn g(&mut self) -> f64 {
        (self.n() % 20001) as f64 / 10.0 - 1000.0
    }
}

#[test]
fn random_maps_route_without_panic_or_nan() {
    for seed in 1..40u64 {
        let mut r = R(seed * 2654435761 + 7);
        let mut m = Map::new("Root");
        let n = 2 + r.u(if seed % 10 == 0 { 120 } else { 40 });
        for i in 0..n {
            let alive: Vec<usize> = m.preorder();
            let p = alive[r.u(alive.len())];
            let c = m.add_child(p, &format!("Punkt {i} {}", "x".repeat(r.u(30))));
            match r.u(12) {
                0 => m.nodes[c].free = Some((r.f(-800.0, 800.0), r.f(-800.0, 800.0))),
                1 => m.nodes[c].offset = Some((r.f(-300.0, 300.0), r.f(-300.0, 300.0))),
                2 => m.nodes[c].callout = Some("Sprechblase lang".into()),
                3 => m.nodes[c].summary = Some("Z".into()),
                4 => {
                    m.nodes[c].bend = Some([
                        (r.f(-500.0, 500.0), r.f(-500.0, 500.0)),
                        (r.f(-500.0, 500.0), r.f(-500.0, 500.0)),
                    ])
                }
                5 => m.nodes[c].folded = true,
                _ => {}
            }
        }
        let ids = m.preorder();
        for _ in 0..r.u(8) {
            let (a, b) = (ids[r.u(ids.len())], ids[r.u(ids.len())]);
            let bend = if r.u(2) == 0 {
                Some([
                    (r.f(-400.0, 400.0), r.f(-400.0, 400.0)),
                    (r.f(-400.0, 400.0), r.f(-400.0, 400.0)),
                ])
            } else {
                None
            };
            m.arrows.push(Arrow {
                from: a,
                to: b,
                label: "L".into(),
                color: None,
                bend,
                look: None,
            });
        }
        m.style.shape = Shape::ALL[r.u(Shape::ALL.len())];
        for kind in LayoutKind::ALL {
            m.style.layout = kind;
            let l = layout::compute(&m, kind, &|_, d| (60.0 + d as f32 * 3.0, 24.0));
            assert!(
                l.bounds.x.is_finite() && l.bounds.w.is_finite() && l.bounds.h.is_finite(),
                "seed {seed} {kind:?} bounds"
            );
            for c in l
                .curves
                .iter()
                .flatten()
                .flat_map(|p| p.iter())
                .chain(l.arrow_paths.iter().flatten().flatten())
            {
                for (x, y) in c {
                    assert!(x.is_finite() && y.is_finite(), "seed {seed} {kind:?} NaN");
                }
            }
        }
    }
}

#[test]
fn no_overlap_in_any_direction() {
    use mindfrei_core::model::Direction;
    let mut bad = std::collections::BTreeMap::<String, usize>::new();
    for seed in 1..40u64 {
        let mut r = R(seed * 2654435761 + 11);
        let mut m = Map::new("Mitte");
        for i in 0..(3 + r.u(40)) {
            let alive = m.preorder();
            let p = alive[r.u(alive.len().min(1 + i / 2))];
            let c = m.add_child(p, &format!("Punkt {i} {}", "x".repeat(r.u(25))));
            if r.u(8) == 0 {
                m.nodes[c].callout = Some("Sprechblase".into());
            }
            if r.u(10) == 0 {
                m.nodes[c].summary = Some("Summe".into());
            }
        }
        for kind in LayoutKind::ALL {
            for dir in Direction::ALL {
                let k = kind.with_direction(dir);
                m.style.layout = k;
                let l = layout::compute(&m, k, &|_, d| (60.0 + d as f32 * 3.0, 24.0));
                let mut rects: Vec<layout::Rect> = l.placed.iter().map(|p| p.rect).collect();
                rects.extend(l.placed.iter().filter_map(|p| p.callout));
                let mut n = 0;
                for i in 0..rects.len() {
                    for j in i + 1..rects.len() {
                        let (a, b) = (rects[i], rects[j]);
                        if a.x + 1.0 < b.x + b.w
                            && b.x + 1.0 < a.x + a.w
                            && a.y + 1.0 < b.y + b.h
                            && b.y + 1.0 < a.y + a.h
                        {
                            n += 1;
                        }
                    }
                }
                if n > 0 {
                    *bad.entry(format!("{kind:?}->{dir:?}={k:?}")).or_default() += 1;
                }
            }
        }
    }
    assert!(bad.is_empty(), "Überlappungen: {bad:#?}");
}

#[test]
fn every_layout_takes_every_direction() {
    use mindfrei_core::model::Direction;
    for k in LayoutKind::ALL {
        for d in Direction::ALL {
            assert_eq!(k.with_direction(d).direction(), Some(d), "{k:?} {d:?}");
        }
        if let Some(d) = k.direction() {
            assert_eq!(k.with_direction(d), k, "{k:?} bleibt");
        }
    }
}


fn val(r: &mut R, key: &str, s: &Session) -> Value {
    let nodes = s.map.nodes.len();
    if r.u(3) > 0 {
        match key {
            "id" | "parent" | "from" | "to" => {
                return json!(s.map.preorder()[r.u(s.map.preorder().len())])
            }
            _ => {}
        }
    }
    match r.u(14) {
        0 => Value::Null,
        1 => json!(r.u(nodes + 2)),
        2 => json!(-1),
        3 => json!(r.g()),
        4 => json!(true),
        5 => json!(false),
        6 => json!("x"),
        7 => json!(["#ff0000", "a"]),
        8 => json!([[r.g(), r.g()], [r.g(), r.g()]]),
        9 => {
            json!({"index": r.u(12), "label": "L", "value": "{seite}", "from": r.u(10), "to": r.u(10), "on": true})
        }
        10 => json!(format!("{}/{}", r.u(4), r.u(4))),
        11 => json!(
            [
                "up",
                "down",
                "left",
                "right",
                "both",
                "vertical",
                "A3",
                "custom",
                "none",
                "br",
                "tl",
                "last",
                "technical",
                "1e400"
            ][r.u(14)]
        ),
        12 => json!(1e300),
        _ => json!(key),
    }
}

/// Eigene Vorlagen, Standards und AutoKorrektur landen in einem eigenen Ordner statt in dem dieses Rechners.
fn own_data_folder() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("mindfrei-zufall-{}", std::process::id()));
    for name in ["HOME", "XDG_DATA_HOME", "APPDATA"] {
        std::env::set_var(name, &dir);
    }
    dir
}

#[test]
fn random_commands_keep_the_map_valid() {
    let data = own_data_folder();
    let keys = [
        "id",
        "path",
        "parent",
        "text",
        "index",
        "label",
        "color",
        "bend",
        "delta",
        "all",
        "dir",
        "paper",
        "orientation",
        "width",
        "height",
        "margin",
        "scale",
        "header",
        "titleBlock",
        "fields",
        "from",
        "to",
        "icon",
        "size",
        "family",
        "align",
        "layout",
        "level",
        "name",
        "value",
        "x",
        "y",
        "dx",
        "dy",
        "find",
        "fitOne",
        "preset",
        "set",
        "add",
        "remove",
        "move",
        "on",
        "corner",
        "pages",
        "palette",
        "fromAuto",
        "toAuto",
        "rows",
        "formula",
        "key",
    ];
    let specs: Vec<_> = command_specs()
        .iter()
        .filter(|c| {
            !c.id.starts_with("file.")
                && !c.id.contains("xport")
                && !c.id.contains("mport")
                && !c.id.starts_with("app.")
                && c.id != "speech.read"
        })
        .collect();

    let mut panics = std::collections::BTreeMap::<String, String>::new();
    for seed in 1..60u64 {
        let mut r = R(seed.wrapping_mul(0x9E3779B97F4A7C15) | 1);
        let mut s = Session::default();
        for _ in 0..300 {
            let c = specs[r.u(specs.len())];
            let mut p = serde_json::Map::new();
            for _ in 0..r.u(5) {
                let k = keys[r.u(keys.len())];
                p.insert(k.into(), val(&mut r, k, &s));
            }
            let pv = Value::Object(p);
            let res = s.execute(c.id, pv.clone());
            if let Err(e) = &res {
                if e.contains("interner Fehler") {
                    panics
                        .entry(c.id.to_string())
                        .or_insert(format!("seed {seed}: {pv}"));
                }
            }
            // Invarianten
            for (i, n) in s.map.nodes.iter().enumerate() {
                if !n.alive {
                    continue;
                }
                for &ch in &n.children {
                    assert_eq!(s.map.nodes[ch].parent, Some(i), "{} {pv}", c.id);
                    assert!(s.map.nodes[ch].alive, "{}", c.id);
                }
            }
            for a in &s.map.arrows {
                assert!(
                    a.from < s.map.nodes.len() && a.to < s.map.nodes.len(),
                    "{}",
                    c.id
                );
            }
            let txt = mindfrei_core::mm::write(&s.map);
            let back = mindfrei_core::mm::parse(&txt);
            assert!(back.is_ok(), "{} {pv}: {:?}", c.id, back.err());
        }
    }
    let _ = std::fs::remove_dir_all(data);
    assert!(panics.is_empty(), "{panics:#?}");
}

#[test]
fn page_roundtrip() {
    let weird = [
        "a|b;c=d,e:f%g%7C",
        "%25%3A",
        "\"<&>'",
        "x\ty",
        "",
        "{seite}/{seiten}",
        "ä€😀",
    ];
    for w in weird {
        let mut s = Session::default();
        s.execute(
            "style.paper",
            json!({"paper": "A3", "header": [w, w, w], "titleBlock": {"preset": "technical"}}),
        )
        .unwrap();
        s.execute(
            "style.paper",
            json!({"titleBlock": {"set": {"index": 1, "label": w, "value": w}, "add": [w, w]}}),
        )
        .unwrap();
        s.execute("style.set", json!({"layout": "tree"})).unwrap();
        let back = mindfrei_core::mm::parse(&mindfrei_core::mm::write(&s.map)).unwrap();
        let a = mindfrei_core::page::PageSetup::decode(s.map.style.page.as_deref().unwrap());
        let b = mindfrei_core::page::PageSetup::decode(back.style.page.as_deref().unwrap_or(""));
        assert_eq!(format!("{a:?}"), format!("{b:?}"), "{w}");
        assert_eq!(s.map.style, back.style, "{w}");
    }
}
