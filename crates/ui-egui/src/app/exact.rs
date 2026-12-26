//! Tasten mit genau ihren Zusatztasten. Es zählt, was beim Tastendruck gehalten war, nicht was am Ende
//! des Bildes noch gehalten ist: Wer Strg+Ende schnell antippt, hat Strg oft schon wieder losgelassen,
//! bevor das nächste Bild kommt, erst recht bei einer großen Mindmap.

use egui::{Context, Event, InputState, Key, Modifiers};

/// Taste mit genau diesen Zusatztasten verbrauchen; auf dem Mac sind ⌃ und ⌘ zweierlei.
pub(super) fn take(i: &mut InputState, m: Modifiers, k: Key) -> bool {
    let before = i.events.len();
    i.events.retain(|e| match e {
        Event::Key { key, pressed: true, modifiers, .. } => *key != k || !modifiers.matches_exact(m) || (cfg!(target_os = "macos") && modifiers.ctrl != m.ctrl),
        _ => true,
    });
    i.events.len() < before
}

/// Beginn eines Bildes: Zusatztasten vom letzten Tastendruck oder Klick darin gelten für das ganze Bild,
/// auch wenn sie inzwischen losgelassen sind. Gibt zurück, was wirklich gehalten ist, für [`restore`].
pub(super) fn settle(ctx: &Context) -> Modifiers {
    ctx.input_mut(|i| {
        let held = i.modifiers;
        let used = i.events.iter().rev().find_map(|e| match e {
            Event::Key { key, pressed: true, modifiers, .. } if !is_modifier(*key) => Some(*modifiers),
            Event::PointerButton { modifiers, .. } => Some(*modifiers),
            _ => None,
        });
        i.modifiers = used.unwrap_or(held);
        held
    })
}

/// Ende des Bildes: egui führt die gehaltenen Tasten selbst weiter.
pub(super) fn restore(ctx: &Context, held: Modifiers) {
    ctx.input_mut(|i| i.modifiers = held);
}

/// Umschalt, Strg, Alt und ⌘ kommen vom System auch als eigene Tasten an; sie allein lösen nichts aus.
pub(super) fn is_modifier(k: Key) -> bool {
    use Key::{AltLeft, AltRight, ControlLeft, ControlRight, ShiftLeft, ShiftRight, SuperLeft, SuperRight};
    matches!(k, AltLeft | AltRight | ControlLeft | ControlRight | ShiftLeft | ShiftRight | SuperLeft | SuperRight)
}

/// Erkennt, ob `Alt` für sich angetippt wurde. Nach Strg+Alt+0 bleibt beim Loslassen oft kurz nur Alt
/// übrig; das zählt nicht.
#[derive(Default, Clone, Copy)]
pub(super) struct AltTap {
    /// Alt ist allein gedrückt.
    armed: bool,
    /// Seit alle Tasten los waren, war noch etwas anderes dabei.
    other: bool,
}

impl AltTap {
    /// Ereignisse eines Bildes; Ergebnis: Alt ist angetippt und wieder losgelassen.
    pub(super) fn tapped(&mut self, i: &InputState) -> bool {
        let mut hit = false;
        for e in &i.events {
            match e {
                Event::ModifiersChanged(m) if m.is_none() => {
                    hit |= self.armed;
                    *self = Self::default();
                }
                Event::ModifiersChanged(m) => {
                    self.other |= !m.alt || m.command || m.ctrl || m.shift;
                    self.armed = !self.other;
                }
                Event::Key { key, pressed: true, .. } if is_modifier(*key) => {}
                Event::Key { pressed: true, .. } | Event::PointerButton { pressed: true, .. } | Event::MouseWheel { .. } => {
                    self.other |= self.armed;
                    self.armed = false;
                }
                _ => {}
            }
        }
        hit
    }
}

#[cfg(test)]
mod tests {
    use super::super::{surfaces::start, Map, Session};
    use super::*;

    /// So kommt eine schnell angetippte Kombination an: alles in einem Bild, Strg am Ende schon los.
    fn tapped(m: Modifiers, key: Key) -> Vec<Event> {
        let k = |pressed| Event::Key { key, physical_key: Some(key), pressed, repeat: false, modifiers: m };
        vec![Event::ModifiersChanged(m), k(true), k(false), Event::ModifiersChanged(Modifiers::NONE)]
    }

    fn key(key: Key, modifiers: Modifiers) -> Event {
        Event::Key { key, physical_key: Some(key), pressed: true, repeat: false, modifiers }
    }

    #[test]
    fn quickly_tapped_shortcuts_count() {
        let cmd = Modifiers { ctrl: !cfg!(target_os = "macos"), mac_cmd: cfg!(target_os = "macos"), command: true, ..Modifiers::NONE };
        let mut p = start(|_| {});
        let mut m = Map::new("Mitte");
        let last = [m.add_child(m.root, "Eins"), m.add_child(m.root, "Zwei")][1];
        p.app.s = Session::new(m);
        p.frames(vec![], 4);
        p.frames(tapped(cmd, Key::End), 2);
        assert_eq!(p.app.s.sel, last);
        p.frames(tapped(cmd, Key::Home), 2);
        assert_eq!(p.app.s.sel, p.app.s.map.root);
        p.frames(tapped(cmd, Key::Num1), 2);
        // danach ist nichts mehr gehalten
        assert!(p.ctx.input(|i| i.modifiers.is_none()));
        // Alt allein, ebenso schnell, zeigt die Zugriffstasten
        p.frames(vec![Event::ModifiersChanged(Modifiers::ALT), Event::ModifiersChanged(Modifiers::NONE)], 2);
        assert!(p.app.keytips.level.is_some());
        p.frames(vec![key(Key::Escape, Modifiers::NONE)], 2);
        assert!(p.app.keytips.level.is_none());
        // so meldet sich Alt vom System, über mehrere Bilder verteilt
        p.frames(vec![key(Key::AltLeft, Modifiers::NONE), Event::ModifiersChanged(Modifiers::ALT)], 3);
        p.frames(vec![Event::ModifiersChanged(Modifiers::NONE)], 2);
        assert!(p.app.keytips.level.is_some());
        p.frames(vec![key(Key::Escape, Modifiers::NONE)], 2);
        // Strg+Alt+0, Strg zuerst losgelassen: keine Zugriffstasten
        let both = cmd | Modifiers::ALT;
        for e in [Event::ModifiersChanged(cmd), Event::ModifiersChanged(both), key(Key::Num0, both), Event::ModifiersChanged(Modifiers::ALT), Event::ModifiersChanged(Modifiers::NONE)] {
            p.frames(vec![e], 2);
        }
        assert!(p.app.keytips.level.is_none());
        // Alt halten und klicken oder am Rad drehen: ebenso wenig
        p.frames(vec![Event::ModifiersChanged(Modifiers::ALT)], 2);
        p.frames(vec![key(Key::X, Modifiers::ALT)], 2);
        p.frames(vec![Event::ModifiersChanged(Modifiers::NONE)], 2);
        assert!(p.app.keytips.level.is_none());
    }

    #[test]
    fn extra_keys_do_not_match() {
        let ctx = Context::default();
        let raw = egui::RawInput { events: tapped(Modifiers::CTRL | Modifiers::SHIFT, Key::A), ..Default::default() };
        let mut out = ctx.run_ui(raw, |ui| {
            ui.input_mut(|i| assert!(!take(i, Modifiers::CTRL, Key::A) && take(i, Modifiers::CTRL | Modifiers::SHIFT, Key::A) && !take(i, Modifiers::CTRL | Modifiers::SHIFT, Key::A)));
        });
        out.textures_delta.clear();
    }
}
