//! Zeitbalken ziehen: Rechenregeln und echte Mausbedienung.

use super::super::super::headless::app;
use super::drag::{dragged, Part};
use super::*;
use crate::model::{Map, TASK_END, TASK_START};

#[test]
fn drag_rules() {
    let (s, e) = (Some(10), Some(14));
    assert_eq!(dragged(s, e, Part::Move, 3), (Some(13), Some(17)));
    assert_eq!(dragged(s, e, Part::Start, -2), (Some(8), e));
    assert_eq!(dragged(s, e, Part::Start, 9), (Some(14), e), "Start überholt das Ende nicht");
    assert_eq!(dragged(s, e, Part::End, -9), (s, Some(10)));
    // nur ein Datum: Verschieben ergänzt nichts, ein gezogenes Ende schon
    assert_eq!(dragged(s, None, Part::Move, 1), (Some(11), None));
    assert_eq!(dragged(s, None, Part::End, 4), (s, Some(14)));
    assert_eq!(dragged(None, e, Part::Start, -4), (Some(10), e));
    assert_eq!(dragged(s, None, Part::End, 0), (s, None));
}

struct Rig {
    a: Mindfrei,
    id: NodeId,
    t: f64,
}

impl Rig {
    fn new(start: &str, end: &str) -> Rig {
        let mut map = Map::new("Projekt");
        let id = map.add_child(map.root, "Aufgabe");
        map.nodes[id].set_attr(TASK_START, Some(start));
        map.nodes[id].set_attr(TASK_END, Some(end));
        let mut a = app(map);
        a.view = View::Gantt;
        let mut r = Rig { a, id, t: 0.0 };
        r.frame(vec![]);
        r.frame(vec![]);
        r
    }

    fn frame(&mut self, events: Vec<egui::Event>) {
        self.t += 0.1;
        let ctx = self.a.ctx.clone().unwrap();
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 1000.0))), time: Some(self.t), events, ..Default::default() };
        let a = &mut self.a;
        let mut out = ctx.run_ui(input, |ui| a.frame_ui(ui));
        out.textures_delta.clear();
    }

    /// Fläche eines Griffs aus dem letzten Bild.
    fn zone(&self, part: Part) -> Rect {
        let ctx = self.a.ctx.clone().unwrap();
        let want = egui::Sense::CLICK | egui::Sense::DRAG;
        // nur das Diagramm: Felder daneben können je nach Schrift des Systems gleich hoch sein
        let chart = Rect::from_min_max(pos2(0.0, 200.0), pos2(1300.0, 860.0));
        let bar = ctx.viewport(|v| {
            let mut all: Vec<Rect> = v.prev_pass.widgets.layers().flat_map(|(_, w)| w.iter()).filter(|w| w.sense == want && (16.0..=18.0).contains(&w.rect.height()) && chart.contains_rect(w.rect)).map(|w| w.rect).collect();
            all.sort_by(|a, b| b.width().total_cmp(&a.width()));
            all[0]
        });
        match part {
            Part::Move => bar,
            Part::Start => Rect::from_min_max(bar.min, pos2(bar.left() + 4.0, bar.bottom())),
            Part::End => Rect::from_min_max(pos2(bar.right() - 4.0, bar.top()), bar.max),
        }
    }

    fn button(&mut self, pos: Pos2, pressed: bool) {
        self.frame(vec![egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
    }

    /// Am Griff anfassen und um `days` Tage ziehen, noch ohne loszulassen.
    fn grab(&mut self, part: Part, days: f32) -> Pos2 {
        let from = self.zone(part).center();
        self.frame(vec![egui::Event::PointerMoved(from)]);
        self.button(from, true);
        let step = vec2(20.0, 0.0) * days.signum();
        self.frame(vec![egui::Event::PointerMoved(from + step)]);
        let w = self.a.gantt_drag.expect("Ziehen hat nicht begonnen").day_w;
        let to = from + vec2(days * w, 0.0);
        self.frame(vec![egui::Event::PointerMoved(to)]);
        to
    }

    fn drag(&mut self, part: Part, days: f32) {
        let to = self.grab(part, days);
        self.button(to, false);
        self.frame(vec![]);
        assert!(self.a.gantt_drag.is_none());
    }

    fn dates(&self) -> (&str, &str) {
        let n = &self.a.s.map.nodes[self.id];
        (n.attr(TASK_START).unwrap_or(""), n.attr(TASK_END).unwrap_or(""))
    }
}

#[test]
fn mouse_moves_and_resizes_bars() {
    let mut r = Rig::new("2026-12-28", "2027-01-05");
    r.drag(Part::Move, 3.0);
    assert_eq!(r.dates(), ("2026-12-31", "2027-01-08"));
    assert_eq!(r.a.s.sel, r.id, "gezogene Aufgabe ist ausgewählt");
    r.drag(Part::End, 2.0);
    assert_eq!(r.dates(), ("2026-12-31", "2027-01-10"));
    r.drag(Part::Start, 4.0);
    assert_eq!(r.dates(), ("2027-01-04", "2027-01-10"));
    // ein Zug ist ein Schritt im Verlauf
    assert_eq!(r.a.s.undo.len(), 3);
    r.a.run("edit.undo");
    assert_eq!(r.dates(), ("2026-12-31", "2027-01-10"));
}

#[test]
fn escape_and_click_change_nothing() {
    let mut r = Rig::new("2026-12-28", "2027-01-05");
    let to = r.grab(Part::Move, 5.0);
    r.frame(vec![egui::Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
    r.button(to, false);
    r.frame(vec![]);
    assert_eq!(r.dates(), ("2026-12-28", "2027-01-05"));
    r.a.s.sel = r.a.s.map.root;
    let at = r.zone(Part::Move).center();
    r.button(at, true);
    r.button(at, false);
    assert_eq!(r.a.s.sel, r.id, "Klick auf den Balken wählt die Aufgabe");
    assert!(r.a.s.undo.is_empty());
}

#[test]
fn one_day_task_can_grow_again() {
    // ein Tag wird als Raute gezeigt; gezogen wird knapp daneben
    let mut r = Rig::new("2026-12-28", "2026-12-28");
    let c = r.zone(Part::Move);
    let from = pos2(c.right() + 4.0, c.center().y);
    r.frame(vec![egui::Event::PointerMoved(from)]);
    r.button(from, true);
    r.frame(vec![egui::Event::PointerMoved(from + vec2(20.0, 0.0))]);
    let w = r.a.gantt_drag.expect("Ziehen hat nicht begonnen").day_w;
    let to = from + vec2(3.0 * w, 0.0);
    r.frame(vec![egui::Event::PointerMoved(to)]);
    r.button(to, false);
    assert_eq!(r.dates(), ("2026-12-28", "2026-12-31"));
}

/// Zwei Aufgaben nacheinander, die erste ist `r.id`.
fn two() -> (Rig, NodeId) {
    let mut r = Rig::new("2027-01-04", "2027-01-08");
    let b = r.a.s.map.add_child(r.a.s.map.root, "Danach");
    r.a.s.map.nodes[b].set_attr(TASK_START, Some("2027-01-06"));
    r.a.s.map.nodes[b].set_attr(TASK_END, Some("2027-01-07"));
    r.frame(vec![]);
    r.frame(vec![]);
    (r, b)
}

#[test]
fn handle_links_tasks_and_followers_move_along() {
    let (mut r, b) = two();
    let bar = r.zone(Part::Move);
    let from = links::handle(bar, false).center();
    let to = from + vec2(-60.0, 30.0);
    r.frame(vec![egui::Event::PointerMoved(from)]);
    r.button(from, true);
    r.frame(vec![egui::Event::PointerMoved(from + vec2(0.0, 12.0))]);
    assert_eq!(r.a.gantt_links.from, Some(r.id));
    r.frame(vec![egui::Event::PointerMoved(to)]);
    r.button(to, false);
    r.frame(vec![]);
    let l = crate::plan::links(&r.a.s.map);
    assert_eq!(l.len(), 1);
    assert_eq!((l[0].from, l[0].to), (r.id, b));
    let start = |r: &Rig| r.a.s.map.nodes[b].attr(TASK_START).unwrap_or("").to_string();
    assert_eq!(start(&r), "2027-01-11");
    // Vorgänger verlängern: der Nachfolger rückt mit, alles in einem Schritt zurücknehmbar
    r.drag(Part::End, 4.0);
    assert_eq!(r.dates(), ("2027-01-04", "2027-01-12"));
    assert_eq!(start(&r), "2027-01-13");
    assert!(r.a.status.contains("nachgerückt"), "{}", r.a.status);
    r.a.run("edit.undo");
    assert_eq!((r.dates().1, start(&r).as_str()), ("2027-01-08", "2027-01-11"));
    // ausgewählte Verknüpfung mit Entf lösen
    r.a.gantt_links.sel = Some((r.id, b));
    r.frame(vec![egui::Event::Key { key: Key::Delete, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
    assert!(crate::plan::links(&r.a.s.map).is_empty());
    assert_eq!(r.a.s.map.count(), 3, "Entf löscht keine Aufgabe");
}

#[test]
fn link_button_takes_next_click() {
    let (mut r, b) = two();
    r.a.s.sel = r.id;
    r.a.gantt_link_toggle();
    r.a.gantt_pick(b, Modifiers::NONE);
    assert_eq!(crate::plan::links(&r.a.s.map).len(), 1);
    assert!(r.a.gantt_links.from.is_none());
    r.a.run("view.ganttCritical");
    r.frame(vec![]);
}

#[test]
fn summary_rows_and_folding() {
    let mut m = Map::new("Projekt");
    let phase = m.add_child(m.root, "Phase");
    let a = m.add_child(phase, "A");
    let b = m.add_child(phase, "B");
    let _leer = m.add_child(m.root, "Ohne Aufgaben");
    for (id, s, e, p) in [(a, "2027-01-04", "2027-01-08", "100"), (b, "2027-01-11", "2027-01-15", "0")] {
        m.nodes[id].set_attr(TASK_START, Some(s));
        m.nodes[id].set_attr(TASK_END, Some(e));
        m.nodes[id].set_attr(crate::model::TASK_PROGRESS, Some(p));
    }
    let get = |closed: &[NodeId]| rows::rows(&m, |i| crate::plan::dates_of(&m.nodes[i]), &closed.iter().copied().collect());
    let r = get(&[]);
    assert_eq!(r.iter().map(|r| r.id).collect::<Vec<_>>(), [phase, a, b]);
    assert!(r[0].summary && r[0].parent && !r[1].summary && !r[1].parent);
    assert_eq!((r[0].start, r[0].end), (r[1].start, r[2].end));
    assert!((r[0].progress - 0.5).abs() < 0.01);
    assert_eq!(get(&[phase]).len(), 1);
}

#[test]
fn time_scale_commands() {
    let mut r = Rig::new("2026-12-28", "2027-01-05");
    r.a.run("view.ganttScaleDays");
    r.frame(vec![]);
    assert_eq!(r.a.gantt_view.day_w, 28.0);
    r.a.run("view.zoomIn");
    assert!(r.a.gantt.day_w > 28.0 && r.a.zoom == 1.0, "Zoom wirkt auf die Zeitskala, nicht auf die Map");
    r.a.run("view.ganttScaleMonths");
    r.a.run("view.ganttGoToday");
    r.frame(vec![]);
    r.drag(Part::Move, 10.0);
    assert_eq!(r.dates(), ("2027-01-07", "2027-01-15"));
    r.a.run("view.fit");
    assert_eq!(r.a.gantt.day_w, 0.0);
}

#[test]
fn progress_can_be_dragged() {
    let mut r = Rig::new("2026-12-28", "2027-01-05");
    let bar = r.zone(Part::Move);
    let from = pos2(bar.left(), bar.bottom() + 3.0);
    r.frame(vec![egui::Event::PointerMoved(from)]);
    r.button(from, true);
    r.frame(vec![egui::Event::PointerMoved(from + vec2(20.0, 0.0))]);
    let to = pos2(bar.left() + bar.width() * 0.61, from.y);
    r.frame(vec![egui::Event::PointerMoved(to)]);
    r.button(to, false);
    r.frame(vec![]);
    assert_eq!(r.a.s.map.nodes[r.id].attr(crate::model::TASK_PROGRESS), Some("60"));
    assert_eq!(r.dates(), ("2026-12-28", "2027-01-05"));
    assert_eq!(r.a.s.undo.len(), 1);
}

#[test]
fn overdue_needs_past_end_and_open_work() {
    let r = Rig::new("2026-12-28", "2027-01-05");
    let row = |progress| rows::Row { id: r.id, start: Some(10), end: Some(12), progress, summary: false, parent: false };
    assert!(r.a.gantt_overdue(&row(0.5), Some(13)));
    assert!(!r.a.gantt_overdue(&row(0.5), Some(12)), "der letzte Tag zählt noch");
    assert!(!r.a.gantt_overdue(&row(1.0), Some(13)));
}

#[test]
fn dragging_past_the_left_edge_adds_earlier_days() {
    let mut r = Rig::new("2026-12-28", "2027-01-05");
    let first = r.grab(Part::Move, -1.0);
    let min = r.a.gantt_drag.unwrap().min;
    // Zeiger links neben dem Diagramm halten: die Zeitachse wächst von selbst weiter
    let edge = pos2(100.0, first.y);
    r.frame(vec![egui::Event::PointerMoved(edge)]);
    let before = r.a.gantt_drag.unwrap().delta;
    for _ in 0..200 {
        r.frame(vec![]);
    }
    let d = r.a.gantt_drag.unwrap();
    assert!(d.min < min - 20 && d.delta < before - 20, "{d:?}");
    r.button(edge, false);
    r.frame(vec![]);
    assert!(r.dates().0 < "2026-12-01", "{:?}", r.dates());
}

/// Läuft der Linienzug durch die Fläche?
fn crosses(pts: &[Pos2], r: Rect) -> bool {
    pts.windows(2).any(|w| Rect::from_two_pos(w[0], w[1]).intersects(r))
}

#[test]
fn links_go_around_names() {
    let bar = |row: f32, x: f32, w: f32| Rect::from_min_size(pos2(x, row * ROW_H + 7.0), vec2(w, 16.0));
    let name = |b: Rect, w: f32| Rect::from_min_size(pos2(b.right() + 21.0, b.center().y - 7.5), vec2(w, 15.0));
    let short = bar(3.0, 300.0, 4.0);
    // Vorgänger, Nachfolger: rechts, weit rechts, zu früh, schmal; je nach unten und nach oben
    for (a, b) in [(bar(3.0, 100.0, 80.0), bar(4.0, 230.0, 60.0)), (bar(0.0, 100.0, 80.0), bar(6.0, 400.0, 60.0)), (bar(0.0, 100.0, 80.0), bar(6.0, 60.0, 60.0)), (short, bar(5.0, 330.0, 4.0))] {
        for (a, b) in [(a, b), (b.translate(vec2(-300.0, 0.0)), a.translate(vec2(300.0, 0.0))), (b, a)] {
            let mut labels = vec![name(a, 120.0), name(b, 50.0)];
            // Zeilen dazwischen tragen Namen quer über dem geraden Weg
            let (top, bottom) = (a.top().min(b.top()), a.top().max(b.top()));
            let mut row = top + ROW_H;
            while row < bottom {
                labels.push(Rect::from_min_size(pos2(b.left() - 30.0 + row / 10.0, row), vec2(70.0, 15.0)));
                row += ROW_H;
            }
            let pts = route::path(a, b, Some(&labels[0]), labels.iter());
            for l in &labels {
                assert!(!crosses(&pts, *l), "{pts:?} läuft durch {l:?}");
            }
            assert!(b.expand(0.1).contains(*pts.last().unwrap()));
        }
    }
    // ohne Namen im Weg bleibt der kurze Weg
    let (a, b) = (bar(0.0, 100.0, 80.0), bar(1.0, 230.0, 60.0));
    assert_eq!(route::path(a, b, None, [].iter()), [pos2(180.0, 15.0), pos2(237.0, 15.0), pos2(237.0, 37.0)]);
}

#[test]
fn whole_plan_leaves_room_for_names() {
    let mut r = Rig::new("2026-12-28", "2027-02-05");
    let id = r.id;
    let wide = r.a.gantt_view.day_w;
    r.a.s.map.nodes[id].set_attr(crate::model::TASK_OWNER, Some("Projektleitung Nordwestdeutschland"));
    // Fläche des Namens im gezeichneten Bild
    let drawn = |r: &mut Rig| {
        r.t += 0.1;
        let ctx = r.a.ctx.clone().unwrap();
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 1000.0))), time: Some(r.t), ..Default::default() };
        let a = &mut r.a;
        let mut out = ctx.run_ui(input, |ui| a.frame_ui(ui));
        out.textures_delta.clear();
        let hit = out.shapes.iter().find_map(|c| match &c.shape {
            egui::Shape::Text(t) if t.galley.text().starts_with("Projektleitung") && c.clip_rect.width() < 1400.0 => Some((t.visual_bounding_rect(), c.clip_rect)),
            _ => None,
        });
        hit.expect("Name fehlt im Diagramm")
    };
    r.frame(vec![]);
    let (text, clip) = drawn(&mut r);
    assert!(text.right() <= clip.right(), "{text:?} ragt aus {clip:?}");
    assert!(r.a.gantt_view.day_w < wide);
}

/// Doppelklick auf den Kopf der Zeitachse öffnet die Einstellungen; Änderungen wirken sofort,
/// Abbrechen nimmt sie zurück, OK behält sie.
#[test]
fn double_click_on_the_axis_opens_its_settings() {
    let mut r = Rig::new("2026-12-28", "2027-01-05");
    let key = |key| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
    // Kopf der Zeitachse im letzten Bild: die breite Klickfläche direkt über der ersten Zeile
    let ctx = r.a.ctx.clone().unwrap();
    let height = r.a.gantt.head();
    let head = ctx.viewport(|v| v.prev_pass.widgets.layers().flat_map(|(_, w)| w.iter()).find(|w| w.sense == Sense::click() && (w.rect.height() - height).abs() < 0.5 && w.rect.width() > 400.0).map(|w| w.rect)).expect("Kopf der Zeitachse fehlt");
    let at = head.center();
    let before = r.a.gantt;
    for keep in [false, true] {
        r.t += 2.0;
        r.frame(vec![egui::Event::PointerMoved(at)]);
        r.button(at, true);
        r.button(at, false);
        assert!(r.a.details.is_none(), "ein einzelner Klick öffnet nichts");
        r.button(at, true);
        r.button(at, false);
        assert!(r.a.details.is_some());
        r.a.gantt.year = false;
        r.a.gantt.summary.shape = SummaryShape::Bold;
        r.frame(vec![]);
        r.frame(vec![key(if keep { Key::Enter } else { Key::Escape })]);
        r.frame(vec![]);
        assert!(r.a.details.is_none());
        assert_eq!(r.a.gantt == before, !keep);
    }
}

#[test]
fn summary_bars_follow_their_settings() {
    let ctx = egui::Context::default();
    let bar = Rect::from_min_size(pos2(10.0, 10.0), vec2(100.0, 16.0));
    let draw = |s: SummaryBars| {
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| s.draw(ui.painter(), bar, 0.5, (Color32::RED, Color32::GRAY), Color32::WHITE));
        out.textures_delta.clear();
        // Fläche und Farbe von allem, was in der Fläche des Balkens liegt
        out.shapes.iter().map(|c| c.shape.visual_bounding_rect()).filter(|b| b.is_positive() && bar.expand(1.0).contains_rect(*b)).collect::<Vec<_>>()
    };
    let std = SummaryBars::default();
    assert!(draw(SummaryBars { show: false, ..std }).is_empty());
    let ink = |s| draw(s).iter().map(|r| r.area()).sum::<f32>();
    assert!(ink(std) < ink(SummaryBars { shape: SummaryShape::Slim, ..std }));
    assert!(ink(SummaryBars { shape: SummaryShape::Slim, ..std }) < ink(SummaryBars { shape: SummaryShape::Bold, ..std }));
    assert!(ink(SummaryBars { progress: false, ..std }) < ink(std));
}

/// Mit der Ansicht liegt das Register Gantt vorn, danach geht es im vorigen weiter.
#[test]
fn the_gantt_tab_comes_and_goes_with_the_view() {
    use crate::app::ribbon::{GA_TAB, VIEW_TAB};
    let mut r = Rig::new("2026-12-28", "2027-01-05");
    r.a.view = View::Map;
    r.a.ribbon_tab = 0;
    r.frame(vec![]);
    r.a.run("view.gantt");
    r.frame(vec![]);
    assert_eq!(r.a.ribbon_tab, GA_TAB);
    // ein anderes Register bleibt offen, solange man in der Ansicht ist
    r.a.ribbon_tab = VIEW_TAB;
    r.frame(vec![]);
    assert_eq!(r.a.ribbon_tab, VIEW_TAB);
    r.a.ribbon_tab = GA_TAB;
    r.a.run("view.map");
    r.frame(vec![]);
    assert_eq!(r.a.ribbon_tab, 0);
    // Verknüpfen: ohne Aufgabe grau, mit Aufgabe an und wieder aus
    r.a.s.sel = r.id;
    assert!(!r.a.gate("view.ganttLink").open());
    r.a.run("view.gantt");
    assert!(r.a.gate("view.ganttLink").open());
    r.a.run("view.ganttLink");
    assert!(r.a.gantt_links.by_click);
    r.a.run("view.ganttLink");
    assert!(!r.a.gantt_links.by_click);
    let count = r.a.s.map.count();
    r.a.run("view.ganttAddTask");
    assert_eq!(r.a.s.map.count(), count + 1);
}
