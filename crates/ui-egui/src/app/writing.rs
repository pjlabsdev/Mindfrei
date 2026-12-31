//! Tasten beim Schreiben: Schriftschnitt, Größe, Ausrichtung und Link wie in Word.

use super::*;

pub(super) mod again;

/// Tasten, mit denen egui in Textfeldern Text löscht (Strg+U: alles bis zum Zeilenanfang, Strg+K: bis
/// zum Zeilenende, Strg+W: ein Wort, Strg+H: ein Zeichen, auch mit Umschalt). In Word heißen sie Unterstrichen, Link,
/// Schließen und Ersetzen. Auf dem Mac gehört Ctrl+Taste dem System und bleibt.
const DELETING: [Key; 4] = [Key::U, Key::K, Key::W, Key::H];

/// Dieselben Tasten wie bei einem ausgewählten Punkt.
pub(super) const KEYS: [(Modifiers, Key, &str); 13] = {
    let cmd = Modifiers::COMMAND;
    let shift_cmd = Modifiers { shift: true, ..Modifiers::COMMAND };
    [
        (cmd, Key::B, "node.bold"),
        (cmd, Key::I, "node.italic"),
        (cmd, Key::U, "node.underline"),
        (shift_cmd, Key::W, group::WORDS_ONLY),
        (cmd, Key::K, "node.link"),
        (shift_cmd, Key::Period, "font.bigger"),
        (shift_cmd, Key::Comma, "font.smaller"),
        (cmd, Key::CloseBracket, "font.biggerPt"),
        (cmd, Key::OpenBracket, "font.smallerPt"),
        (cmd, Key::L, "align.left"),
        (cmd, Key::E, "align.center"),
        (cmd, Key::R, "align.right"),
        (shift_cmd, Key::E, "track.set"),
    ]
};

const MAC: bool = cfg!(target_os = "macos");

/// Neuer Kommentar: Strg+Alt+M, auf dem Mac wie in Word auch ⌥⌘A.
pub(super) fn comment_key(ctx: &egui::Context) -> bool {
    let m = Modifiers::COMMAND | Modifiers::ALT;
    ctx.input_mut(|i| exact::take(i, m, Key::M) || (MAC && exact::take(i, m, Key::A)))
}

/// Kennung des Eingabefelds am Punkt in der Mindmap.
pub(super) fn topic_field() -> egui::Id {
    egui::Id::unique("pj_topic_text")
}

/// Setzt die Schreibmarke im Feld `id`: auf `sel`, sonst ans Ende von `text`. egui merkte sich sonst die
/// Stelle aus dem zuvor bearbeiteten Punkt.
pub(super) fn put_caret(ctx: &egui::Context, id: egui::Id, sel: Option<std::ops::Range<usize>>, text: &str) {
    let end = text.chars().count();
    let at = |i: usize| egui::text::CCursor::new(i.min(end));
    let sel = sel.unwrap_or(end..end);
    let mut state = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
    state.cursor.set_char_range(Some(egui::text::CCursorRange::two(at(sel.start), at(sel.end))));
    state.store(ctx, id);
}

impl Mindfrei {
    /// Wer auf einer Karte schreibt, hat dieselben Tasten wie im Punkt auf der Map: Für `f` gilt ihr Text
    /// als der des Punkts, danach gehört er wieder der Karte.
    pub(super) fn on_card(&mut self, f: impl FnOnce(&mut Self)) {
        let board = |v| matches!(v, View::Kanban | View::Brainstorm);
        let Some((id, text, focus)) = self.board.edit.take_if(|_| self.edit.is_none() && board(self.view)) else { return f(self) };
        let created = self.s.map.nodes.get(id).is_some_and(|n| n.text.is_empty());
        self.edit = Some(Edit { id, text, focus, created });
        f(self);
        if let Some(e) = self.edit.take_if(|e| e.id == id && board(self.view)) {
            self.board.edit = Some((id, e.text, e.focus));
        }
    }

    /// Während im Punkt geschrieben wird: Schrift ändern, ohne das Schreiben zu beenden; ⌘K
    /// übernimmt den Text und führt zum Link.
    pub(super) fn writing_keys(&mut self, ctx: &egui::Context) {
        if self.label_edit.is_some() {
            return self.label_keys(ctx);
        }
        if self.edit.is_none() {
            return;
        }
        self.space_before_paste(ctx);
        // gilt dem, was die AutoKorrektur eben ersetzt hat; sonst gehört Strg+Z dem Textfeld
        if ctx.input(|i| i.modifiers.matches_exact(Modifiers::COMMAND) && i.key_pressed(Key::Z)) && self.undo_auto_fix(ctx) {
            ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z));
        }
        for (m, k, id) in KEYS {
            if ctx.input_mut(|i| exact::take(i, m, k)) {
                self.run_while_writing(id);
            }
        }
        if let Some(id) = shortcuts::word::one_point(ctx) {
            self.run_while_writing(id);
        }
        // AltGr meldet Windows als Strg+Alt: AltGr+M schreibt auf deutschen Tastaturen ein µ
        let types = ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Text(_))));
        if (MAC || !types) && comment_key(ctx) {
            self.run("node.commentEdit");
        }
    }

    /// Ergänzt vor eingefügtem Text das Leerzeichen, das hinter dem Satzende davor fehlt.
    fn space_before_paste(&self, ctx: &egui::Context) {
        let Some(e) = self.edit.as_ref().filter(|_| self.beh.paste_spacing) else { return };
        if !ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Paste(_)))) {
            return;
        }
        let state = ctx.memory(|m| m.focused()).and_then(|f| egui::text_edit::TextEditState::load(ctx, f));
        let Some(at) = state.and_then(|s| s.cursor.char_range()).map(|r| usize::from(r.primary.index).min(usize::from(r.secondary.index))) else { return };
        let before: String = e.text.chars().take(at).collect();
        ctx.input_mut(|i| {
            if let Some(egui::Event::Paste(t)) = i.events.iter_mut().find(|e| matches!(e, egui::Event::Paste(_))) {
                if mindfrei_core::autocorrect::space_missing(&before, t) {
                    t.insert(0, ' ');
                }
            }
        });
    }

    pub(super) fn run_while_writing(&mut self, id: &str) {
        let Some(Edit { id: node, text, created, .. }) = self.edit.as_ref().filter(|_| id != "node.link") else {
            self.commit_edit();
            return self.run(id);
        };
        let (node, text, created) = (*node, text.clone(), *created);
        if created || id == "track.set" {
            // sonst nähme das Zurücknehmen der Schrift den eben getippten Text mit, und die Nachverfolgung
            // hielte fest, was vor dem Einschalten geschrieben war
            self.commit_edit();
        }
        // Befehle übernehmen sonst zuerst den Text und beenden damit das Schreiben
        self.edit = None;
        self.run(id);
        if self.edit.is_none() && self.alive(node) {
            let created = created && text.trim().is_empty();
            self.edit = Some(Edit { id: node, text, focus: false, created });
        }
    }

    /// Was von den Tasten übrig ist, darf in keinem Textfeld Text löschen.
    pub(super) fn spare_text(&self, ctx: &egui::Context) {
        if cfg!(target_os = "macos") || !ctx.text_edit_focused() {
            return;
        }
        for k in DELETING {
            ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, k));
        }
    }
}

#[cfg(test)]
mod tests;
