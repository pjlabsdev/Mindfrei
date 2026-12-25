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
            Event::Key { pressed: true, modifiers, .. } | Event::PointerButton { modifiers, .. } => Some(*modifiers),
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

/// Wurde `Alt` in diesem Bild für sich angetippt, also gedrückt und schon wieder losgelassen?
pub(super) fn alt_tapped(i: &InputState) -> bool {
    let alone = |m: &Modifiers| m.alt && !m.command && !m.shift && !m.ctrl;
    let changes: Vec<&Modifiers> = i.events.iter().filter_map(|e| if let Event::ModifiersChanged(m) = e { Some(m) } else { None }).collect();
    changes.iter().any(|m| alone(m)) && changes.last().is_some_and(|m| m.is_none())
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
