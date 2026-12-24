//! Tasten im Protokoll. Kürzel und Tasten mit Funktion stehen einzeln da. Getipptes und eine
//! gehaltene Taste sind je eine Handlung vom ersten Zeichen bis zur Pause; was jemand tippt, steht
//! nie dabei, nur wohin.

use super::*;
use egui::{Event, ImeEvent};

/// so viele Sekunden ohne Taste, dann ist Getipptes zu Ende
const PAUSE: f64 = 0.7;

/// Getipptes oder eine gehaltene Taste. Was gleich heißt, gehört zu derselben Handlung.
pub(super) struct Run {
    what: String,
    last: f64,
    /// Getipptes heißt nach dem Feld, und das steht erst am Ende des ersten Bilds fest: Auf der
    /// Mindmap öffnet es der erste Buchstabe
    named: bool,
}

impl Run {
    /// Ab wann es zu Ende ist, wenn nichts mehr kommt.
    pub(super) fn end(&self) -> f64 {
        self.last + PAUSE
    }
}

/// Was in einem Bild auf der Tastatur geschah.
#[derive(PartialEq, Debug)]
pub(super) enum Keys {
    Pressed(String),
    Held(String),
    Text,
}

/// Name einer Taste mit ihren Zusatztasten, wie er in der Oberfläche steht.
fn name(m: Modifiers, key: Key) -> String {
    let mut s = String::new();
    for (on, sign) in [(m.command || m.ctrl, "⌘"), (m.alt, "⌥"), (m.shift, "⇧")] {
        if on {
            // einzeln übersetzt, damit jede Reihenfolge der Zusatztasten stimmt
            s.push_str(&crate::app::keys(sign));
        }
    }
    s + match key {
        Key::ArrowUp => "↑",
        Key::ArrowDown => "↓",
        Key::ArrowLeft => "←",
        Key::ArrowRight => "→",
        Key::Escape => tr("Esc"),
        Key::Enter => tr("Enter"),
        Key::Tab => tr("Tab"),
        Key::Space => tr("Leertaste"),
        Key::Backspace => tr("Rücktaste"),
        Key::Delete => tr("Entf"),
        Key::Insert => tr("Einfg"),
        Key::Home => tr("Pos1"),
        Key::End => tr("Ende"),
        Key::PageUp => tr("Bild auf"),
        Key::PageDown => tr("Bild ab"),
        k => k.name(),
    }
}

/// `field`: Es wird in ein Feld geschrieben. Dort löschen und bewegen viele Tasten nur Text.
pub(super) fn read(i: &egui::InputState, field: bool) -> Option<Keys> {
    let events = &i.raw.events;
    let mac = cfg!(target_os = "macos");
    let text = events.iter().any(|e| matches!(e, Event::Text(t) | Event::Ime(ImeEvent::Commit(t)) if field && !t.is_empty() || !t.trim().is_empty()));
    let (mut out, mut held, mut erased): (Vec<(String, usize)>, _, _) = (Vec::new(), false, false);
    let mut add = |name: String| match out.iter_mut().find(|o| o.0 == name) {
        Some(o) => o.1 += 1,
        None => out.push((name, 1)),
    };
    for e in events {
        match e {
            Event::Key { key, pressed: true, repeat, modifiers: m, .. } => {
                let special = matches!(
                    key,
                    Key::Escape | Key::Enter | Key::Tab | Key::Insert | Key::PageUp | Key::PageDown | Key::F1 | Key::F2 | Key::F3 | Key::F4 | Key::F5 | Key::F6 | Key::F7 | Key::F8 | Key::F9 | Key::F10 | Key::F11 | Key::F12
                );
                let edits = matches!(key, Key::Backspace | Key::Delete);
                let moves = matches!(key, Key::Space | Key::Home | Key::End | Key::ArrowUp | Key::ArrowDown | Key::ArrowLeft | Key::ArrowRight);
                // Alt Gr schreibt auf deutschen Tastaturen Zeichen wie @ und meldet sich als Strg+Alt
                let typed = m.ctrl && m.alt && !mac && text;
                if special || ((edits || moves) && !field) || ((m.command || m.ctrl || (m.alt && !mac)) && !typed) {
                    add(name(*m, *key));
                    held |= *repeat;
                } else {
                    erased |= edits;
                }
            }
            Event::Copy => add(crate::app::keys("⌘C")),
            Event::Cut => add(crate::app::keys("⌘X")),
            Event::Paste(_) => add(crate::app::keys("⌘V")),
            _ => {}
        }
    }
    // war Mindfrei beschäftigt, kommt dieselbe Taste mehrmals in einem Bild an
    let names: Vec<String> = out.into_iter().map(|(k, n)| if n > 1 && !held { format!("{k} ×{n}") } else { k }).collect();
    match (names.join(", "), held) {
        (keys, _) if keys.is_empty() => (text || erased).then_some(Keys::Text),
        (keys, false) => Some(Keys::Pressed(keys)),
        (keys, true) => Some(Keys::Held(trf("{} gehalten", &[&keys]))),
    }
}

/// Das Eingabefeld mit der Schreibmarke.
fn focus(ctx: &egui::Context) -> Option<egui::WidgetRect> {
    let id = ctx.memory(|m| m.focused()).filter(|_| ctx.text_edit_focused())?;
    ctx.viewport(|v| v.this_pass.widgets.get(id).or_else(|| v.prev_pass.widgets.get(id)).copied())
}

/// Hinweis in einem leeren Eingabefeld, das in diesem Bild die Schreibmarke bekam oder geändert wurde.
fn hint(ctx: &egui::Context) -> Option<String> {
    use egui::output::OutputEvent::{FocusGained, TextSelectionChanged, ValueChanged};
    ctx.output(|o| {
        let said = |e: &egui::output::OutputEvent| match e {
            FocusGained(i) | ValueChanged(i) | TextSelectionChanged(i) => i.hint_text.clone().filter(|h| !h.trim().is_empty()),
            _ => None,
        };
        o.events.iter().rev().find_map(said)
    })
}

impl Mindfrei {
    /// Tasten in diesem Bild.
    pub(super) fn watch_keys(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        if let Some(a) = self.dev.act.as_mut().filter(|a| a.run.as_ref().is_some_and(|r| now > r.end())) {
            a.run = None;
        }
        let field = ctx.text_edit_focused() || self.cell_cursor().is_some();
        let Some(keys) = ctx.input(|i| read(i, field)) else { return };
        // das Suchfeld des Protokolls gehört nicht hinein
        if focus(ctx).is_some_and(|w| self.dev.win.layer() == Some(w.layer_id)) {
            return;
        }
        let named = keys != Keys::Text;
        let (what, runs) = match keys {
            Keys::Pressed(k) => (k, false),
            Keys::Held(k) => (k, true),
            Keys::Text => (self.typing(ctx), true),
        };
        // Taste bei gedrückter Maus (Ziehen abbrechen): gehört zu derselben Handlung
        if self.dev.act.as_ref().is_some_and(|a| a.press.is_some() && (!a.over() || a.age == 0)) {
            if !runs {
                devlog::add(Level::Info, Kind::Key, what);
            }
            return;
        }
        if let Some(r) = self.dev.act.as_mut().and_then(|a| a.run.as_mut()).filter(|r| runs && r.what == what) {
            r.last = now;
            return;
        }
        self.begin(ctx, Kind::Key, &what, None);
        if named {
            devlog::name_action(Kind::Key, &what);
        }
        if let Some(a) = &mut self.dev.act {
            (a.key, a.run) = (!runs, runs.then_some(Run { what, last: now, named }));
        }
    }

    /// Am Ende eines Bilds: Getipptes heißt nach dem Feld, in dem es gelandet ist.
    pub(super) fn name_typing(&mut self, ctx: &egui::Context) {
        self.watch_field(ctx);
        if self.dev.act.as_ref().and_then(|a| a.run.as_ref()).is_none_or(|r| r.named) {
            return;
        }
        let what = self.typing(ctx);
        devlog::name_action(Kind::Key, &what);
        if let Some(r) = self.dev.act.as_mut().and_then(|a| a.run.as_mut()) {
            (r.what, r.named) = (what, true);
        }
    }

    /// Merkt sich das Eingabefeld mit der Schreibmarke. Ohne Beschriftung heißt es nach seinem Hinweis
    /// („Suchen“). Den nennt es, wenn sich darin etwas tut, und sonst ist er zu lesen, solange es leer ist.
    fn watch_field(&mut self, ctx: &egui::Context) {
        let was = self.dev.field.take();
        let Some(w) = focus(ctx).filter(|w| self.dev.win.layer() != Some(w.layer_id)) else { return };
        let known = was.filter(|f| f.0 == w.id).and_then(|f| f.1);
        let name = known.or_else(|| {
            let (label, column) = names::labels(self, ctx, &w);
            label.or(column).or_else(|| hint(ctx).map(|h| names::opening(self, false, &h))).or_else(|| names::empty_hint(self, &w))
        });
        self.dev.field = Some((w.id, name));
    }

    /// „Text eingegeben in „Suchen“ · Register Start“
    fn typing(&self, ctx: &egui::Context) -> String {
        let place = match focus(ctx) {
            Some(w) => names::place(self, ctx, w.rect.center()),
            None => tr(state::view_name(self.view)).into(),
        };
        let into = match (&self.edit, &self.label_edit) {
            (Some(e), _) => trf("Punkt {}", &[&e.id]),
            (_, Some(e)) => trf("Beschriftung an Punkt {}", &[&e.id]),
            _ => match (state::cells(self), &self.dev.field) {
                (Some(c), _) => format!("{} {c}", tr("Zelle")),
                (_, Some((_, Some(name)))) => format!("„{name}“"),
                _ => String::new(),
            },
        };
        let what = if into.is_empty() { tr("Text eingegeben").to_string() } else { trf("Text eingegeben in {}", &[&into]) };
        format!("{what} · {place}")
    }
}
