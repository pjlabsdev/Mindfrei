//! Eingabefeld in der Zelle.

use super::canvas::cell_at;
use super::cells::cell_field;
use super::*;
use draw::family;
use mindfrei_core::table::{HAlign, VAlign};

impl Mindfrei {
    /// Eingabefeld genau über dem Text der Zelle: gleiche Schrift, Ausrichtung und Umbruch.
    pub(super) fn cell_editor(&mut self, ui: &mut egui::Ui, h: &TableHit, area: Rect, t: &Theme) {
        let Some(at) = self.tbl.cur.as_ref().map(|c| c.anchor) else { return };
        let (z, g) = (h.z, &h.grid);
        let (rows, cols) = (g.rows(), g.cols());
        if at.0 >= rows || at.1 >= cols {
            return;
        }
        let look = g.fmt.look(at.0, at.1, rows, cols);
        let cell = g.cell_rect(h.origin, z, at.0, at.1);
        let pad = g.fmt.padding();
        let mut rect = cell.shrink2(vec2(pad.0 * z, pad.1 * z).max(vec2(3.0, 1.0)));
        let ink = look.color.map_or(h.text, draw::rgb32);
        let turned = look.turn != 0;
        if turned {
            // gedrehten Text waagrecht schreiben, dafür mit Platz und deckendem Grund
            rect = Rect::from_center_size(cell.center(), vec2(cell.width().max(160.0 * z), cell.height().min(60.0 * z)));
            let back = look.fill.map_or(t.background, draw::rgb32);
            ui.painter().rect(rect.expand(3.0), 3.0, back, Stroke::new(1.5, t.select), StrokeKind::Outside);
        } else {
            ui.painter().rect_stroke(cell, 0.0, Stroke::new(1.5, t.select), StrokeKind::Inside);
        }
        let (size, _) = fonts_rt::raster_size(ui.ctx(), look.size.unwrap_or(draw::TABLE_FS) * z);
        let font = draw::with_node_font(&self.s.map, h.id, || FontId::new(size, family(look.bold)));
        let align = Align2([
            match look.h {
                HAlign::Left => egui::Align::Min,
                HAlign::Center => egui::Align::Center,
                HAlign::Right => egui::Align::Max,
            },
            match look.v {
                VAlign::Top => egui::Align::Min,
                VAlign::Middle => egui::Align::Center,
                VAlign::Bottom => egui::Align::Max,
            },
        ]);
        let line = Stroke::new((size / 14.0).max(0.8), ink);
        let format = egui::TextFormat {
            font_id: font.clone(),
            color: ink,
            italics: look.italic,
            line_height: Some(size * 1.3),
            underline: if look.underline { line } else { Stroke::NONE },
            strikethrough: if look.strike { line } else { Stroke::NONE },
            ..Default::default()
        };
        let live = self.spell_live();
        let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap: f32| {
            let mut job = match &live {
                Some((lang, ignore)) => spell_ui::underline_format(buf.as_str(), format.clone(), lang, ignore, wrap),
                None => egui::text::LayoutJob::single_section(buf.as_str().to_string(), format.clone()),
            };
            job.wrap.max_width = wrap + 0.6 * z;
            job.halign = align.x();
            job.keep_trailing_whitespace = true;
            ui.fonts_mut(|f| f.layout_job(job))
        };
        let modal = self.modal_open() || self.palette.is_some();
        let Some(e) = self.tbl.cur.as_mut().and_then(|c| c.edit.as_mut()) else { return };
        let field = egui::TextEdit::multiline(&mut e.text)
            .id(cell_field())
            .font(font)
            .layouter(&mut layouter)
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::ZERO)
            .desired_rows(1)
            .desired_width(rect.width())
            .min_size(rect.size())
            .align(align)
            .event_filter(egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true });
        let out = ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
            ui.set_clip_rect(area);
            field.show(ui)
        });
        let mut out = out.inner;
        let chars = e.text.chars().count();
        let ctx = ui.ctx().clone();
        use egui::text::{CCursor, CCursorRange};
        let range = match e.caret {
            Caret::Keep => None,
            Caret::Start => Some(CCursorRange::one(CCursor::new(0))),
            Caret::End => Some(CCursorRange::one(CCursor::new(chars))),
            Caret::All => Some(CCursorRange::two(CCursor::new(0), CCursor::new(chars))),
            Caret::Points(a, b) => {
                let to = |p: Pos2| out.galley.cursor_from_pos(p - out.galley_pos + vec2(out.galley.rect.left(), 0.0));
                Some(CCursorRange::two(to(a), to(b)))
            }
        };
        if let Some(r) = range {
            out.state.cursor.set_char_range(Some(r));
            if !matches!(e.caret, Caret::Points(..)) {
                out.state.clear_undoer();
            }
            out.state.clone().store(&ctx, cell_field());
            e.caret = Caret::Keep;
            ctx.memory_mut(|m| m.request_focus(cell_field()));
            ctx.request_repaint();
        } else if !modal && ctx.memory(|m| m.focused().is_none()) && !egui::Popup::is_any_open(&ctx) {
            // nach einem Klick ins Menüband weiterschreiben
            ctx.memory_mut(|m| m.request_focus(cell_field()));
        }
        if let Some(r) = out.state.cursor.char_range().or(out.cursor_range) {
            let row = out.galley.layout_from_cursor(r.primary).row;
            let one = r.primary == r.secondary;
            let (lo, hi) = (r.primary.index.0.min(r.secondary.index.0), r.primary.index.0.max(r.secondary.index.0));
            e.at = CaretAt { start: one && hi == 0, end: one && hi >= chars, first_line: row == 0, last_line: row + 1 >= out.galley.rows.len(), all: lo == 0 && hi >= chars && chars > 0 && !one };
            if chars == 0 {
                e.at = CaretAt { start: true, end: true, first_line: true, last_line: true, all: true };
            }
        }
        // aus der Zelle hinausgezogen: ganze Zellen markieren
        let leaving = out.response.dragged_by(egui::PointerButton::Primary) && !turned && ctx.input(|i| i.pointer.latest_pos()).is_some_and(|p| cell_at(h, p) != at);
        let from = ctx.input(|i| i.pointer.press_origin());
        let changed = out.response.changed();
        let resp = (*out.response).clone();
        if leaving {
            self.tbl.drag = Some(Drag::Cells(from.unwrap_or(cell.center())));
        }
        if changed {
            self.show_live();
            ctx.request_repaint();
        }
        self.table_context(&resp);
    }
}
