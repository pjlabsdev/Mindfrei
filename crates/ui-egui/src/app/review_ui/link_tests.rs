use super::tests::{frame, sample};
use super::*;

/// Verbindungen, wie die Arbeitsfläche sie im nächsten Bild zeichnet: Punkt und ob die Linie fest ist.
fn links(a: &mut Mindfrei) -> Vec<(NodeId, bool)> {
    let ctx = a.ctx.clone().unwrap();
    let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1360.0, 850.0))), time: Some(ctx.input(|i| i.time) + 0.3), ..Default::default() };
    let mut seen = Vec::new();
    let mut out = ctx.run_ui(raw, |ui| {
        a.comments_panel(ui);
        seen = a.review.links.iter().map(|l| (l.id, l.strong)).collect();
        a.review.links.clear();
    });
    out.textures_delta.clear();
    seen
}

fn commented() -> (Mindfrei, NodeId, NodeId) {
    let (mut app, a, b) = sample();
    for (id, t) in [(a, "eins"), (b, "zwei")] {
        app.exec("node.comment", json!({"id": id, "text": t}));
    }
    app.s.sel = app.s.map.root;
    app.run("view.comments");
    frame(&mut app, vec![]);
    (app, a, b)
}

#[test]
fn every_open_comment_is_tied_to_its_topic() {
    let (mut app, a, b) = commented();
    assert_eq!(links(&mut app), [(a, false), (b, false)]);
    // der gewählte Thread hat die feste Linie
    app.open_thread(b, 0);
    assert_eq!(links(&mut app), [(a, false), (b, true)]);
    // aufgelöst und nicht gewählt: keine Linie mehr
    app.run("comment.resolve");
    app.s.sel = app.s.map.root;
    assert_eq!(links(&mut app), [(a, false)]);
}

#[test]
fn selecting_or_pointing_at_a_topic_finds_its_comment() {
    let (mut app, a, b) = commented();
    app.s.sel = b;
    assert_eq!(links(&mut app), [(a, false), (b, true)]);
    assert_eq!(app.review.comment, Some((b, 0)));
    app.review.over = Some(a);
    assert_eq!(links(&mut app), [(a, true), (b, true)]);
}

#[test]
fn a_folded_topic_is_represented_by_the_one_above() {
    let (mut app, a, b) = commented();
    let area = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));
    let at = Rect::from_min_size(pos2(100.0, 100.0), vec2(80.0, 30.0));
    let link = |strong| links::Link { id: b, from: pos2(820.0, 300.0), color: Color32::RED, strong };
    app.review.links = vec![link(false)];
    assert_eq!(app.comment_wires(area, false, |i| (i == a).then_some(at)).len(), 1);
    // nirgends zu sehen (Fokus auf einen anderen Zweig): keine Linie
    app.review.links = vec![link(true)];
    assert!(app.comment_wires(area, false, |_| None).is_empty());
    // aus dem Fenster gerollt: nur die feste Linie zeigt noch hin
    app.review.links = vec![link(false), link(true)];
    assert_eq!(app.comment_wires(area, false, |_| Some(at.translate(vec2(-900.0, 0.0)))).len(), 1);
}

/// Ein Klick im selben Bild beginnt eine andere Mindmap: Die Karten zeigen auf Punkte, die es nicht mehr gibt.
#[test]
fn cards_of_a_map_that_is_gone_have_no_line() {
    let (mut app, _, b) = commented();
    app.review.links = vec![links::Link { id: b, from: pos2(820.0, 300.0), color: Color32::RED, strong: true }];
    app.s = Session::new(Map::new("Neu"));
    let area = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));
    assert!(app.comment_wires(area, false, |_| Some(area)).is_empty());
}

/// Die gezeichnete Linie reicht wirklich vom Punkt bis in den Kommentarbereich.
#[test]
fn the_line_is_painted() {
    let (mut app, _, b) = commented();
    app.open_thread(b, 0);
    frame(&mut app, vec![]);
    let ctx = app.ctx.clone().unwrap();
    let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1360.0, 850.0))), time: Some(ctx.input(|i| i.time) + 1.0), ..Default::default() };
    let mut out = ctx.run_ui(raw, |ui| app.frame_ui(ui));
    out.textures_delta.clear();
    let edge = app.canvas_rect.unwrap().right();
    let mut clips: Vec<Rect> = out.shapes.iter().filter(|s| matches!(&s.shape, egui::Shape::Path(p) if p.points.len() == 3 && p.points[0].x < edge && p.points[2].x > edge)).map(|s| s.clip_rect).collect();
    clips.sort_by(|a, b| a.left().total_cmp(&b.left()));
    assert_eq!(clips.len(), 2, "ein Stück auf der Arbeitsfläche, eines bis zur Karte");
    assert!(clips[1].left() >= edge && clips[1].width() > 5.0);
}
