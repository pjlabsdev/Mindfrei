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
    let (mut out, mut held, mut erased) = (Vec::new(), false, false);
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
                    out.push(name(*m, *key));
                    held |= *repeat;
                } else {
                    erased |= edits;
                }
            }
            Event::Copy => out.push(crate::app::keys("⌘C")),
            Event::Cut => out.push(crate::app::keys("⌘X")),
            Event::Paste(_) => out.push(crate::app::keys("⌘V")),
            _ => {}
        }
    }
    match (out.join(", "), held) {
        (keys, _) if keys.is_empty() => (text || erased).then_some(Keys::Text),
        (keys, false) => Some(Keys::Pressed(keys)),
        (keys, true) => Some(Keys::Held(trf("{} gehalten", &[&keys]))),
    }
}

impl Mindfrei {
    /// Tasten in diesem Bild.
    pub(super) fn watch_keys(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        if let Some(a) = self.dev.act.as_mut().filter(|a| a.run.as_ref().is_some_and(|r| now - r.last > PAUSE)) {
            a.run = None;
        }
        let field = ctx.text_edit_focused() || self.cell_cursor().is_some();
        let Some(keys) = ctx.input(|i| read(i, field)) else { return };
        // das Suchfeld des Protokolls gehört nicht hinein
        let area = state::focus(ctx).map(|w| w.rect);
        if area.is_some_and(|r| self.dev.win.covers(ctx, r.center())) {
            return;
        }
        let (what, runs) = match keys {
            Keys::Pressed(k) => (k, false),
            Keys::Held(k) => (k, true),
            Keys::Text => (self.typing(ctx, area), true),
        };
        // Taste bei gedrückter Maus (Ziehen abbrechen): gehört zu derselben Handlung
        if self.dev.act.as_ref().is_some_and(|a| a.press.is_some() && (!a.over() || a.age == 0)) {
            if !runs {
                devlog::add(Level::Info, Kind::Key, what);
            }
            return;
        }
        let run = runs.then(|| Run { what: what.clone(), last: now });
        if runs {
            // das Ende bemerken, auch wenn danach nichts mehr kommt
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(PAUSE * 1.5));
            if let Some(a) = self.dev.act.as_mut().filter(|a| a.run.as_ref().is_some_and(|r| r.what == what)) {
                a.run = run;
                return;
            }
        }
        self.begin(ctx, Kind::Key, &what, None);
        devlog::name_action(Kind::Key, &what);
        if let Some(a) = &mut self.dev.act {
            (a.key, a.run) = (!runs, run);
        }
    }

    /// „Text eingegeben in „Suchen“ · Register Start“
    fn typing(&self, ctx: &egui::Context, area: Option<Rect>) -> String {
        let place = match area {
            Some(r) => names::place(self, ctx, r.center()),
            None => tr(state::view_name(self.view)).into(),
        };
        let into = match (&self.edit, &self.label_edit) {
            (Some(e), _) => trf("Punkt {}", &[&e.id]),
            (_, Some(e)) => trf("Beschriftung an Punkt {}", &[&e.id]),
            _ => state::cells(self).map(|c| format!("{} {c}", tr("Zelle"))).or_else(|| state::field(self, ctx)).unwrap_or_default(),
        };
        let what = if into.is_empty() { tr("Text eingegeben").to_string() } else { trf("Text eingegeben in {}", &[&into]) };
        format!("{what} · {place}")
    }
}
