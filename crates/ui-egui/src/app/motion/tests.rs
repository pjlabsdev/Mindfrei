use crate::app::headless::app;
use crate::app::*;

/// App mit Bewegungen; jedes Bild rückt die Uhr um `step` Sekunden vor.
struct Film {
    a: Mindfrei,
    time: f64,
}

impl Film {
    fn new(map: Map) -> Self {
        let mut a = app(map);
        a.animations = true;
        a.mini_toolbar = false;
        let mut f = Film { a, time: 0.0 };
        for _ in 0..6 {
            f.frame(0.3);
        }
        f
    }

    fn frame(&mut self, step: f64) {
        self.time += step;
        let ctx = self.a.ctx.clone().unwrap_or_default();
        let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1400.0, 900.0))), time: Some(self.time), ..Default::default() };
        let mut out = ctx.run_ui(raw, |ui| self.a.frame_ui(ui));
        out.textures_delta.clear();
    }

    /// Mitte eines Punkts, wie er gerade zu sehen ist.
    fn seen(&mut self, id: NodeId) -> (f32, f32) {
        let ctx = self.a.ctx.clone().unwrap_or_default();
        let last = self.a.last_layout.clone().expect("gezeichnet");
        let now = self.a.flow(&ctx, &last).map_or(last, |f| f.layout);
        now.get(id).map(|p| p.rect.center()).expect("sichtbar")
    }
}

fn small() -> (Map, NodeId, NodeId) {
    let mut m = Map::new("Mitte");
    let a = m.add_child(m.root, "A");
    for i in 0..4 {
        m.add_child(a, &format!("Unterpunkt {i}"));
    }
    let b = m.add_child(m.root, "B");
    m.add_child(b, "Ende");
    (m, a, b)
}

#[test]
fn topics_glide_and_arrive_exactly() {
    let (m, a, _) = small();
    let mut f = Film::new(m);
    let kid = f.a.s.map.nodes[a].children[0];
    let from = f.seen(kid);
    for _ in 0..3 {
        f.a.exec("node.addChild", json!({"parent": a, "text": "Neu"}));
    }
    f.frame(0.02);
    let goal = f.a.last_layout.as_ref().and_then(|l| l.get(kid)).map(|p| p.rect.center()).expect("da");
    let mid = f.seen(kid);
    assert!((goal.1 - from.1).abs() > 5.0, "die Anordnung macht Platz");
    assert!((mid.1 - from.1).abs() < (goal.1 - from.1).abs() && mid.1 != goal.1, "unterwegs: {from:?} {mid:?} {goal:?}");
    assert_eq!(f.a.flow.fresh.len(), 3);
    f.frame(0.1);
    f.frame(0.3);
    assert_eq!(f.seen(kid), goal);
    assert!(f.a.flow.fresh.is_empty() && f.a.flow.gone.is_none());
}

#[test]
fn folded_topics_leave_and_the_rest_follows() {
    let (m, a, _) = small();
    let mut f = Film::new(m);
    f.a.toggle_fold(a);
    f.frame(0.02);
    assert_eq!(f.a.flow.gone.as_ref().map(|g| g.ids.len()), Some(4), "die Unterpunkte blenden aus");
    f.frame(0.3);
    assert!(f.a.flow.gone.is_none());
    // rückgängig, umhängen und löschen mitten in einer Bewegung
    let id = f.a.s.map.nodes[a].children[1];
    f.a.toggle_fold(a);
    f.frame(0.02);
    f.a.exec("node.delete", json!({"id": id}));
    f.frame(0.02);
    f.a.run("edit.undo");
    f.frame(0.02);
    f.a.run("edit.undo");
    f.frame(0.02);
    f.frame(0.4);
    assert!(f.a.flow.gone.is_none() && f.a.flow.fresh.is_empty());
}

#[test]
fn another_page_or_map_does_not_mix_topics() {
    let (m, _, _) = small();
    let mut f = Film::new(m);
    f.a.run_page("page.add", json!({}));
    f.frame(0.02);
    assert!(f.a.flow.fresh.is_empty() && f.a.flow.gone.is_none());
    f.a.run_page("page.switch", json!({"index": 0}));
    f.frame(0.02);
    assert!(f.a.flow.fresh.is_empty() && f.a.flow.gone.is_none());
}

#[test]
fn view_travels_to_its_goal_and_yields_to_the_hand() {
    let (m, _, _) = small();
    let mut f = Film::new(m);
    let before = f.a.zoom;
    f.a.run("view.zoomIn");
    let goal = f.a.zoom;
    assert!(goal > before);
    f.frame(0.02);
    assert_eq!(f.a.zoom, goal, "außerhalb des Bilds gilt das Ziel");
    // eine zweite Stufe zählt vom Ziel aus, nicht vom Zwischenstand
    f.a.run("view.zoomIn");
    let second = f.a.zoom;
    assert!((second - goal - 0.1).abs() < 1e-4, "{goal} → {second}");
    f.frame(0.02);
    f.frame(0.5);
    assert_eq!(f.a.zoom, second);
}

/// Zoomstufen behalten, was in der Mitte des Fensters steht, auch in einer verschobenen Ansicht.
#[test]
fn zoom_steps_keep_the_middle_of_the_window() {
    let (m, _, _) = small();
    let mut a = app(m);
    a.zoom = 1.0;
    a.pan = vec2(-900.0, 300.0);
    let middle = |a: &Mindfrei| -a.pan / a.zoom;
    let was = middle(&a);
    for step in ["view.zoomIn", "view.zoomIn", "view.zoomOut"] {
        a.run(step);
        assert!((middle(&a) - was).length() < 0.01, "{step}: {:?} statt {was:?}", middle(&a));
    }
    a.step_view_zoom(true);
    a.set_view_zoom(0.4);
    assert!((middle(&a) - was).length() < 0.01);
}

#[test]
fn without_animations_everything_is_in_place_at_once() {
    let (m, a, _) = small();
    let mut f = Film::new(m);
    f.a.animations = false;
    f.frame(0.02);
    let kid = f.a.s.map.nodes[a].children[3];
    f.a.exec("node.addChild", json!({"parent": a, "text": "Neu"}));
    f.a.run("view.zoomIn");
    f.a.show_panel = !f.a.show_panel;
    f.frame(0.02);
    let goal = f.a.last_layout.as_ref().and_then(|l| l.get(kid)).map(|p| p.rect.center()).expect("da");
    assert_eq!(f.seen(kid), goal);
    assert_eq!(super::progress(&f.a.ctx.clone().unwrap_or_default(), f.time, 1.0), 1.0);
}

/// Dialoge blenden nach dem Schließen aus und lassen danach nichts zurück.
#[test]
fn closed_dialogs_fade_and_are_forgotten() {
    let (m, _, _) = small();
    let mut f = Film::new(m);
    f.a.run("dialog.zoom");
    f.frame(0.02);
    f.frame(0.3);
    f.a.details = None;
    f.frame(0.02);
    let ctx = f.a.ctx.clone().unwrap_or_default();
    assert_eq!(crate::app::dialog::fading(&ctx), 1);
    f.frame(0.05);
    f.frame(0.2);
    assert_eq!(crate::app::dialog::fading(&ctx), 0);
}
