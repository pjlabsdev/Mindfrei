//! AutoKorrektur beim Schreiben im Punkt, in jeder Ansicht. Strg+Z gleich danach stellt wieder her,
//! was getippt wurde, und lässt es dann so.

use super::*;
use egui::text::{CCursor, CCursorRange};
use egui::text_edit::TextEditState;
use mindfrei_core::autocorrect::own::{self, Own};
use mindfrei_core::autocorrect::{after_typing, at_end, Quotes, Rules};

/// So viele Zeichen in einem Bild gelten noch als getippt, nicht als eingefügt.
const TYPED: usize = 3;

#[derive(Default)]
pub(super) struct AutoFix {
    node: Option<NodeId>,
    /// Text im letzten Bild
    seen: String,
    /// am Ende wurde getippt, das letzte Wort ist noch nicht geprüft
    open_word: bool,
    /// letzte Ersetzung: Text und Schreibmarke davor, Text danach
    last: Option<(String, usize, String)>,
    /// was mit Strg+Z zurückkam, wird hier nicht noch einmal ersetzt
    declined: Vec<String>,
}

fn byte_at(text: &str, chars: usize) -> usize {
    text.char_indices().nth(chars).map_or(text.len(), |(i, _)| i)
}

impl Mindfrei {
    fn auto_rules<'a>(&self, own: &'a Own) -> Rules<'a> {
        Rules { symbols: self.beh.auto_symbols, capitals: self.beh.auto_capitals, quotes: self.beh.auto_quotes.then(|| Quotes::of(&self.spell_lang())), own: Some(own) }
    }

    /// Am Ende jedes Bildes: Kam gerade ein Zeichen dazu, die Stelle davor prüfen.
    pub(super) fn auto_correct(&mut self, ctx: &egui::Context) {
        let Some(e) = &self.edit else {
            if self.auto_fix.node.is_some() {
                self.auto_fix = AutoFix::default();
            }
            return;
        };
        if self.auto_fix.node != Some(e.id) {
            // lostippen beginnt mit dem ersten Zeichen: Das ist schon getippt
            self.auto_fix = AutoFix { node: Some(e.id), seen: e.text.clone(), open_word: e.text.chars().count() == 1, ..Default::default() };
            return;
        }
        if e.text == self.auto_fix.seen {
            return;
        }
        let field = ctx.memory(|m| m.focused());
        let at = field.and_then(|f| TextEditState::load(ctx, f)).and_then(|s| s.cursor.char_range()).filter(|r| r.is_empty()).map(|r| usize::from(r.primary.index));
        let (Some(field), Some(at)) = (field, at) else {
            self.auto_fix.seen.clone_from(&e.text);
            return;
        };
        let end = byte_at(&e.text, at);
        let new = e.text.chars().count().saturating_sub(self.auto_fix.seen.chars().count());
        let start = byte_at(&e.text, at.saturating_sub(new));
        let typed = (1..=TYPED).contains(&new) && self.auto_fix.seen == format!("{}{}", &e.text[..start], &e.text[end..]);
        self.auto_fix.open_word = typed && end == e.text.len();
        let fix = if typed { after_typing(&e.text, end, self.auto_rules(&own::load())) } else { None };
        if let Some(fix) = fix.filter(|f| !self.auto_fix.declined.iter().any(|d| *d == e.text[f.range.clone()])) {
            let before = e.text.clone();
            let mut text = e.text.clone();
            text.replace_range(fix.range.clone(), &fix.with);
            // die Schreibmarke bleibt hinter dem, was sie vor sich hatte
            let to = (at + fix.with.chars().count()).saturating_sub(before[fix.range].chars().count());
            self.auto_fix.last = Some((before, at, text.clone()));
            self.put_whole(ctx, field, text, to);
        } else {
            self.auto_fix.last = None;
        }
        if let Some(e) = &self.edit {
            self.auto_fix.seen.clone_from(&e.text);
        }
    }

    /// Strg+Z direkt nach einer Ersetzung; `true`, wenn es ihr galt.
    pub(super) fn undo_auto_fix(&mut self, ctx: &egui::Context) -> bool {
        let Some(e) = &self.edit else { return false };
        let Some((before, at, _)) = self.auto_fix.last.clone().filter(|l| l.2 == e.text) else { return false };
        let Some(field) = ctx.memory(|m| m.focused()) else { return false };
        // die ersetzte Stelle steht vor der Schreibmarke
        if let Some(f) = after_typing(&before, byte_at(&before, at), self.auto_rules(&own::load())) {
            self.auto_fix.declined.push(before[f.range].to_string());
        }
        self.auto_fix.last = None;
        self.auto_fix.seen.clone_from(&before);
        self.put_whole(ctx, field, before, at);
        true
    }

    /// Beim Übernehmen das letzte Wort prüfen.
    pub(super) fn auto_finish(&self, id: NodeId, text: &mut String) {
        let auto = &self.auto_fix;
        if auto.node != Some(id) || !auto.open_word {
            return;
        }
        if let Some(f) = at_end(text, self.auto_rules(&own::load())).filter(|f| !auto.declined.iter().any(|d| *d == text[f.range.clone()])) {
            text.replace_range(f.range, &f.with);
        }
    }

    pub(super) fn put_whole(&mut self, ctx: &egui::Context, field: egui::Id, text: String, cursor: usize) {
        if let Some(e) = &mut self.edit {
            e.text = text;
        }
        if let Some(mut state) = TextEditState::load(ctx, field) {
            state.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(cursor))));
            state.store(ctx, field);
        }
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests;
