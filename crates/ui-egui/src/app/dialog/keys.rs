//! Tasten in einem Fenster, wie Word sie versteht: Die Eingabetaste löst die Schaltfläche aus, auf der man
//! steht, sonst „OK“. Ein Kästchen, eine Auswahl oder eine Liste schaltet sie nicht um, das macht die
//! Leertaste. Strg+Tab wechselt die Registerkarte.

use super::*;
use egui::{accesskit::Role as Kind, output::OutputEvent};

/// Was gerade die Tastatur hat und welcher Art es ist.
#[derive(Clone, Copy)]
struct Focus {
    id: Id,
    kind: Kind,
    /// Schaltfläche, die nur auslöst (nicht eine Zeile oder ein Schalter, die man wählt)
    push: bool,
}

/// Wem die Eingabetaste gehört.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Enter {
    /// noch offen: Felder dürfen sie zuerst nehmen
    Open,
    /// der Standard-Schaltfläche allein
    Window,
    /// der Schaltfläche im Inhalt, auf der man steht
    Button,
}

fn key() -> Id {
    Id::unique("pj_dialog_fokusart")
}

fn focus(ctx: &egui::Context) -> Option<Focus> {
    let f: Focus = ctx.data(|d| d.get_temp::<Option<Focus>>(key())).flatten()?;
    ctx.memory(|m| m.focused() == Some(f.id)).then_some(f)
}

/// Vor dem Inhalt aufrufen: nimmt die Eingabetaste weg, wo egui damit umschalten würde.
pub(super) fn take_enter(ctx: &egui::Context) -> Enter {
    if !ctx.input(|i| i.key_pressed(Key::Enter) && i.modifiers.is_none()) {
        return Enter::Open;
    }
    match focus(ctx) {
        Some(f) if matches!(f.kind, Kind::CheckBox | Kind::RadioButton | Kind::ComboBox | Kind::Tab) => {
            ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
            Enter::Window
        }
        Some(f) if f.push => Enter::Button,
        _ => Enter::Open,
    }
}

/// Nach dem Inhalt aufrufen: merkt sich, was die Tastatur bekommen hat.
pub(super) fn note_focus(ctx: &egui::Context) {
    let now = ctx.memory(|m| m.focused());
    let gained = ctx.output(|o| {
        o.events.iter().rev().find_map(|e| match e {
            OutputEvent::FocusGained(info) => Some((info.role, info.selected.is_none())),
            _ => None,
        })
    });
    if let (Some(id), Some((kind, plain))) = (now, gained) {
        let push = plain && matches!(kind, Kind::Button | Kind::Link | Kind::ColorWell | Kind::DisclosureTriangle);
        ctx.data_mut(|d| d.insert_temp(key(), Some(Focus { id, kind, push })));
    }
}

/// Strg+Tab, Strg+Umschalt+Tab, Strg+Bild↓ und Strg+Bild↑ wechseln die Registerkarte des obersten Fensters.
/// Gibt an, um wie viele Karten es weitergeht.
pub(super) fn tab_step(ui: &Ui) -> isize {
    if top_dialog(ui.ctx()) != Some(ui.layer_id()) || egui::Popup::is_any_open(ui.ctx()) {
        return 0;
    }
    ui.input_mut(|i| {
        let back = Modifiers::CTRL | Modifiers::SHIFT;
        if i.consume_key(back, Key::Tab) || i.consume_key(Modifiers::CTRL, Key::PageUp) {
            -1
        } else if i.consume_key(Modifiers::CTRL, Key::Tab) || i.consume_key(Modifiers::CTRL, Key::PageDown) {
            1
        } else {
            0
        }
    })
}
