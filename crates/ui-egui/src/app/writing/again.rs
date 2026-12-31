//! Weiterschreiben nach einem Klick ins Menüband, wie in Word: Der Befehl gilt dem Punkt, danach steht
//! die Schreibmarke wieder dort, wo sie war. Sonst ersetzte das nächste Zeichen den ganzen Text.

use super::*;
use crate::app::label_edit::LabelKind;
use egui::text_edit::TextEditState;

/// Ein Punkt, an dem gleich weitergeschrieben wird.
#[derive(Clone)]
pub(in crate::app) struct Again {
    id: NodeId,
    /// ausgewählter Text bzw. Schreibmarke
    sel: std::ops::Range<usize>,
    document: u32,
    view: View,
    /// das Eingabefeld; nach dem Übernehmen gibt es das nicht mehr, egui führt es aber noch
    field: Option<egui::Id>,
    /// geschrieben wird an der Beschriftung des Punkts
    label: Option<LabelKind>,
}

/// Ausgewählter Text im Feld `id`, sonst die Schreibmarke am Ende.
fn marked(ctx: &egui::Context, id: egui::Id, end: usize) -> std::ops::Range<usize> {
    TextEditState::load(ctx, id).and_then(|s| s.cursor.char_range()).map_or(end..end, |r| {
        let (a, b) = (usize::from(r.primary.index), usize::from(r.secondary.index));
        a.min(b)..a.max(b)
    })
}

impl Mindfrei {
    /// Beginn des Bildes: Ein Klick in Titelleiste oder Menüband unterbricht das Schreiben nur.
    pub(in crate::app) fn pause_writing(&mut self, ctx: &egui::Context) {
        let bars = objects::bars_bottom(ctx);
        // beim Loslassen kommt schon der Befehl, der das Schreiben beendet
        let pressed = ctx.input(|i| if i.pointer.any_pressed() { i.pointer.interact_pos() } else { None });
        let Some(at) = pressed.filter(|_| !egui::Popup::is_any_open(ctx) && !self.window_in_front(ctx)) else { return };
        if at.y >= bars {
            return self.stop_writing();
        }
        self.hold_writing(ctx);
    }

    /// Merkt sich, wo gerade geschrieben wird: Nach dem Befehl, der gleich kommt, geht es dort weiter.
    pub(in crate::app) fn hold_writing(&mut self, ctx: &egui::Context) {
        let field = ctx.memory(|m| m.focused());
        // eine Karte: ihr Feld merkt sich die Schreibmarke selbst
        if let Some((id, ..)) = &self.board.edit {
            self.write_again = Some(Again { id: *id, sel: 0..0, document: self.document, view: self.view, field, label: None });
            return;
        }
        if let Some(e) = &self.label_edit {
            let sel = field.map_or(0..0, |f| marked(ctx, f, e.text.chars().count()));
            self.write_again = Some(Again { id: e.id, sel, document: self.document, view: self.view, field, label: Some(e.kind) });
            return;
        }
        let Some(e) = &self.edit else { return };
        let end = e.text.chars().count();
        let sel = field.map_or(end..end, |f| marked(ctx, f, end));
        self.write_again = Some(Again { id: e.id, sel, document: self.document, view: self.view, field, label: None });
    }

    /// Die Beschriftung, an der nach dem Befehl weitergeschrieben wird.
    pub(in crate::app) fn paused_label(&self) -> Option<(NodeId, LabelKind)> {
        self.write_again.as_ref().and_then(|a| Some((a.id, a.label?)))
    }

    /// Verliert das Feld gerade nur wegen des Menübands den Fokus? Dann bleibt ein eben angelegter Punkt
    /// ohne Text stehen: Man wählt erst die Schrift und schreibt danach.
    pub(in crate::app) fn writing_paused(&self) -> bool {
        self.write_again.is_some() && self.edit.as_ref().is_some_and(|e| e.created && e.text.trim().is_empty())
    }

    /// Doch nicht weiterschreiben; ein leerer neuer Punkt verschwindet wie nach jedem Klick daneben.
    fn stop_writing(&mut self) {
        if self.write_again.take().is_some_and(|a| self.edit.as_ref().is_some_and(|e| e.id == a.id && !e.focus)) {
            self.finish_edit(Some(true), false);
        }
    }

    /// Ende des Bildes: weiterschreiben, sobald Menü, Feld oder Fenster des Befehls zu sind.
    pub(in crate::app) fn resume_writing(&mut self, ctx: &egui::Context) {
        let Some(a) = self.write_again.clone() else {
            // Zen-Modus, Fokus: Das Feld steht jetzt woanders und verlor dabei die Tastatur
            let idle = ctx.memory(|m| m.focused().is_none()) && !egui::Popup::is_any_open(ctx) && !self.window_in_front(ctx);
            if let Some(e) = self.edit.as_mut().filter(|e| idle && !e.focus) {
                e.focus = true;
                ctx.request_repaint();
            }
            return;
        };
        if egui::Popup::is_any_open(ctx) || self.modal_open() || ctx.input(|i| i.pointer.any_down()) {
            return;
        }
        // „Callout“ in der Gliederung zeigt die Map: auch dort geht es weiter, wie in Word nach einem
        // Wechsel der Ansicht
        let texts = |v| matches!(v, View::Map | View::Outline);
        let elsewhere = self.document != a.document || self.view != a.view && !(texts(self.view) && texts(a.view)) || self.backstage.is_some() || self.palette.is_some() || self.present.is_some();
        let other = self.s.sel != a.id || !self.multi.is_empty() || self.deselected.is_some() || self.sel_arrow.is_some() || self.edit.as_ref().is_some_and(|e| e.id != a.id);
        let picking = self.painter_from.is_some() || self.link_from.is_some() || self.link_pick.is_some() || self.tb_tools || self.tbl.cur.is_some() || self.label_edit.is_some() && a.label.is_none();
        let bars = objects::bars_bottom(ctx);
        let focus = ctx.memory(|m| m.focused()).filter(|&f| Some(f) != a.field);
        // der Befehl führte in ein Feld neben der Map, etwa zur Notiz
        // nicht `read_response`: Das nähme dem Feld beim Klick daneben die Tastatur gleich wieder ab
        let at = |f| ctx.viewport(|v| v.this_pass.widgets.get(f).or(v.prev_pass.widgets.get(f)).map(|w| w.rect));
        let led_away = focus.is_some_and(|f| at(f).is_none_or(|r| r.top() >= bars));
        if elsewhere || other || picking || led_away || !self.alive(a.id) || self.s.map.nodes[a.id].locked() {
            return self.stop_writing();
        }
        // Schriftgröße, Suchfeld der Schriften: erst dort fertig werden
        if focus.is_some() {
            return;
        }
        self.write_again = None;
        if let Some(kind) = a.label {
            if self.view == View::Map {
                self.start_label_edit(a.id, kind);
            }
            if let Some(e) = &mut self.label_edit {
                e.caret = Some(a.sel);
            }
            return ctx.request_repaint();
        }
        let text = self.edit.take().map_or_else(|| self.s.map.nodes[a.id].text.clone(), |e| e.text);
        if matches!(a.view, View::Kanban | View::Brainstorm) {
            self.board.edit = Some((a.id, text, true));
            return ctx.request_repaint();
        }
        let end = text.chars().count();
        self.edit_sel = Some(a.sel.start.min(end)..a.sel.end.min(end));
        self.edit = Some(Edit { id: a.id, created: text.trim().is_empty(), text, focus: true });
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests;
