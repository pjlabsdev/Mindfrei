//! Tasten der Reihe nach. Braucht ein Bild länger, kommen darin mehrere Tastendrücke auf einmal an.
//! Öffnet einer davon ein Feld oder wechselt er den Punkt, gelten die danach schon dem Neuen: Sonst wird
//! aus „Neu“ nur „N“ und aus dreimal Strg+Z ein Schritt. Solche Tasten warten deshalb auf das nächste Bild.

use super::exact::is_modifier;
use egui::{Context, Event, Id, Key, Modifiers, RawInput, Ui, ViewportId};
use std::collections::HashMap;

pub(super) fn install(ctx: &Context) {
    ctx.add_plugin(InTurn::default());
}

/// Höchstens so viele Bilder wartet die Tastatur auf ein Feld, das gerade auf- oder zugeht.
const PATIENCE: u8 = 3;

/// Je Bild: Ein Feld ist gerade zugegangen, oder ein neues bekommt die Schreibmarke erst im nächsten Bild.
pub(super) fn between_fields(ctx: &Context, between: bool) {
    let id = Id::unique(("zwischen zwei Feldern", ctx.viewport_id()));
    ctx.data_mut(|d| d.insert_temp(id, between));
}

/// Bringt dieses Bild Tasten mit, oder warten noch welche?
pub(super) fn typing(ctx: &Context) -> bool {
    let id = Id::unique(("Tasten warten", ctx.viewport_id()));
    ctx.data(|d| d.get_temp(id)).unwrap_or(false) || ctx.input(|i| i.events.iter().any(pressed))
}

/// Zusatztasten, die nach allem bisher Gemeldeten gedrückt sind, auch wenn es noch wartet.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(super) fn held(ctx: &Context) -> Modifiers {
    let id = Id::unique(("Zusatztasten warten", ctx.viewport_id()));
    ctx.data(|d| d.get_temp::<Option<Modifiers>>(id)).flatten().unwrap_or_else(|| ctx.input(|i| i.modifiers))
}

fn pressed(e: &Event) -> bool {
    matches!(e, Event::Key { pressed: true, .. } | Event::Text(_) | Event::Copy | Event::Cut | Event::Paste(_) | Event::PasteImage(_))
}

#[derive(Default)]
struct InTurn(HashMap<ViewportId, Queue>);

/// Tastatur eines Fensters.
#[derive(Default)]
struct Queue {
    waiting: Vec<Event>,
    /// Das Feld mit der Schreibmarke ist gerade zu, oder ein neues hat sie noch nicht.
    between: bool,
    waited: u8,
}

impl egui::Plugin for InTurn {
    fn debug_name(&self) -> &'static str {
        "Tasten der Reihe nach"
    }

    fn input_hook(&mut self, ctx: &Context, input: &mut RawInput) {
        let q = self.0.entry(input.viewport_id).or_default();
        let mut events = std::mem::take(&mut q.waiting);
        events.append(&mut input.events);
        if q.between && q.waited < PATIENCE && events.iter().any(from_keyboard) {
            q.waited += 1;
            (q.waiting, input.events) = events.into_iter().partition(from_keyboard);
        } else {
            q.waited = 0;
            (input.events, q.waiting) = split(events, ctx.text_edit_focused());
        }
        ctx.data_mut(|d| d.insert_temp(Id::unique(("Tasten warten", input.viewport_id)), !q.waiting.is_empty()));
        let held = q.waiting.iter().rev().find_map(|e| if let Event::ModifiersChanged(m) = e { Some(*m) } else { None });
        ctx.data_mut(|d| d.insert_temp(Id::unique(("Zusatztasten warten", input.viewport_id)), held));
        if !q.waiting.is_empty() {
            ctx.request_repaint_of(input.viewport_id);
        }
    }

    fn on_end_pass(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx();
        let id = ctx.viewport_id();
        let told = ctx.data(|d| d.get_temp(Id::unique(("zwischen zwei Feldern", id)))).unwrap_or(false);
        // egui vergisst ein geschlossenes Feld erst ein Bild später
        let gone = ctx.memory(|m| m.focused()).is_some_and(|f| ctx.viewport(|v| !v.this_pass.widgets.contains(f)));
        self.0.entry(id).or_default().between = told || gone;
    }
}

/// Alles, was von der Tastatur kommt. Mausereignisse warten nie.
fn from_keyboard(e: &Event) -> bool {
    matches!(e, Event::Key { .. } | Event::Text(_) | Event::Ime(_) | Event::Copy | Event::Cut | Event::Paste(_) | Event::PasteImage(_) | Event::ModifiersChanged(_))
}

/// Teilt die Ereignisse nach dem ersten Tastendruck, der etwas auslösen kann. Beim Schreiben in einem
/// Feld (`writing`) gehören Buchstaben, Pfeile und Löschen zusammen, das Feld nimmt sie in einem Zug.
fn split(events: Vec<Event>, writing: bool) -> (Vec<Event>, Vec<Event>) {
    let (mut now, mut later) = (Vec::with_capacity(events.len()), vec![]);
    // schon etwas ausgelöst, schon ein Buchstabe dabei, Alt gerade für sich gedrückt
    let (mut acted, mut text, mut alt) = (false, false, false);
    for e in events {
        if !from_keyboard(&e) {
            now.push(e);
            continue;
        }
        // eine gehaltene Taste darf Bilder auslassen, sonst liefe sie nach dem Loslassen weiter
        let next = match &e {
            Event::Key { key, pressed, repeat, .. } => *pressed && !*repeat && !is_modifier(*key),
            Event::Text(_) => text,
            Event::Copy | Event::Cut | Event::Paste(_) | Event::PasteImage(_) => true,
            _ => false,
        };
        // Esc nimmt dem Feld die Schreibmarke schon vor dem Bild, davor Getipptes ginge verloren
        let leaves = writing && matches!(e, Event::Key { key: Key::Escape, pressed: true, .. }) && now.iter().any(pressed);
        if !later.is_empty() || acted && next || leaves {
            later.push(e);
            continue;
        }
        match &e {
            Event::Key { key, pressed: true, modifiers, .. } if !is_modifier(*key) => {
                alt = false;
                acted |= !writing || modifiers.command || modifiers.ctrl || modifiers.alt || acts_in_a_field(*key);
            }
            Event::Text(_) if !writing => (acted, text) = (true, true),
            Event::Copy | Event::Cut | Event::Paste(_) | Event::PasteImage(_) => acted |= !writing,
            // Alt für sich angetippt zeigt die Zugriffstasten, der Buchstabe danach wählt eine
            Event::ModifiersChanged(m) => {
                acted |= alt && m.is_none();
                alt = m.alt && !m.command && !m.ctrl && !m.shift;
            }
            _ => {}
        }
        now.push(e);
    }
    (now, later)
}

/// Tasten, die ein Feld verlassen oder schließen.
fn acts_in_a_field(k: Key) -> bool {
    matches!(k, Key::Enter | Key::Tab | Key::Escape) || (Key::F1..=Key::F12).contains(&k)
}

#[cfg(test)]
mod tests {
    use super::super::{surfaces::start, Map, Session};
    use super::*;

    fn press(m: Modifiers, key: Key) -> Event {
        Event::Key { key, physical_key: Some(key), pressed: true, repeat: false, modifiers: m }
    }

    /// Getippt, wie es vom System kommt: zu jedem Buchstaben Taste und Text.
    fn typed(t: &str) -> Vec<Event> {
        t.chars().flat_map(|c| [Key::from_name(&c.to_uppercase().to_string()).map(|k| press(Modifiers::NONE, k)), Some(Event::Text(c.into()))]).flatten().collect()
    }

    /// Alles in einem einzigen Bild, wie auf einem ausgelasteten Rechner.
    #[test]
    fn nothing_typed_gets_lost_in_a_slow_frame() {
        let mut p = start(|_| {});
        let mut m = Map::new("Mitte");
        m.add_child(m.root, "Eins");
        p.app.s = Session::new(m);
        p.app.s.sel = p.app.s.map.nodes[p.app.s.map.root].children[0];
        p.frames(vec![], 4);
        // ersetzen, übernehmen, neuer Punkt daneben, Unterpunkt
        let enter = || press(Modifiers::NONE, Key::Enter);
        let all = [typed("Neu"), vec![enter(), enter()], typed("Zwei"), vec![press(Modifiers::NONE, Key::Tab)], typed("Drei"), vec![enter()]].concat();
        p.frames(all, 24);
        let map = &p.app.s.map;
        let texts = |id: usize| map.nodes[id].children.iter().map(|c| map.nodes[*c].text.clone()).collect::<Vec<_>>();
        assert_eq!(texts(map.root), ["Neu", "Zwei"]);
        assert_eq!(texts(map.nodes[map.root].children[1]), ["Drei"]);
        // auch mit Esc am Ende, das Getippte bleibt
        p.frames([typed("Vier"), vec![press(Modifiers::NONE, Key::Escape)]].concat(), 12);
        assert_eq!(p.app.s.map.nodes[p.app.s.sel].text, "Vier");
        p.app.run("edit.undo");
        p.frames(vec![], 2);
        // dreimal Strg+Z sind drei Schritte
        let before = p.app.s.sel;
        p.app.s.sel = p.app.s.map.root;
        let cmd = Modifiers { ctrl: !cfg!(target_os = "macos"), mac_cmd: cfg!(target_os = "macos"), command: true, ..Modifiers::NONE };
        p.frames(vec![press(cmd, Key::Z), press(cmd, Key::Z), press(cmd, Key::Z)], 6);
        assert!(p.app.s.map.nodes[p.app.s.map.root].children.len() < 2, "{before}");
    }

    /// Angelegt, verworfen und gleich weiter mit dem Pfeil: Der Punkt von eben ist nicht mehr da.
    #[test]
    fn arrows_never_reach_a_discarded_topic() {
        for back in [Key::Escape, Key::Enter] {
            let mut p = start(|_| {});
            p.app.s = Session::new(Map::new("Mitte"));
            p.frames(vec![], 4);
            for k in [Key::Tab, back, Key::ArrowRight, Key::ArrowDown] {
                p.frame(vec![press(Modifiers::NONE, k)]);
                let (l, m) = (p.app.last_layout.as_ref(), &p.app.s.map);
                assert!(l.is_none_or(|l| l.placed.iter().all(|x| m.nodes.get(x.id).is_some_and(|n| n.alive))), "{k:?}");
            }
            p.frames([Key::Tab, back, Key::ArrowRight].map(|k| press(Modifiers::NONE, k)).to_vec(), 12);
            assert_eq!((p.app.s.map.preorder().len(), p.app.s.sel), (1, p.app.s.map.root));
        }
    }

    /// Wartet ein ⌘ noch, gilt es für das Kürzel der Mac-Menüleiste trotzdem schon als gedrückt.
    #[test]
    fn waiting_modifiers_count_as_held() {
        let mut p = start(|_| {});
        let cmd = Modifiers { mac_cmd: true, command: true, ..Modifiers::NONE };
        p.frame(vec![press(Modifiers::NONE, Key::ArrowDown), press(Modifiers::NONE, Key::ArrowUp), Event::ModifiersChanged(cmd)]);
        assert!(held(&p.ctx).command && !p.ctx.input(|i| i.modifiers.command));
        p.frames(vec![Event::ModifiersChanged(Modifiers::NONE)], 4);
        assert!(!held(&p.ctx).command);
    }

    #[test]
    fn only_what_follows_an_action_waits() {
        let n = |t: Vec<Event>, writing| {
            let (now, later) = split(t, writing);
            (now.len(), later.len())
        };
        assert_eq!(n(typed("Neu"), false), (2, 4));
        assert_eq!(n(typed("Neu"), true), (6, 0));
        assert_eq!(n([typed("ab"), vec![press(Modifiers::NONE, Key::Enter)], typed("c")].concat(), true), (5, 2));
        assert_eq!(n([typed("ab"), vec![press(Modifiers::NONE, Key::Escape)]].concat(), true), (4, 1));
        // eine gehaltene Taste staut sich nicht
        let held = Event::Key { key: Key::ArrowDown, physical_key: None, pressed: true, repeat: true, modifiers: Modifiers::NONE };
        assert_eq!(n(vec![held.clone(), held.clone(), held], false), (3, 0));
        // Alt, dann der Buchstabe der Zugriffstaste
        let tap = vec![Event::ModifiersChanged(Modifiers::ALT), Event::ModifiersChanged(Modifiers::NONE)];
        assert_eq!(n([tap, typed("r")].concat(), false), (2, 2));
        // die Maus wartet nie
        assert_eq!(n([typed("ab"), vec![Event::PointerGone]].concat(), false), (3, 2));
    }
}
