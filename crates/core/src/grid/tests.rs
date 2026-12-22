use super::*;
use crate::engine::Session;
use crate::model::MapStyle;
use serde_json::json;

fn on_grid(v: f32, step: f32) -> bool {
    (v / step - (v / step).round()).abs() < 0.01
}

#[test]
fn setup_survives_encoding() {
    let g = GridSetup { kind: GridKind::Crosses, step_mm: 7.5, major: 4, color: Some("#3366cc".into()), strength: 40, snap: true, anchor: Anchor::Center, print: true };
    let st = MapStyle { grid_setup: g.clone(), grid: false, ..Default::default() };
    let back = MapStyle::decode(&st.encode());
    assert_eq!(back.grid_setup, g);
    assert!(!back.grid);
    // Standard steht nicht in der Datei, Unsinn fällt auf den Standard zurück
    assert!(!MapStyle::default().encode().contains("gridSetup"));
    assert_eq!(GridSetup::decode("x:nan:-3:rot:zzz"), GridSetup::default());
    assert_eq!(GridSetup::decode("lines:0").step_mm, STEP_MM.0);
}

#[test]
fn snapping_uses_the_chosen_anchor() {
    let r = Rect { x: 13.0, y: -4.0, w: 50.0, h: 20.0 };
    for anchor in [Anchor::Corner, Anchor::Center] {
        let g = GridSetup { anchor, ..Default::default() };
        let d = g.snap_delta(&r, (33.0, 51.0));
        let (x, y) = g.anchor_of(&shifted(r, d));
        assert!(on_grid(x, g.step()) && on_grid(y, g.step()));
        assert!((d.0 - 33.0).abs() <= g.step() / 2.0 + 0.01 && (d.1 - 51.0).abs() <= g.step() / 2.0 + 0.01);
    }
}

/// Mitte mit zwei Ästen, der erste mit Unterpunkt; Lage von Hand.
fn sample() -> (Map, Vec<Spot>) {
    let mut m = Map::new("Mitte");
    let a = m.add_child(m.root, "A");
    let a1 = m.add_child(a, "A1");
    let b = m.add_child(m.root, "B");
    let spot = |id, x, y| Spot { id, rect: Rect { x, y, w: 60.0, h: 20.0 }, callout: None };
    let spots = vec![spot(m.root, -30.0, -10.0), spot(a, 101.0, -17.0), spot(a1, 207.0, -17.0), spot(b, 101.0, 11.0)];
    (m, spots)
}

/// Lage nach dem Ausrichten: Verschiebungen der Eltern gelten auch für die Kinder.
fn placed(m: &Map, s: &Spot) -> Rect {
    let (mut d, mut at) = ((0.0, 0.0), Some(s.id));
    while let Some(i) = at {
        let o = m.nodes[i].offset.unwrap_or_default();
        d = (d.0 + o.0, d.1 + o.1);
        at = m.nodes[i].parent;
    }
    shifted(s.rect, d)
}

#[test]
fn aligning_the_map_keeps_topics_apart() {
    for step_mm in [2.0, 5.0, 10.0, 20.0] {
        let (mut m, spots) = sample();
        let g = GridSetup { step_mm, ..Default::default() };
        assert!(align(&mut m, &g, &spots, None) > 0);
        let rs: Vec<Rect> = spots.iter().map(|s| placed(&m, s)).collect();
        for (i, r) in rs.iter().enumerate().skip(1) {
            assert!(on_grid(r.x, g.step()) && on_grid(r.y, g.step()), "{step_mm} mm: {r:?}");
            assert!(rs[..i].iter().all(|o| !near_each(r, o, 0.0)), "{step_mm} mm: {rs:?}");
        }
        assert!(m.nodes[m.root].offset.is_none());
        // zweiter Lauf auf der neuen Lage ändert nichts
        let now: Vec<Spot> = spots.iter().map(|s| Spot { rect: placed(&m, s), ..*s }).collect();
        assert_eq!(align(&mut m, &g, &now, None), 0);
    }
}

#[test]
fn a_selected_branch_moves_as_a_whole() {
    let (mut m, spots) = sample();
    let (a, a1, b) = (spots[1].id, spots[2].id, spots[3].id);
    assert_eq!(align(&mut m, &GridSetup::default(), &spots, Some(&[a])), 1);
    assert!(m.nodes[a].offset.is_some() && m.nodes[a1].offset.is_none() && m.nodes[b].offset.is_none());
    // gesperrte Punkte bleiben, wo sie sind
    let (mut m, spots) = sample();
    m.nodes[a].set_prop(crate::model::P_LOCKED, Some("true"));
    assert!(m.nodes[a].locked());
    assert_eq!(align(&mut m, &GridSetup::default(), &spots, Some(&[a])), 0);
}

#[test]
fn grid_commands() {
    let mut s = Session::default();
    s.execute("grid.set", json!({"preset": "millimeter", "snap": true, "color": "#ff0000"})).unwrap();
    let v = s.execute("inspect.grid", json!({})).unwrap();
    assert_eq!((v["kind"].as_str(), v["step"].as_f64(), v["major"].as_u64(), v["snap"].as_bool()), (Some("lines"), Some(1.0), Some(10), Some(true)));
    s.execute("grid.set", json!({"step": 9999, "color": null})).unwrap();
    assert_eq!(s.map.style.grid_setup.step_mm, STEP_MM.1);
    assert_eq!(s.map.style.grid_setup.color, None);
    assert!(s.execute("grid.set", json!({"kind": "kreise"})).is_err());
    assert!(s.execute("grid.set", json!({"color": "none"})).is_err());
    s.execute("grid.set", json!({"reset": true})).unwrap();
    assert_eq!(s.map.style.grid_setup, GridSetup::default());
    s.execute("edit.undo", json!({})).unwrap();
    assert_eq!(s.map.style.grid_setup.step_mm, STEP_MM.1);
    assert!(s.execute("grid.align", json!({})).is_err(), "zentrales Thema");
}

/// Ein freies Thema trägt seine Lage selbst: am Raster ausgerichtet ändert sich diese.
#[test]
fn free_topics_align_by_their_own_place() {
    let (mut m, spots) = sample();
    let id = spots.iter().find(|s| s.id != m.root).unwrap().id;
    m.nodes[id].free = Some((3.0, 4.0));
    m.nodes[id].offset = None;
    align(&mut m, &GridSetup::default(), &spots, None);
    assert!(m.nodes[id].offset.is_none());
    assert_ne!(m.nodes[id].free, Some((3.0, 4.0)));
}
