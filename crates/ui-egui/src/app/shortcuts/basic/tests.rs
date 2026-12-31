use super::*;
use crate::app::{buttons::Probe, surfaces::start};

fn cmd(extra: Modifiers) -> Modifiers {
    // so meldet es das Fenster: Strg ist unter Windows und Linux zugleich „command“
    Modifiers { ctrl: !MAC || extra.ctrl, mac_cmd: MAC, command: true, ..extra }
}

fn press(p: &mut Probe, m: Modifiers, key: Key) {
    p.frames(vec![egui::Event::ModifiersChanged(m), egui::Event::Key { key, physical_key: Some(key), pressed: true, repeat: false, modifiers: m }], 1);
    p.frames(vec![egui::Event::ModifiersChanged(Modifiers::NONE)], 2);
}

/// Mitte › Eins, Zwei
fn sample() -> (Probe, [NodeId; 2]) {
    let mut p = start(|p| {
        let mut m = Map::new("Mitte");
        for t in ["Eins", "Zwei"] {
            m.add_child(m.root, t);
        }
        p.app.s = Session::new(m);
        p.frames(vec![], 4);
    });
    let c = p.app.s.map.nodes[p.app.s.map.root].children.clone();
    p.app.pick_topic(c[0]);
    p.frames(vec![], 2);
    (p, [c[0], c[1]])
}

#[test]
fn format_travels_with_the_keys_of_word() {
    let (mut p, [one, two]) = sample();
    p.app.run("node.bold");
    let keys = if MAC { cmd(Modifiers::SHIFT) } else { cmd(Modifiers::ALT) };
    press(&mut p, keys, Key::C);
    p.app.pick_topic(two);
    press(&mut p, keys, Key::V);
    assert_eq!(p.app.s.map.nodes[two].bold, p.app.s.map.nodes[one].bold);
    assert!(p.app.edit.is_none() && !p.app.tools.open());
}

#[test]
fn zero_means_full_size() {
    let (mut p, _) = sample();
    p.app.zoom = 0.5;
    press(&mut p, cmd(Modifiers::NONE), Key::Num0);
    p.frames(vec![], 20);
    assert!((p.app.zoom - 1.0).abs() < 0.01, "{}", p.app.zoom);
    p.app.zoom = 3.0;
    press(&mut p, cmd(Modifiers::ALT), Key::Num0);
    p.frames(vec![], 20);
    assert!(p.app.zoom < 2.9 && p.app.edit.is_none(), "{}", p.app.zoom);
}

#[test]
fn page_keys_move_by_a_screen() {
    let (mut p, _) = sample();
    let (was, h) = (p.app.pan.y, p.app.canvas_rect.unwrap().height());
    press(&mut p, Modifiers::NONE, Key::PageDown);
    p.frames(vec![], 30);
    assert!((was - p.app.pan.y - 0.9 * h).abs() < 1.0);
    press(&mut p, Modifiers::NONE, Key::PageUp);
    p.frames(vec![], 30);
    assert!((was - p.app.pan.y).abs() < 1.0);
}

#[test]
fn f6_visits_every_region_and_comes_back() {
    let (mut p, _) = sample();
    let mut seen = Vec::new();
    for _ in 0..REGIONS.len() {
        press(&mut p, Modifiers::NONE, Key::F6);
        let work = p.app.dev.center.unwrap();
        let at = p.ctx.memory(|m| m.focused()).and_then(|id| p.ctx.viewport(|v| v.prev_pass.widgets.get(id).map(|w| region(w.interact_rect, work))));
        seen.push(at.unwrap_or(Region::Work));
        // wie nach dem Tabulator ist zu sehen, wo man steht
        let ring = p.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Rect(r) if r.stroke.width == 2.0 && r.fill == Color32::TRANSPARENT && r.corner_radius == 5.into()));
        assert_eq!(ring, at.is_some() && !p.ctx.text_edit_focused(), "{seen:?}");
        if seen.last() == Some(&Region::Work) {
            break;
        }
    }
    assert!(seen.contains(&Region::Above) && seen.contains(&Region::Below) && seen.last() == Some(&Region::Work), "{seen:?}");
    let last = seen[seen.len() - 2];
    press(&mut p, Modifiers::SHIFT, Key::F6);
    let work = p.app.dev.center.unwrap();
    let id = p.ctx.memory(|m| m.focused()).unwrap();
    assert_eq!(p.ctx.viewport(|v| region(v.prev_pass.widgets.get(id).unwrap().interact_rect, work)), last);
}

#[test]
fn escape_keeps_what_was_written() {
    let (mut p, [one, _]) = sample();
    press(&mut p, Modifiers::NONE, Key::F2);
    p.frames(vec![egui::Event::Text(" neu".into())], 2);
    press(&mut p, Modifiers::NONE, Key::Escape);
    assert!(p.app.edit.is_none() && p.app.s.sel == one);
    assert_eq!(p.app.s.map.nodes[one].text, "Eins neu");
    press(&mut p, cmd(Modifiers::NONE), Key::Z);
    assert_eq!(p.app.s.map.nodes[one].text, "Eins");
    // ein neuer Punkt ohne Text verschwindet dagegen wieder
    let n = p.app.s.map.preorder().len();
    press(&mut p, Modifiers::NONE, Key::Tab);
    assert_eq!(p.app.s.map.preorder().len(), n + 1);
    press(&mut p, Modifiers::NONE, Key::Escape);
    assert_eq!(p.app.s.map.preorder().len(), n);
}

#[test]
fn raised_and_lowered_text() {
    let (mut p, [one, _]) = sample();
    p.app.s.map.nodes[one].text = "m2".into();
    let was = p.app.s.map.nodes[one].clone();
    press(&mut p, cmd(Modifiers::SHIFT), Key::Plus);
    assert_ne!(p.app.s.map.nodes[one], was);
    let raised = p.app.s.map.nodes[one].clone();
    press(&mut p, cmd(Modifiers::SHIFT), Key::Minus);
    assert_ne!(p.app.s.map.nodes[one], raised);
}

#[test]
fn macros_open_with_alt_f8() {
    let (mut p, _) = sample();
    press(&mut p, Modifiers::ALT, Key::F8);
    assert!(p.app.macros.is_open());
}
