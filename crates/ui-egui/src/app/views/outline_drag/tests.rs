use super::*;
use crate::app::headless::app;

struct Rig {
    a: Mindfrei,
    t: f64,
}

impl Rig {
    /// A (A1, A2), B (B1), C
    fn new() -> (Rig, [NodeId; 6]) {
        let mut m = Map::new("Mitte");
        let [a, b, c] = ["A", "B", "C"].map(|t| m.add_child(m.root, t));
        let ids = [a, b, c, m.add_child(a, "A1"), m.add_child(a, "A2"), m.add_child(b, "B1")];
        let mut a = app(m);
        (a.view, a.mini_toolbar, a.show_panel) = (View::Outline, false, false);
        let mut r = Rig { a, t: 0.0 };
        r.frame(vec![]);
        r.frame(vec![]);
        (r, ids)
    }

    /// Ein Bild; liefert die gezeichneten Texte mit ihrem Platz.
    fn frame(&mut self, events: Vec<egui::Event>) -> Vec<(String, Rect)> {
        self.t += 0.5;
        let ctx = self.a.ctx.clone().unwrap();
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1500.0, 900.0))), time: Some(self.t), events, ..Default::default() };
        let a = &mut self.a;
        let mut out = ctx.run_ui(input, |ui| a.frame_ui(ui));
        out.textures_delta.clear();
        fn texts(s: &egui::Shape, out: &mut Vec<(String, Rect)>) {
            match s {
                egui::Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)),
                egui::Shape::Text(t) => out.push((t.galley.text().into(), t.visual_bounding_rect())),
                _ => {}
            }
        }
        let mut v = Vec::new();
        out.shapes.iter().for_each(|s| texts(&s.shape, &mut v));
        v
    }

    fn row(&mut self, t: &str) -> Rect {
        self.frame(vec![]);
        self.frame(vec![]).into_iter().rev().find(|x| x.0 == t).unwrap_or_else(|| panic!("Zeile {t}")).1
    }

    fn button(&mut self, pos: Pos2, pressed: bool) {
        self.frame(vec![egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
    }

    /// Zeile `t` anfassen und nach `to` führen, ohne loszulassen.
    fn lift(&mut self, t: &str, to: Pos2) {
        let at = self.row(t).center();
        self.frame(vec![egui::Event::PointerMoved(at)]);
        self.button(at, true);
        for k in 1..=4 {
            self.frame(vec![egui::Event::PointerMoved(at + (to - at) * (k as f32 / 4.0))]);
        }
        self.frame(vec![]);
    }

    fn drag(&mut self, t: &str, to: Pos2) {
        self.lift(t, to);
        self.button(to, false);
        self.frame(vec![]);
    }

    fn kids(&self, id: NodeId) -> String {
        self.a.s.map.nodes[id].children.iter().map(|&c| self.a.s.map.nodes[c].text.as_str()).collect::<Vec<_>>().join(" ")
    }
}

/// Zwischen zwei Zeilen: dort einreihen. Mitten auf eine: als Unterpunkt. Je ein Schritt.
#[test]
fn a_row_goes_where_the_line_is() {
    let (mut r, [a, b, ..]) = Rig::new();
    let root = r.a.s.map.root;
    let steps = r.a.s.undo.len();
    let to = r.row("A").center_top() - vec2(0.0, 3.0);
    r.drag("C", to);
    assert_eq!(r.kids(root), "C A B");
    assert_eq!(r.a.s.undo.len(), steps + 1);
    let to = r.row("B").center();
    r.drag("A2", to);
    assert_eq!((r.kids(a), r.kids(b)), ("A1".into(), "B1 A2".into()));
    r.a.run("edit.undo");
    r.a.run("edit.undo");
    assert_eq!((r.kids(root), r.kids(a)), ("A B C".into(), "A1 A2".into()));
}

/// Mehrere ausgewählte Zeilen bleiben beisammen und in ihrer Reihenfolge, ein Schritt.
#[test]
fn selected_rows_move_together() {
    let (mut r, [_, b, c, a1, _, _]) = Rig::new();
    let root = r.a.s.map.root;
    r.a.s.sel = c;
    r.a.multi = [a1].into();
    let steps = r.a.s.undo.len();
    let to = r.row("B1").center_top() - vec2(0.0, 2.0);
    r.drag("C", to);
    assert_eq!((r.kids(b), r.kids(root)), ("A1 C B1".into(), "A B".into()));
    assert_eq!(r.a.s.undo.len(), steps + 1);
    assert!(r.a.targets().len() == 2);
}

/// Esc und ein Ziel im eigenen Ast ändern nichts, ebenso der alte Platz.
#[test]
fn nothing_happens_without_a_new_place() {
    let (mut r, [a, ..]) = Rig::new();
    let steps = r.a.s.undo.len();
    let to = r.row("A1").center();
    r.drag("A", to);
    let to = r.row("B").center_top() - vec2(0.0, 2.0);
    r.drag("A", to);
    let to = r.row("C").center();
    r.lift("A2", to);
    assert!(r.a.outline_drag.is_some());
    r.frame(vec![egui::Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
    assert!(r.a.outline_drag.is_none());
    r.button(to, false);
    r.frame(vec![]);
    assert_eq!((r.kids(a), r.a.s.undo.len()), ("A1 A2".into(), steps));
    // das zentrale Thema bleibt oben
    let to = r.row("C").center();
    r.drag("Mitte", to);
    assert_eq!(r.a.s.undo.len(), steps);
}

/// Unter dem letzten Unterpunkt: weiter links gehört die Zeile zur höheren Ebene.
#[test]
fn the_pointer_picks_the_level_below_a_branch() {
    let (mut r, [_, b, ..]) = Rig::new();
    let root = r.a.s.map.root;
    let last = r.row("B1");
    r.drag("A2", last.center_bottom() + vec2(0.0, 2.0));
    assert_eq!(r.kids(b), "B1 A2");
    r.a.run("edit.undo");
    let last = r.row("B1");
    r.drag("A2", last.left_bottom() + vec2(-45.0, 2.0));
    assert_eq!((r.kids(b), r.kids(root)), ("B1".into(), "A B A2 C".into()));
}
