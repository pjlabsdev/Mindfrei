//! Kalender neben den Datumsfeldern: öffnen, blättern, Tag wählen, leeren.

use super::headless::app;
use super::*;

struct Panel {
    a: Mindfrei,
    ctx: egui::Context,
    t: f64,
}

impl Panel {
    fn frame(&mut self, events: Vec<egui::Event>) -> Vec<(String, Rect)> {
        self.t += 0.1;
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 1000.0))), time: Some(self.t), events, ..Default::default() };
        let mut out = self.ctx.run_ui(input, |ui| self.a.frame_ui(ui));
        out.textures_delta.clear();
        out.shapes.iter().filter_map(|s| if let egui::Shape::Text(t) = &s.shape { Some((t.galley.text().to_string(), t.visual_bounding_rect())) } else { None }).collect()
    }

    fn click(&mut self, pos: Pos2) -> Vec<(String, Rect)> {
        let button = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        self.frame(vec![egui::Event::PointerMoved(pos)]);
        self.frame(vec![button(true)]);
        self.frame(vec![button(false)]);
        self.frame(vec![]);
        self.frame(vec![])
    }

    /// Kalender des Felds hinter „Start“ oder „Ende“ öffnen.
    fn open(&mut self, label: &str) -> Vec<(String, Rect)> {
        let texts = self.frame(vec![]);
        // im Seitenbereich, nicht der Reiter „Start“ im Menüband
        let row = texts.iter().filter(|(s, r)| s == label && r.left() > 1200.0).map(|(_, r)| r.center().y).next_back().expect("Feld fehlt");
        // Text im Feld der gleichen Zeile; die Breite der Beschriftung hängt von der Schrift ab
        let dated = |s: &str| s == "TT.MM.JJJJ" || crate::model::normalize_date(s).is_some();
        let text = texts.iter().find(|(s, r)| dated(s) && r.left() > 1200.0 && (r.center().y - row).abs() < 10.0).expect("Datum fehlt").1;
        // rechts am Knopf: dort darf der Rollbalken nicht darüberliegen
        self.click(pos2(text.left() - 10.0 + 150.0 - 6.0, row))
    }
}

fn find(texts: &[(String, Rect)], s: &str) -> Pos2 {
    texts.iter().find(|(t, _)| t == s).unwrap_or_else(|| panic!("„{s}“ fehlt")).1.center()
}

#[test]
fn pick_task_dates_in_the_calendar() {
    let mut map = Map::new("Mitte");
    let id = map.add_child(map.root, "Aufgabe");
    map.nodes[id].set_attr(crate::model::TASK_START, Some("2026-12-30"));
    let mut a = app(map);
    a.s.sel = id;
    a.mini_toolbar = false;
    let ctx = a.ctx.clone().unwrap();
    let mut p = Panel { a, ctx, t: 0.0 };
    for _ in 0..3 {
        p.frame(vec![]);
    }
    let attr = |p: &Panel, k| p.a.s.map.nodes[id].attr(k).map(String::from);
    // leeres Ende: der Kalender beginnt beim Start; Tage davor sind gesperrt
    let t = p.open("Ende");
    let title = find(&t, "Dezember 2026");
    let t = p.click(find(&t, "15"));
    assert_eq!(attr(&p, crate::model::TASK_END), None, "vor dem Start");
    find(&t, "Dezember 2026");
    // einen Monat weiter: Januar 2027, der 15. ist nur einmal zu sehen
    let t = p.click(title + vec2(125.0 - 44.0, 0.0));
    find(&t, "Januar 2027");
    let t = p.click(find(&t, "15"));
    assert_eq!(attr(&p, crate::model::TASK_END).as_deref(), Some("2027-01-15"));
    assert!(!t.iter().any(|(s, _)| s == "Januar 2027"), "Kalender schließt nach der Wahl");
    // Rückgängig nimmt genau diese Wahl zurück
    p.a.run("edit.undo");
    assert_eq!(attr(&p, crate::model::TASK_END), None);
    assert_eq!(attr(&p, crate::model::TASK_START).as_deref(), Some("2026-12-30"));
    // Start leeren
    let t = p.open("Start");
    p.click(find(&t, "Leeren"));
    assert_eq!(attr(&p, crate::model::TASK_START), None);
}

/// Über dem Fenster „Erinnerung“: das Mausrad blättert, die Wahl lässt die Uhrzeit stehen.
#[test]
fn pick_the_day_of_a_reminder() {
    let mut a = app(Map::new("Mitte"));
    a.mini_toolbar = false;
    a.content.edit = Some("2099-05-10 14:30".into());
    let ctx = a.ctx.clone().unwrap();
    let mut p = Panel { a, ctx, t: 0.0 };
    for _ in 0..3 {
        p.frame(vec![]);
    }
    let texts = p.frame(vec![]);
    let field = texts.iter().find(|(s, _)| s == "2099-05-10 14:30").expect("Feld fehlt").1;
    // das Feld ist 180 breit, der Knopf folgt dahinter
    let t = p.click(pos2(field.left() + 180.0 + 12.0, field.center().y));
    find(&t, "Mai 2099");
    let day = find(&t, "14");
    p.frame(vec![egui::Event::PointerMoved(day)]);
    p.frame(vec![egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: vec2(0.0, -1.0), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: Modifiers::NONE }]);
    let t = p.frame(vec![]);
    find(&t, "Juni 2099");
    p.click(find(&t, "15"));
    assert_eq!(p.a.content.edit.as_deref(), Some("15.06.2099 14:30"));
}
