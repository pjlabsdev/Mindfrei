//! Text einer Zusammenfassung oder eines Callouts direkt in der Map bearbeiten und die
//! Zeile mit Größe, fett, kursiv, unterstrichen für Beschriftungen.

use super::*;
use mindfrei_core::textfmt::{self, TextFmt};

mod format;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum LabelKind {
    Summary,
    Callout,
}

pub(super) struct LabelEdit {
    pub(super) id: NodeId,
    pub(super) kind: LabelKind,
    pub(super) text: String,
    pub(super) focus: bool,
    /// Schreibmarke für den Anfang; sonst ist der ganze Text markiert
    pub(super) caret: Option<std::ops::Range<usize>>,
}

/// Kennung des Eingabefelds über der Beschriftung.
pub(super) fn label_field() -> egui::Id {
    egui::Id::unique("pj_label_edit")
}

/// Beschriftung unter einer Stelle der Map (Weltkoordinaten).
pub(super) fn label_at(map: &Map, layout: &Layout, x: f32, y: f32) -> Option<(NodeId, LabelKind)> {
    let inside = |r: &layout::Rect| (r.x..=r.x + r.w).contains(&x) && (r.y..=r.y + r.h).contains(&y);
    let callout = layout.placed.iter().find(|p| map.nodes[p.id].callout.is_some() && p.callout.as_ref().is_some_and(inside)).map(|p| (p.id, LabelKind::Callout));
    callout.or_else(|| layout.summaries.iter().find(|s| inside(&s.label)).map(|s| (s.id, LabelKind::Summary)))
}

impl Mindfrei {
    pub(super) fn start_label_edit(&mut self, id: NodeId, kind: LabelKind) {
        self.commit_edit();
        let Some(n) = self.s.map.nodes.get(id).filter(|n| n.alive) else { return };
        if n.locked() {
            return self.refuse(Some("Text ändern"), gates::LOCKED);
        }
        let text = match kind {
            LabelKind::Summary => n.summary.clone(),
            LabelKind::Callout => n.callout.clone(),
        };
        let Some(text) = text else { return };
        self.multi.clear();
        self.sel_arrow = None;
        self.deselected = None;
        self.s.sel = id;
        self.label_edit = Some(LabelEdit { id, kind, text, focus: true, caret: None });
    }

    /// Übernimmt den Text als einen Schritt im Verlauf. Ein leeres Feld lässt den alten Text
    /// stehen; entfernt wird die Beschriftung mit ihrem Knopf im Menüband.
    pub(super) fn commit_label_edit(&mut self) {
        let Some(e) = self.label_edit.take() else { return };
        let Some(n) = self.s.map.nodes.get(e.id).filter(|n| n.alive && !n.locked()) else { return };
        let (cmd, old) = match e.kind {
            LabelKind::Summary => ("node.summary", &n.summary),
            LabelKind::Callout => ("node.callout", &n.callout),
        };
        let new = e.text.trim();
        if new.is_empty() || old.as_deref().is_none_or(|o| o == new) {
            return;
        }
        self.exec(cmd, json!({"id": e.id, "text": new}));
    }

    /// Eingabefeld über der Beschriftung: Eingabetaste oder Klick daneben übernimmt, Esc verwirft.
    pub(super) fn label_editor(&mut self, ui: &mut egui::Ui, layout: &Layout, z: f32, screen: &dyn Fn(&layout::Rect) -> Rect, theme: &Theme) {
        let Some(e) = &mut self.label_edit else { return };
        let rect = match e.kind {
            LabelKind::Summary => layout.summaries.iter().find(|s| s.id == e.id).map(|s| s.label),
            LabelKind::Callout => layout.get(e.id).and_then(|p| p.callout),
        };
        // Beschriftung nicht mehr zu sehen (eingeklappt, gelöscht)
        let Some(rect) = rect else { return self.commit_label_edit() };
        let node = &self.s.map.nodes[e.id];
        let (size, fmt) = match e.kind {
            LabelKind::Summary => (textfmt::SUMMARY_PT, textfmt::summary(node)),
            LabelKind::Callout => (textfmt::CALLOUT_PT, textfmt::callout(node)),
        };
        let size = fmt.pt(size);
        let r = screen(&rect).expand(2.0);
        let r = Rect::from_min_size(r.min, vec2(r.width().max(150.0), r.height().max(26.0)));
        let enter = ui.input_mut(|i| {
            let before = i.events.len();
            i.events.retain(|ev| !matches!(ev, egui::Event::Key { key: Key::Enter, pressed: true, modifiers, .. } if !modifiers.shift));
            i.events.len() != before
        });
        let esc = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        let (bg, fg) = if theme.dark { (Color32::from_gray(30), Color32::from_gray(235)) } else { (Color32::WHITE, Color32::from_gray(20)) };
        let out = ui.put(
            r,
            egui::TextEdit::multiline(&mut e.text)
                .id(label_field())
                .font(FontId::new((size * z).clamp(11.0, 60.0), family(fmt.bold)))
                .text_color(fg)
                .desired_rows(1)
                .desired_width(r.width())
                .frame(egui::Frame::new().fill(bg).inner_margin(egui::Margin::same(2)).stroke(Stroke::new(1.5, theme.select)).corner_radius(CornerRadius::same(6)))
                .margin(vec2(4.0, 2.0)),
        );
        if std::mem::take(&mut e.focus) {
            out.request_focus();
            // wie in Office: der Platzhaltertext ist markiert und wird beim Tippen ersetzt
            let mut state = egui::TextEdit::load_state(ui.ctx(), out.id).unwrap_or_default();
            let end = e.text.chars().count();
            let sel = e.caret.take().map_or(0..end, |c| c.start.min(end)..c.end.min(end));
            state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(sel.start), egui::text::CCursor::new(sel.end))));
            state.store(ui.ctx(), out.id);
        } else if esc && e.text.trim().is_empty() {
            self.label_edit = None;
        } else if esc || enter || out.lost_focus() {
            self.commit_label_edit();
        }
    }

    /// Größe, fett, kursiv, unterstrichen für eine Beschriftung; `target` benennt sie für `text.format`.
    pub(super) fn label_format_row(&mut self, ui: &mut egui::Ui, fmt: TextFmt, target: serde_json::Value) {
        use syslook::Tips as _;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let pt = fmt.pt(textfmt::default_pt(target["part"].as_str().unwrap_or_default()));
            if let Some(v) = syslook::size_box(ui, target.to_string(), pt, syslook::Take::Leave) {
                let mut p = target.clone();
                p["size"] = json!(v);
                self.exec("text.format", p);
            }
            for (icon, tip, key, on) in [
                (icons::Icon::Bold, "Fett", "bold", fmt.bold),
                (icons::Icon::Italic, "Kursiv", "italic", fmt.italic),
                (icons::Icon::Underline, "Unterstrichen", "underline", fmt.underline),
            ] {
                if syslook::pane_toggle_icon(ui, on, icon).tip_icon(crate::i18n::tr(tip)).clicked() {
                    let mut p = target.clone();
                    p[key] = json!(!on);
                    self.exec("text.format", p);
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(a: &mut Mindfrei, ctx: &egui::Context, events: Vec<egui::Event>) {
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0))), events, ..Default::default() };
        ctx.run_ui(input, |ui| a.canvas(ui)).textures_delta.clear();
    }

    #[test]
    fn click_on_the_summary_edits_its_text() {
        let ctx = egui::Context::default();
        let mut a = Mindfrei::with_settings(&ctx, Settings { mini_toolbar: false, ..Settings::default() });
        let mut m = Map::new("Mitte");
        let n = m.add_child(m.root, "Ast");
        m.add_child(n, "eins");
        m.add_child(n, "zwei");
        m.nodes[n].summary = Some("Zusammenfassung".into());
        a.s = Session::new(m);
        a.fit_next = false;
        a.pan = Vec2::ZERO;
        a.zoom = 1.0;
        frame(&mut a, &ctx, vec![]);
        frame(&mut a, &ctx, vec![]);
        let layout = a.last_layout.clone().unwrap();
        let (x, y) = layout.summaries[0].label.center();
        assert_eq!(label_at(&a.s.map, &layout, x, y), Some((n, LabelKind::Summary)));
        let at = a.canvas_rect.unwrap().center() + a.pan + vec2(x, y) * a.zoom;
        let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        frame(&mut a, &ctx, vec![egui::Event::PointerMoved(at)]);
        frame(&mut a, &ctx, vec![button(true)]);
        frame(&mut a, &ctx, vec![button(false)]);
        assert!(a.label_edit.is_some(), "Klick öffnet das Eingabefeld");
        assert_eq!(a.s.sel, n);
        frame(&mut a, &ctx, vec![]);
        // markierter Text wird ersetzt, Eingabetaste übernimmt
        frame(&mut a, &ctx, vec![egui::Event::Text("Fazit".into())]);
        let key = egui::Event::Key { key: Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
        frame(&mut a, &ctx, vec![key]);
        assert!(a.label_edit.is_none());
        assert_eq!(a.s.map.nodes[n].summary.as_deref(), Some("Fazit"));
        a.undo();
        assert_eq!(a.s.map.nodes[n].summary.as_deref(), Some("Zusammenfassung"));
        // leer lässt den Text stehen
        a.start_label_edit(n, LabelKind::Summary);
        a.label_edit.as_mut().unwrap().text = "  ".into();
        a.commit_label_edit();
        assert_eq!(a.s.map.nodes[n].summary.as_deref(), Some("Zusammenfassung"));
    }
}
