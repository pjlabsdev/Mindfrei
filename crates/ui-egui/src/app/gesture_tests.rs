//! Zufälliges Ziehen mit der Maus in allen Ansichten, mitten darin gestört: Esc nimmt alles zurück, nach
//! dem Loslassen hängt nichts mehr am Zeiger, und Rückgängig führt genau zurück.
//! Weitere Läufe mit GEST_SEED und GEST_COUNT.

use super::buttons::Probe;
use super::*;
use egui::{Event, Key, Modifiers, PointerButton};

fn env(k: &str, d: u64) -> u64 {
    std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d)
}

/// Der Inhalt ohne Kennungen und Zugeklapptes; beides ist kein Schritt.
fn plain(m: &Map) -> String {
    let mut m = m.clone();
    for n in &mut m.nodes {
        n.folded = false;
        n.uid = String::new();
    }
    format!("{:#?}", (&m.nodes, &m.arrows, &m.style, m.root))
}

fn differs(a: &str, b: &str) -> Option<String> {
    (a != b).then(|| a.lines().zip(b.lines()).filter(|(a, b)| a != b).take(4).map(|(a, b)| format!("{} -> {}", a.trim(), b.trim())).collect::<Vec<_>>().join("; "))
}

fn run(seed: u64) -> Vec<String> {
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut next = |n: usize| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x >> 11) as usize % n.max(1)
    };
    let mut p = Probe::new(0);
    let view = ["view.map", "view.map", "view.outline", "view.gantt", "view.kanban", "view.brainstorm"][next(6)];
    p.app.run(view);
    p.app.free_move = next(2) == 0;
    p.app.marquee_select = next(2) == 0;
    p.app.show_panel = next(2) == 0;
    p.app.mini_toolbar = next(2) == 0;
    p.frames(vec![], 4);
    let mut bad = Vec::new();
    for _ in 0..10 {
        let all = p.app.s.map.preorder();
        p.app.pick_topic(all[next(all.len())]);
        if next(3) == 0 {
            p.app.multi = all.iter().copied().filter(|&i| i != p.app.s.sel && next(3) == 0).collect();
        } else if next(5) == 0 && !p.app.s.map.arrows.is_empty() {
            p.app.pick_arrow(0);
        }
        p.step = 0.25;
        p.frames(vec![Event::PointerGone], 3);
        let area = p.app.canvas_rect.unwrap_or(Rect::from_min_size(pos2(60.0, 200.0), vec2(900.0, 500.0))).shrink(4.0);
        let marks: Vec<Rect> = p.shapes.iter().map(|s| s.shape.visual_bounding_rect()).filter(|r| r.is_finite() && r.width() < 400.0 && r.height() < 200.0 && area.contains(r.center())).collect();
        let any = pos2(area.left() + next(area.width() as usize) as f32, area.top() + next(area.height() as usize) as f32);
        let from = match marks.get(next(marks.len())) {
            // auch Ränder und Ecken: dort sitzen die Griffe
            Some(r) if next(6) > 0 => [r.center(), r.left_center(), r.right_center(), r.left_top(), r.right_bottom(), r.center_bottom()][next(6)],
            _ => any,
        };
        if !area.contains(from) {
            continue;
        }
        let to = if next(3) == 0 { from + vec2(next(80) as f32 - 40.0, next(80) as f32 - 40.0) } else { any };
        let (before, steps, dirty) = (plain(&p.app.s.map), p.app.s.undo.len(), p.app.s.dirty);
        let button = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        let key = |key, modifiers| Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
        p.step = 0.05;
        p.frame(vec![Event::PointerMoved(from)]);
        p.frame(vec![button(from, true)]);
        for i in 1..=3 {
            p.frame(vec![Event::PointerMoved(from + (to - from) * (i as f32 / 4.0))]);
        }
        let held = p.app.dragging();
        let pulled = held || p.ctx.dragged_id().is_some();
        let how = ["bis zum Ende", "Esc", "Fenster verlassen", "anderes Fenster", "Entf", "Rückgängig", "Buchstabe", "Ansicht", "Rad", "rechte Taste"][next(10)];
        match how {
            "Esc" => drop(p.frame(vec![key(Key::Escape, Modifiers::NONE)])),
            "Fenster verlassen" => drop(p.frame(vec![Event::PointerGone])),
            "anderes Fenster" => drop(p.frame(vec![Event::WindowFocused(false)])),
            "Entf" => drop(p.frame(vec![key(Key::Delete, Modifiers::NONE)])),
            "Rückgängig" => drop(p.frame(vec![key(Key::Z, Modifiers::COMMAND)])),
            "Buchstabe" => drop(p.frame(vec![Event::Text("q".into())])),
            "Ansicht" => p.app.run(["view.outline", "view.map", "page.add"][next(3)]),
            "Rad" => drop(p.frame(vec![Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: vec2(0.0, -2.0), modifiers: Modifiers::NONE, phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel }])),
            "rechte Taste" => {
                p.frame(vec![Event::PointerButton { pos: to, button: PointerButton::Secondary, pressed: true, modifiers: Modifiers::NONE }]);
                p.frame(vec![Event::PointerButton { pos: to, button: PointerButton::Secondary, pressed: false, modifiers: Modifiers::NONE }]);
            }
            _ => {}
        }
        p.frame(vec![Event::PointerMoved(to)]);
        p.frame(vec![button(to, false)]);
        p.step = 0.25;
        p.frames(vec![Event::WindowFocused(true)], 3);
        let mut say = |t: String| bad.push(format!("{seed} {view} {from:?} -> {to:?}, {how}: {t}"));
        if p.app.dragging() {
            say("hängt nach dem Loslassen am Zeiger".into());
        }
        let after = plain(&p.app.s.map);
        let made = p.app.s.undo.len().saturating_sub(steps);
        if how == "Esc" && pulled {
            if let Some(d) = differs(&before, &after) {
                say(format!("Esc ließ etwas zurück: {d}"));
            } else if made > 0 || p.app.s.dirty != dirty {
                say(format!("Esc ließ {made} Schritte im Verlauf, {} {:?}", p.app.s.dirty, p.app.s.undo.labels().next()));
            }
        }
        if ["bis zum Ende", "Fenster verlassen", "anderes Fenster", "Rad"].contains(&how) && made > 1 {
            say(format!("{made} Schritte für einmal Ziehen: {:?}", p.app.s.undo.labels().take(3).collect::<Vec<_>>()));
        }
        if how != "Rückgängig" {
            if made == 0 && p.app.edit.is_none() {
                if let Some(d) = differs(&before, &after) {
                    say(format!("geändert ohne Schritt im Verlauf: {d}"));
                }
            }
            p.app.commit_edit();
            let made = p.app.s.undo.len().saturating_sub(steps);
            if made > 0 {
                let what: Vec<String> = p.app.s.undo.labels().take(3).map(String::from).collect();
                p.app.exec("edit.undo", json!({"steps": made}));
                if let Some(d) = differs(&before, &plain(&p.app.s.map)) {
                    say(format!("Rückgängig {what:?} führt nicht zurück: {d}"));
                }
            }
        }
        p.app.edit = None;
        if p.app.s.map.preorder().len() < 4 || p.app.backstage.is_some() {
            break;
        }
        p.app.run(view);
    }
    bad
}

#[test]
fn a_disturbed_drag_leaves_nothing_behind() {
    let first = env("GEST_SEED", 1);
    let list: Vec<u64> = (first..first + env("GEST_COUNT", 24)).collect();
    let bad = super::buttons::each(&list, |&seed| std::panic::catch_unwind(|| run(seed)).unwrap_or_else(|_| vec![format!("{seed}: Absturz")]));
    assert!(bad.is_empty(), "{} Funde:\n{}", bad.len(), bad.join("\n"));
}
