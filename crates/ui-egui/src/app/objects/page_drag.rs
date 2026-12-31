//! Seitenreiter mit der Maus verschieben, wie die Blätter in Excel.

use super::*;

impl Mindfrei {
    /// Nach dem Zeichnen eines Reiters: Wer an ihm zieht, bekommt erst seine Seite zu sehen.
    /// `true`: Seite `i` ist noch zu zeigen.
    pub(super) fn grab_page(&mut self, i: usize, resp: &egui::Response) -> bool {
        if !resp.drag_started_by(egui::PointerButton::Primary) || self.s.map.page_count() < 2 {
            return false;
        }
        self.page_drag = Some(i);
        i != self.s.map.page_index
    }

    /// Nach allen Reitern: Strich an der neuen Stelle, beim Loslassen dorthin. `tabs` in ihrer Reihenfolge.
    pub(super) fn drop_page(&mut self, ui: &mut Ui, tabs: &[Rect], accent: Color32) -> Option<usize> {
        let from = self.page_drag.filter(|&i| i < tabs.len() && tabs.len() == self.s.map.page_count())?;
        let (at, down) = ui.input(|i| (i.pointer.latest_pos(), i.pointer.primary_down()));
        let Some(at) = at else {
            self.page_drag = None;
            return None;
        };
        // so viele andere Reiter liegen mit ihrer Mitte links vom Zeiger
        let to = tabs.iter().enumerate().filter(|&(j, r)| j != from && r.center().x < at.x).count();
        // weit neben der Leiste losgelassen: alles bleibt
        let near = tabs[from].y_range().expand(60.0).contains(at.y);
        if !down {
            self.page_drag = None;
            return Some(to).filter(|&to| near && to != from);
        }
        ui.ctx().set_cursor_icon(if near { egui::CursorIcon::Grabbing } else { egui::CursorIcon::NoDrop });
        if near && to != from {
            let x = if to > from { tabs[to].right() + 1.5 } else { tabs[to].left() - 1.5 };
            ui.painter().line_segment([pos2(x, tabs[from].top()), pos2(x, tabs[from].bottom())], Stroke::new(2.0, accent));
        }
        // am Rand rollen die Reiter mit
        ui.scroll_to_rect(Rect::from_center_size(pos2(at.x, tabs[from].center().y), vec2(24.0, 1.0)), None);
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tab(p: &mut buttons::Probe, name: &str) -> Pos2 {
        let (_, texts) = p.frames(vec![], 3);
        texts.iter().filter(|t| t.1 == name).map(|t| t.0.center()).max_by(|a, b| a.y.total_cmp(&b.y)).unwrap()
    }

    fn drag(p: &mut buttons::Probe, from: Pos2, to: Pos2, esc: bool) {
        let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        p.frame(vec![egui::Event::PointerMoved(from)]);
        p.frame(vec![button(from, true)]);
        for i in 1..=6 {
            p.frame(vec![egui::Event::PointerMoved(from + (to - from) * (i as f32 / 6.0))]);
        }
        if esc {
            p.frame(vec![egui::Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
        }
        p.frame(vec![button(to, false)]);
        p.frames(vec![], 3);
    }

    #[test]
    fn a_tab_moves_with_the_mouse() {
        let mut p = surfaces::start(|_| {});
        for t in ["Zwei", "Drei"] {
            p.app.run_page("page.add", json!({"title": t}));
        }
        p.app.run_page("page.rename", json!({"title": "Eins", "index": 0}));
        let titles = |p: &buttons::Probe| p.app.s.map.page_titles().join(" ");
        assert_eq!(titles(&p), "Eins Zwei Drei");
        let (one, three) = (tab(&mut p, "Eins"), tab(&mut p, "Drei"));
        // Esc lässt alles, wie es war; die gegriffene Seite ist zu sehen
        drag(&mut p, one, three + vec2(12.0, 0.0), true);
        assert_eq!((titles(&p).as_str(), p.app.s.map.page_index), ("Eins Zwei Drei", 0));
        let steps = p.app.s.undo.len();
        drag(&mut p, one, three + vec2(12.0, 0.0), false);
        assert_eq!((titles(&p).as_str(), p.app.s.map.page_index), ("Zwei Drei Eins", 2));
        assert_eq!(p.app.s.undo.len(), steps + 1);
        // ein anderer als der offene, nach links
        let (two, three) = (tab(&mut p, "Zwei"), tab(&mut p, "Drei"));
        drag(&mut p, three, two - vec2(12.0, 0.0), false);
        assert_eq!((titles(&p).as_str(), p.app.s.map.page_index), ("Drei Zwei Eins", 0));
        // daneben losgelassen
        let three = tab(&mut p, "Drei");
        drag(&mut p, three, three + vec2(200.0, -300.0), false);
        assert_eq!(titles(&p), "Drei Zwei Eins");
    }

    /// Die Menütaste an einem anderen Reiter zeigt dessen Seite wie der Rechtsklick; „Nach links“ meint sie.
    #[test]
    fn the_menu_key_on_another_tab_shows_its_page() {
        let key = |key| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
        let mut p = surfaces::start(|_| {});
        for t in ["Zwei", "Drei"] {
            p.app.run_page("page.add", json!({"title": t}));
        }
        p.app.run_page("page.rename", json!({"title": "Eins", "index": 0}));
        p.app.run_page("page.switch", json!({"index": 0}));
        let at = tab(&mut p, "Drei");
        let ctx = p.app.ctx.clone().unwrap();
        let here = |ctx: &egui::Context| ctx.memory(|m| m.focused()).and_then(|id| ctx.viewport(|v| v.prev_pass.widgets.get(id).map(|w| w.rect))).is_some_and(|r| r.width() < 120.0 && r.contains(at));
        for _ in 0..400 {
            if here(&ctx) {
                break;
            }
            p.frame(vec![key(Key::Tab)]);
            p.frame(vec![]);
        }
        assert!(here(&ctx), "der Reiter ist mit Tab zu erreichen");
        p.frame(vec![key(Key::Menu)]);
        let (_, texts) = p.frames(vec![], 4);
        assert_eq!(p.app.s.map.page_index, 2);
        let entry = texts.iter().find(|t| t.1.trim() == "Nach links").expect("das Menü ist offen").0.center();
        for pressed in [true, false] {
            p.frame(vec![egui::Event::PointerMoved(entry), egui::Event::PointerButton { pos: entry, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
        }
        p.frames(vec![], 3);
        assert_eq!((p.app.s.map.page_titles().join(" ").as_str(), p.app.s.map.page_index), ("Eins Drei Zwei", 1));
    }
}
