//! Anordnungen in der Oberfläche: Wechsel, Export und Zeichnung der Umrandungen.

use super::headless::app;
use super::*;

fn sample() -> Map {
    let mut m = Map::new("Mitte");
    for i in 0..5 {
        let b = m.add_child(m.root, &format!("Hauptast {i}"));
        for j in 0..i {
            m.add_child(b, &format!("Punkt {i}.{j}"));
        }
    }
    m.nodes[2].boundary = Some("#3366ff".into());
    m
}

/// Der Export hängt nicht davon ab, welche Anordnung vorher gezeigt wurde (Blasen sind größer).
#[test]
fn export_after_switching_equals_fresh_export() {
    let mut used = app(sample());
    used.s.map.style.layout = LayoutKind::Mindmap;
    used.svg_string(false).unwrap();
    for kind in LayoutKind::ALL {
        used.s.map.style.layout = kind;
        let mut fresh = app(sample());
        fresh.s.map.style.layout = kind;
        assert!(used.svg_string(false) == fresh.svg_string(false), "{kind:?}");
    }
}

/// Wechsel über das Menüband hebt die freie Lage auf; dieselbe Anordnung noch einmal nicht.
#[test]
fn ribbon_switch_drops_free_positions() {
    let mut app = app(sample());
    app.s.map.nodes[3].offset = Some((50.0, 60.0));
    app.set_layout(app.s.map.style.layout);
    assert!(app.s.map.nodes[3].offset.is_some());
    app.set_layout(LayoutKind::Fishbone);
    assert!(app.s.map.nodes[3].offset.is_none());
    app.run("direction.down");
    assert_eq!(app.s.map.style.layout, LayoutKind::FishboneTop);
}
