//! Tasten beim Schreiben, die in Word anders wirken als in egui: Sprung zum nächsten Wort und Absatz,
//! Wort löschen, Sonderzeichen. Dazu die Buchstaben, mit denen Word die Frage nach dem Speichern annimmt.

use super::*;
use egui::text::{CCursor, CCursorRange};
use egui::text_edit::TextEditState;

const MAC: bool = cfg!(target_os = "macos");
/// Zeichencode wie mit Alt+X in Word; auf dem Mac schreibt ⌥X ein Zeichen, dort ist es ⌃X
const CODE: Modifiers = if MAC { Modifiers { ctrl: true, ..Modifiers::NONE } } else { Modifiers::ALT };

/// Art eines Zeichens: Sprünge halten an jedem Wechsel, Leerraum gehört zum Wort davor.
fn kind(c: char) -> u8 {
    if c.is_whitespace() {
        0
    } else if c.is_alphanumeric() || matches!(c, '_' | '\'' | '’') {
        1
    } else {
        2
    }
}

/// Anfang des nächsten Worts hinter `at`; am Zeilenende die nächste Zeile.
fn next_word(text: &[char], at: usize) -> usize {
    let Some(&c) = text.get(at) else { return text.len() };
    if c == '\n' {
        return at + 1;
    }
    let mut i = at;
    while i < text.len() && kind(c) != 0 && kind(text[i]) == kind(c) {
        i += 1;
    }
    while i < text.len() && text[i] != '\n' && kind(text[i]) == 0 {
        i += 1;
    }
    i
}

/// Das Wort an der Stelle `at`; auf Leerraum nur die Stelle selbst.
fn word_at(text: &[char], at: usize) -> std::ops::Range<usize> {
    let Some(k) = text.get(at).map(|&c| kind(c)).filter(|&k| k != 0) else { return at..at };
    let start = text[..at].iter().rposition(|&c| kind(c) != k).map_or(0, |i| i + 1);
    let end = text[at..].iter().position(|&c| kind(c) != k).map_or(text.len(), |i| at + i);
    start..end
}

/// Anfang des Absatzes, steht die Schreibmarke schon dort, der des vorigen.
fn paragraph_up(text: &[char], at: usize) -> usize {
    let start = |at: usize| text[..at].iter().rposition(|&c| c == '\n').map_or(0, |i| i + 1);
    match start(at.min(text.len())) {
        s if s == at && at > 0 => start(at - 1),
        s => s,
    }
}

/// Anfang des nächsten Absatzes, im letzten das Ende.
fn paragraph_down(text: &[char], at: usize) -> usize {
    text.iter().skip(at).position(|&c| c == '\n').map_or(text.len(), |i| at + i + 1)
}

/// Der Satz an der Stelle `at` samt dem Leerraum dahinter.
fn sentence_at(text: &str, at: usize) -> std::ops::Range<usize> {
    let (mut start, mut end) = (0, 0);
    for s in crate::more::sentences(text) {
        // der Leerraum davor gehört zum vorigen Satz
        let next = end + s.chars().take_while(|c| c.is_whitespace()).count();
        end += s.chars().count();
        if next > at && next < end {
            return start..next;
        }
        if next < end {
            start = next;
        }
    }
    start..end
}

/// Klick mit Strg (Mac: ⌘) in das Textfeld `r` wählt wie in Word den ganzen Satz.
pub(in crate::app) fn pick_sentence(ui: &egui::Ui, r: &egui::Response, text: &str) {
    if !r.clicked() || r.double_clicked() || !ui.input(|i| i.modifiers.command_only()) {
        return;
    }
    let Some(mut state) = TextEditState::load(ui.ctx(), r.id) else { return };
    let Some(at) = state.cursor.char_range().map(|c| usize::from(c.primary.index)) else { return };
    let s = sentence_at(text, at);
    state.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(s.start), CCursor::new(s.end))));
    state.store(ui.ctx(), r.id);
    ui.ctx().request_repaint();
}

/// Sonderzeichen auf Strg+Alt; auf dem Mac liegen sie auf der Wahltaste und kommen vom System.
const SIGNS: [(Key, &str); 3] = [(Key::R, "®"), (Key::T, "™"), (Key::Period, "…")];

impl Mindfrei {
    /// Wort des Punkts `id` unter dem Zeiger, als Bereich in seinem Text.
    pub(in crate::app) fn word_under(&self, ui: &egui::Ui, layout: &Layout, id: NodeId, at: Pos2) -> Option<std::ops::Range<usize>> {
        let map = &self.s.map;
        let depth = layout.get(id)?.depth;
        // die Schriftgröße kürzt sich heraus, nur das Verhältnis der Breiten zählt
        let font = draw::with_node_font(map, id, || FontId::new(draw::node_font(map, id, depth), family(draw::is_bold(map, id, depth))));
        let _spaced = draw::Spaced::new(draw::node_lettering(map, id, depth));
        let within = |line: &str, part: f32| {
            let g = crate::app::fonts_rt::spaced_galley(ui.painter(), line, font.clone());
            let x = part * g.size().x;
            let ends = (0..=line.chars().count()).map(|i| g.pos_from_cursor(CCursor::new(i)).left());
            ends.skip(1).take_while(|&end| end <= x).count()
        };
        let text = &map.nodes[id].text;
        let i = draw::char_at(at, id, text, within)?;
        Some(word_at(&text.chars().collect::<Vec<_>>(), i))
    }

    /// Am Ende jedes Bildes: Text des Felds merken, in dem geschrieben wird. egui meldet ihn beim
    /// Betreten, beim Ändern und beim Auswählen.
    pub(in crate::app) fn remember_field(&mut self, ctx: &egui::Context) {
        let Some(id) = ctx.memory(|m| m.focused()) else {
            self.field_text = None;
            return;
        };
        let new = ctx.output(|o| o.events.iter().rev().find_map(|e| e.widget_info().current_text_value.clone()));
        match (&mut self.field_text, new) {
            (_, Some(t)) => self.field_text = Some((id, t)),
            (Some((was, _)), None) if *was != id => self.field_text = None,
            _ => {}
        }
    }

    /// Vor den Feldern: Tasten, die sonst egui auf seine Art behandelt.
    pub(super) fn text_keys(&mut self, ctx: &egui::Context) {
        let Some(id) = ctx.memory(|m| m.focused()) else { return };
        let text = match (&self.edit, &self.field_text) {
            (Some(e), _) => &e.text,
            (None, Some((f, t))) if *f == id => t,
            _ => return,
        };
        let Some(mut state) = TextEditState::load(ctx, id) else { return };
        let Some(range) = state.cursor.char_range() else { return };
        let text: Vec<char> = text.chars().collect();
        let at = usize::from(range.primary.index).min(text.len());
        let mut go = None;
        ctx.input_mut(|i| {
            let cmd = Modifiers::COMMAND;
            for (shift, extend) in [(Modifiers::NONE, false), (Modifiers::SHIFT, true)] {
                // auf dem Mac geht ⌘→ zum Zeilenende, und ⌥→ hält wie überall am Mac hinter dem Wort
                if !MAC && exact::take(i, cmd | shift, Key::ArrowRight) {
                    go = Some((next_word(&text, at), extend));
                }
                if exact::take(i, cmd | shift, Key::ArrowUp) {
                    go = Some((paragraph_up(&text, at), extend));
                }
                if exact::take(i, cmd | shift, Key::ArrowDown) {
                    go = Some((paragraph_down(&text, at), extend));
                }
            }
            // geschützter Bindestrich
            if exact::take(i, cmd | Modifiers::SHIFT, Key::Minus) {
                i.events.retain(|e| !matches!(e, egui::Event::Text(_)));
                i.events.push(egui::Event::Text("\u{2011}".into()));
            }
            if MAC {
                return;
            }
            // Strg+Entf nimmt wie in Word auch den Leerraum bis zum nächsten Wort mit
            if range.is_empty() && exact::take(i, cmd, Key::Delete) {
                go = Some((next_word(&text, at), true));
                i.events.push(egui::Event::Key { key: Key::Delete, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
            }
            for (k, sign) in SIGNS {
                if exact::take(i, cmd | Modifiers::ALT, k) {
                    i.events.retain(|e| !matches!(e, egui::Event::Text(_)));
                    i.events.push(egui::Event::Text(sign.into()));
                }
            }
            // geschütztes Leerzeichen
            if exact::take(i, cmd | Modifiers::SHIFT, Key::Space) {
                i.events.retain(|e| !matches!(e, egui::Event::Text(_)));
                i.events.push(egui::Event::Text("\u{a0}".into()));
            }
        });
        if self.edit.is_some() && ctx.input_mut(|i| exact::take(i, CODE, Key::X)) {
            ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Text(_))));
            self.swap_code(ctx, id, range);
            return;
        }
        // auf deutschen Tastaturen liegt „+“ dort, wo sonst „]“ ist
        let raise = |i: &mut egui::InputState| [Key::Plus, Key::Equals, Key::CloseBracket].into_iter().any(|k| exact::take(i, Modifiers::COMMAND | Modifiers::SHIFT, k));
        if self.edit.is_some() && ctx.input_mut(raise) {
            self.raise_text(ctx, id, range);
            return;
        }
        if self.edit.is_some() && ctx.input_mut(|i| exact::take(i, Modifiers::SHIFT, Key::F3)) {
            self.turn_case(ctx, id, range);
            return;
        }
        if let Some((to, extend)) = go {
            let to = CCursor::new(to);
            let range = if extend { CCursorRange { primary: to, ..range } } else { CCursorRange::one(to) };
            state.cursor.set_char_range(Some(range));
            state.store(ctx, id);
            ctx.request_repaint();
        }
    }

    /// Ziffern der Auswahl hochstellen, noch einmal hebt es auf; ohne Auswahl wie bei Fett im ganzen Punkt.
    fn raise_text(&mut self, ctx: &egui::Context, field: egui::Id, range: CCursorRange) {
        use crate::more::{script_mode, script_text};
        let Some(e) = &self.edit else { return };
        let sel = range.as_sorted_char_range();
        let (from, to) = if range.is_empty() { (0, usize::MAX) } else { (sel.start.into(), sel.end.into()) };
        let chars: Vec<char> = e.text.chars().collect();
        let to = to.min(chars.len());
        let part: String = chars[from..to].iter().collect();
        let mode = if script_mode(&part) == "super" { "normal" } else { "super" };
        let Some(new) = script_text(&part, mode).filter(|n| *n != part) else { return };
        let text = chars[..from].iter().collect::<String>() + &new + &chars[to..].iter().collect::<String>();
        self.put_whole(ctx, field, text, range.primary.index.into());
        // ein Zeichen bleibt ein Zeichen: dieselbe Auswahl gilt weiter
        if let Some(mut state) = TextEditState::load(ctx, field) {
            state.cursor.set_char_range(Some(range));
            state.store(ctx, field);
        }
    }

    /// Umschalt+F3 beim Schreiben: Schreibweise der Auswahl, sonst des Worts an der Schreibmarke.
    fn turn_case(&mut self, ctx: &egui::Context, field: egui::Id, range: CCursorRange) {
        let Some(e) = &self.edit else { return };
        let chars: Vec<char> = e.text.chars().collect();
        let at = usize::from(range.primary.index).min(chars.len());
        let sel = range.as_sorted_char_range();
        let part = if range.is_empty() {
            // am Ende des Worts gehört die Schreibmarke noch dazu
            Some(word_at(&chars, at)).filter(|w| !w.is_empty() && kind(chars[at]) == 1).unwrap_or_else(|| word_at(&chars, at.saturating_sub(1)))
        } else {
            usize::from(sel.start).min(chars.len())..usize::from(sel.end).min(chars.len())
        };
        let old: String = chars[part.clone()].iter().collect();
        let Some(new) = crate::engine::change_case(&old, word::next_case(&old)).filter(|n| *n != old) else { return };
        let text = chars[..part.start].iter().collect::<String>() + &new + &chars[part.end..].iter().collect::<String>();
        self.put_whole(ctx, field, text, at);
        // die Auswahl bleibt, für den nächsten Druck
        let end = part.start + new.chars().count();
        if let Some(mut state) = TextEditState::load(ctx, field).filter(|_| !range.is_empty()) {
            state.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(part.start), CCursor::new(end))));
            state.store(ctx, field);
        }
    }

    /// Alt+X wie in Word: Nummer vor der Schreibmarke (oder Auswahl) in ihr Zeichen und zurück.
    fn swap_code(&mut self, ctx: &egui::Context, field: egui::Id, range: CCursorRange) {
        use mindfrei_core::charcode;
        let Some(e) = &self.edit else { return };
        let byte = |n: usize| e.text.char_indices().nth(n).map_or(e.text.len(), |(i, _)| i);
        let chars = range.as_sorted_char_range();
        let (from, to) = (byte(chars.start.into()), byte(chars.end.into()));
        let fix = if from == to { charcode::before(&e.text, to).map(|f| (f.range, f.with)) } else { charcode::swapped(&e.text[from..to]).map(|w| (from..to, w)) };
        let Some((at, with)) = fix else { return self.refuse(Some("Zeichencode"), "Vor der Schreibmarke steht kein Zeichen und keine Nummer wie 20AC") };
        let mut text = e.text.clone();
        let cursor = text[..at.start].chars().count() + with.chars().count();
        text.replace_range(at, &with);
        self.put_whole(ctx, field, text, cursor);
    }

    /// „Änderungen speichern?“ mit der Tastatur: S und N, in jeder Sprache der Anfangsbuchstabe von
    /// „Speichern“ und N; auf dem Mac ⌘D wie in Word oder ⌘⌫ wie im System für „Nicht speichern“.
    pub(in crate::app) fn save_answer(ctx: &egui::Context) -> Option<Decision> {
        if MAC {
            let not = ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::D) || i.consume_key(Modifiers::COMMAND, Key::Backspace));
            return not.then_some(Decision::Discard);
        }
        let first = crate::i18n::tr("Speichern").chars().next().map(|c| c.to_uppercase().to_string());
        let save = first.and_then(|c| Key::from_name(&c));
        let pressed = |k: Key| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, k) || i.consume_key(Modifiers::ALT, k));
        if save.is_some_and(pressed) {
            Some(Decision::Accept)
        } else if pressed(Key::N) {
            Some(Decision::Discard)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests;
