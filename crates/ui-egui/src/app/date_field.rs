//! Datumsfelder: jede Schreibweise, und das Jahr darf fehlen. Das ergänzte Jahr steht blass hinter
//! dem getippten Text und gilt, sobald das Feld verlassen wird (Tab, Enter, Klick daneben).

use super::date_picker::{DatePicker, Picked, BUTTON_W};
use super::*;
use crate::model::{complete_task_date, normalize_date, today_day};

/// Welches Datum einer Aufgabe ein Feld zeigt.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum TaskDate {
    Start,
    End,
    /// der Tag eines Meilensteins, zugleich Start und Ende
    Milestone,
}

impl TaskDate {
    /// Gespeichertes Datum; ein Meilenstein steht wie seine Raute am Ende.
    fn stored(self, n: &crate::model::Node) -> Option<&str> {
        let (start, end) = (n.attr(crate::model::TASK_START), n.attr(crate::model::TASK_END));
        match self {
            TaskDate::Start => start,
            TaskDate::End => end,
            TaskDate::Milestone => end.or(start),
        }
    }

    /// Getipptes Datum mit ergänztem Jahr (JJJJ-MM-TT).
    fn complete(self, n: &crate::model::Node, v: &str) -> Option<String> {
        if self != TaskDate::Milestone {
            return complete_task_date(n, self == TaskDate::End, v, today_day());
        }
        // nur der bisherige Tag zählt, kein Zeitraum
        let mut one = crate::model::Node::new("");
        one.set_attr(crate::model::TASK_START, self.stored(n));
        complete_task_date(&one, false, v, today_day())
    }

    /// Parameter für `node.task`; `None` löscht das Datum.
    fn params(self, day: Option<&str>) -> serde_json::Value {
        match self {
            TaskDate::Start => json!({"start": day}),
            TaskDate::End => json!({"end": day}),
            TaskDate::Milestone => json!({"start": day, "end": day}),
        }
    }
}

/// Datum einer Aufgabe, das gerade getippt wird und noch nicht übernommen ist.
pub(super) struct DateTyping {
    /// alle ausgewählten Punkte, der erste zuerst
    ids: Vec<NodeId>,
    what: TaskDate,
    text: String,
    field: egui::Id,
}

impl Mindfrei {
    /// Datumsfeld einer Aufgabe mit Kalender-Knopf.
    pub(super) fn task_date_field(&mut self, ui: &mut egui::Ui, id: NodeId, what: TaskDate, focus: bool) {
        let ids = self.targets();
        let typed = self.date_typing.as_ref().filter(|t| t.ids == ids && t.what == what).map(|t| t.text.clone());
        // verschiedene Daten: Das Feld bleibt leer, eine Eingabe gilt für alle
        let common = self.common(|a, i| what.stored(&a.s.map.nodes[i]).unwrap_or("").to_string());
        let hint = crate::i18n::tr(if common.is_some() { "TT.MM.JJJJ" } else { "verschieden" });
        let n = &self.s.map.nodes[id];
        let mut v = typed.unwrap_or_else(|| crate::i18n::date(&common.unwrap_or_default()));
        let day = what.complete(n, &v);
        let salt = match what {
            TaskDate::Start => crate::model::TASK_START,
            TaskDate::End => crate::model::TASK_END,
            TaskDate::Milestone => crate::model::P_MILESTONE,
        };
        let edit = egui::TextEdit::singleline(&mut v)
            .id(ui.make_persistent_id(("pj_task_date", id, salt)))
            .hint_text(hint)
            .desired_width(ui.available_width() - BUTTON_W);
        let other = match what {
            TaskDate::Start => TaskDate::End.stored(n),
            TaskDate::End => TaskDate::Start.stored(n),
            TaskDate::Milestone => None,
        }
        .and_then(normalize_date);
        let (r, picked) = ui
            .horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let r = date_edit(ui, edit, |v| what.complete(n, v)).on_hover_text(crate::i18n::tr("Datum wie 30.12.2026 oder nur 30.12, das Jahr ergänzt Mindfrei"));
                let other = other.as_deref();
                let (min, max) = if what == TaskDate::End { (other, None) } else { (None, other) };
                (r, DatePicker { day: day.as_deref(), near: other, min, max, clear: true }.show(ui))
            })
            .inner;
        super::inspector::land(ui, &r, focus, 0.0);
        if r.changed() {
            self.date_typing = None;
            // Ein vollständig getipptes Datum gleich übernehmen, alles andere beim Verlassen des Feldes
            let end_of_text = egui::TextEdit::load_state(ui.ctx(), r.id).and_then(|s| s.cursor.char_range()).is_none_or(|c| c.primary.index.0 >= v.chars().count());
            if !date_complete(&v, end_of_text) || !self.exec_for(&ids, "node.task", what.params(Some(&v))) {
                self.date_typing = Some(DateTyping { ids, what, text: v, field: r.id });
            }
        }
        if r.lost_focus() {
            self.flush_date();
        }
        if let Some(p) = picked {
            // der Kalender ersetzt, was gerade getippt wird
            self.date_typing = None;
            let day = if let Picked::Day(d) = p { Some(d) } else { None };
            let ids = self.targets();
            self.exec_for(&ids, "node.task", what.params(day.as_deref()));
        }
    }

    /// Getipptes Datum übernehmen; bei einem Fehler nennt die Statuszeile den Grund (ungültig, Ende
    /// vor Start).
    pub(super) fn flush_date(&mut self) {
        self.flush_shared();
        let Some(t) = self.date_typing.take() else { return };
        let ids: Vec<NodeId> = t.ids.into_iter().filter(|&i| self.s.map.nodes.get(i).is_some_and(|n| n.alive)).collect();
        let Some(n) = ids.first().map(|&i| &self.s.map.nodes[i]) else { return };
        // beim Meilenstein gilt das blass gezeigte Jahr für Start und Ende
        let full = if t.what == TaskDate::Milestone { t.what.complete(n, &t.text) } else { None };
        self.exec_for(&ids, "node.task", t.what.params(Some(full.as_deref().unwrap_or(&t.text))));
    }

    /// Ist das Feld nicht mehr aktiv (anderer Punkt gewählt, Seitenleiste zu), gilt das Getippte.
    pub(super) fn flush_left_date(&mut self, ctx: &egui::Context) {
        self.flush_left_shared(ctx);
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
