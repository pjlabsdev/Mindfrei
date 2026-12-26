//! Die Vorschau zeigt sich an der Map und verschwindet spurlos.

use super::*;
use crate::app::buttons::Probe;

fn hover(p: &mut Probe, text: &str) {
    let texts = p.frames(vec![], 2).1;
    let at = texts.iter().rev().find(|(_, t)| t == text).unwrap_or_else(|| panic!("„{text}“ fehlt")).0.center();
    p.frames(vec![egui::Event::PointerMoved(at)], 4);
}

fn seen(p: &Probe) -> Map {
    p.app.layout_cache.as_ref().unwrap().map.clone()
}

#[test]
fn a_design_shows_before_the_click() {
    let mut p = Probe::new(2);
    let view = (p.app.pan, p.app.zoom);
    let texts = p.frames(vec![], 1).1;
    let name = crate::theme::designs().into_iter().map(|d| d.name.to_string()).find(|n| texts.iter().any(|(_, t)| t == n) && p.app.current_design().as_deref() != Some(n)).unwrap_or_else(|| panic!("kein Design: {texts:?}"));
    let (before, steps) = (p.app.s.map.clone(), p.app.s.undo.len());
    hover(&mut p, &name);
    assert_ne!(seen(&p).style, before.style, "die Arbeitsfläche zeigt das Design");
    assert!(p.app.s.map == before && p.app.s.undo.len() == steps && !p.app.s.dirty, "die Map selbst bleibt");
    p.frames(vec![egui::Event::PointerGone], 3);
    assert!(seen(&p).style == before.style && (p.app.pan, p.app.zoom) == view);
    // ausgeschaltet
    p.app.beh.live_preview = false;
    hover(&mut p, &name);
    assert_eq!(seen(&p).style, before.style);
    // der Klick ergibt dasselbe wie die Vorschau
    p.app.beh.live_preview = true;
    hover(&mut p, &name);
    let shown = seen(&p).style;
    let at = p.frames(vec![], 1).1.iter().rev().find(|(_, t)| *t == name).unwrap().0.center();
    p.click(at);
    p.frames(vec![], 2);
    assert_eq!((p.app.s.map.style.clone(), p.app.s.undo.len()), (shown, steps + 1));
}

#[test]
fn colours_and_fonts_go_to_the_selected_topics() {
    let mut p = Probe::new(0);
    let id = p.app.s.sel;
    let before = p.app.s.map.clone();
    for (cmd, params) in [("node.font", json!({"family": "Carlito"})), ("node.fill", json!({"color": "#ff0000"})), ("format.style", json!({"style": "heading"}))] {
        for _ in 0..4 {
            p.app.offer_sel(cmd, params.clone());
            p.frame(vec![]);
        }
        let now = seen(&p);
        if cmd != "format.style" {
            assert_ne!(now.nodes[id], before.nodes[id], "{cmd}");
        }
        assert!(p.app.s.map == before);
    }
    p.frames(vec![], 2);
    assert_eq!(seen(&p).nodes[id], before.nodes[id]);
    // beim Schreiben keine Vorschau: Der Text gehört noch nicht zur Map
    p.app.start_edit(id, false, None);
    p.app.offer_sel("node.fill", json!({"color": "#ff0000"}));
    assert!(p.app.glimpse.offer.is_none());
}
