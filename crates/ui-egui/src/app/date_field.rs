//! Datumsfelder: jede Schreibweise, und das Jahr darf fehlen. Das ergänzte Jahr steht blass hinter
//! dem getippten Text und gilt, sobald das Feld verlassen wird (Tab, Enter, Klick daneben).

use super::date_picker::{DatePicker, Picked, BUTTON_W};
use super::*;
use crate::model::{complete_task_date, normalize_date, today_day};

/// Datum einer Aufgabe, das gerade getippt wird und noch nicht übernommen ist.
pub(super) struct DateTyping {
    id: NodeId,
    end: bool,
    text: String,
    field: egui::Id,
}

impl Mindfrei {
    /// Start- oder Endfeld einer Aufgabe.
    pub(super) fn task_date_field(&mut self, ui: &mut egui::Ui, id: NodeId, end: bool, focus: bool) {
        let attr = if end { crate::model::TASK_END } else { crate::model::TASK_START };
        let typed = self.date_typing.as_ref().filter(|t| t.id == id && t.end == end).map(|t| t.text.clone());
        let mut v = typed.unwrap_or_else(|| crate::i18n::date(self.s.map.nodes[id].attr(attr).unwrap_or("")));
        let full = |v: &str, app: &Self| complete_task_date(&app.s.map.nodes[id], end, v, today_day());
        let day = full(&v, self);
        let edit = egui::TextEdit::singleline(&mut v)
            .id(ui.make_persistent_id(("pj_task_date", id, attr)))
            .hint_text(crate::i18n::tr("TT.MM.JJJJ"))
            .desired_width(ui.available_width() - BUTTON_W);
        let other = self.s.map.nodes[id].attr(if end { crate::model::TASK_START } else { crate::model::TASK_END }).and_then(normalize_date);
        let (r, picked) = ui
            .horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let r = date_edit(ui, edit, |v| full(v, self)).on_hover_text(crate::i18n::tr("Datum wie 30.12.2026 oder nur 30.12, das Jahr ergänzt Mindfrei"));
                let other = other.as_deref();
                let (min, max) = if end { (other, None) } else { (None, other) };
                (r, DatePicker { day: day.as_deref(), near: other, min, max, clear: true }.show(ui))
            })
            .inner;
        if focus {
            r.request_focus();
        }
        if r.changed() {
            self.date_typing = None;
            // Ein vollständig getipptes Datum gleich übernehmen, alles andere beim Verlassen des Feldes
            let end_of_text = egui::TextEdit::load_state(ui.ctx(), r.id).and_then(|s| s.cursor.char_range()).is_none_or(|c| c.primary.index.0 >= v.chars().count());
            if !date_complete(&v, end_of_text) || self.exec("node.task", json!({"id": id, if end { "end" } else { "start" }: v})).is_none() {
                self.date_typing = Some(DateTyping { id, end, text: v, field: r.id });
            }
        }
        if r.lost_focus() {
            self.flush_date();
        }
        if let Some(p) = picked {
            // der Kalender ersetzt, was gerade getippt wird
            self.date_typing = None;
            let day = if let Picked::Day(d) = p { Some(d) } else { None };
            self.exec("node.task", json!({"id": id, if end { "end" } else { "start" }: day}));
        }
    }

    /// Getipptes Datum übernehmen; bei einem Fehler nennt die Statuszeile den Grund (ungültig, Ende
    /// vor Start).
    pub(super) fn flush_date(&mut self) {
        let Some(t) = self.date_typing.take() else { return };
        if self.s.map.nodes.get(t.id).is_some_and(|n| n.alive) {
            self.exec("node.task", json!({"id": t.id, if t.end { "end" } else { "start" }: t.text}));
        }
    }

    /// Ist das Feld nicht mehr aktiv (anderer Punkt gewählt, Seitenleiste zu), gilt das Getippte.
    pub(super) fn flush_left_date(&mut self, ctx: &egui::Context) {
        if self.date_typing.as_ref().is_some_and(|t| !ctx.memory(|m| m.has_focus(t.field))) {
            self.flush_date();
        }
    }
}

/// Textfeld für ein Datum. Fehlt das Jahr, zeigt es blass, welches `full` ergänzt.
pub(super) fn date_edit(ui: &mut egui::Ui, edit: egui::TextEdit<'_>, full: impl Fn(&str) -> Option<String>) -> egui::Response {
    let out = edit.show(ui);
    let text = out.galley.text().to_string();
    if normalize_date(&text).is_none() {
        if let Some(ghost) = full(&text).and_then(|d| missing_year(&text, &d)) {
            let at = out.galley_pos + vec2(out.galley.size().x, 0.0);
            let font = egui::TextStyle::Body.resolve(ui.style());
            ui.painter().with_clip_rect(out.response.rect.intersect(ui.clip_rect())).text(at, egui::Align2::LEFT_TOP, ghost, font, ui.visuals().weak_text_color());
        }
    }
    out.response.response
}

/// Was hinter dem Getippten fehlt: „30.12“ + „.2026“, „3012“ + „2026“.
fn missing_year(text: &str, iso: &str) -> Option<String> {
    let year = iso.get(..4)?;
    let text = text.trim();
    let sep = text.chars().find(|c| !c.is_ascii_digit());
    Some(match sep {
        Some(c) if !text.ends_with(c) => format!("{c}{year}"),
        _ => year.to_string(),
    })
}

/// Ist das getippte Datum fertig? Teilweise Eingaben wie „2026-12-3“ (auf dem Weg zu 2026-12-30),
/// „30.12“ (auf dem Weg zu 30.12.2027) oder „3.12.2026“ mit der Schreibmarke hinter der 3 (auf dem
/// Weg zu 30.12.2026) sollen nicht schon gespeichert werden.
fn date_complete(t: &str, end_of_text: bool) -> bool {
    let t = t.trim();
    let parts: Vec<&str> = t.split(['-', '.', '/']).collect();
    let full = match parts[..] {
        [one] => one.len() == 8,
        [a, b, c] if a.len() == 4 => b.len() == 2 && c.len() == 2,
        [a, b, c] => c.len() == 4 && (end_of_text || a.len() == 2 && b.len() == 2),
        _ => false,
    };
    full && normalize_date(t).is_some()
}
