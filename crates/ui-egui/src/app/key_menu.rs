//! Rechtsklickmenüs von Listen, Karten und Reitern: Die Menütaste und Umschalt+F10 öffnen sie wie in
//! Word an dem Element, auf dem man steht. Nach dem Schließen steht man wieder dort.

use super::edit_menu::{ignore_resting_pointer, menu_key};
use egui::{vec2, Id, Popup, Response, SetOpenCommand, Ui};

/// Was über das Bild hinaus gilt.
#[derive(Clone, Copy, Default)]
struct State {
    /// Element mit eigenem Menü, das gerade die Tastatur hat
    here: Option<Id>,
    /// Element, dessen Menü mit der Tastatur geöffnet ist
    open: Option<Id>,
}

fn key() -> Id {
    Id::unique("pj_menue_tastatur")
}

/// Steht die Tastatur auf einem Element mit eigenem Menü? Dann gehört ihm die Menütaste.
pub(super) fn has_own_menu(ctx: &egui::Context) -> bool {
    let here = ctx.data(|d| d.get_temp::<State>(key())).and_then(|s| s.here);
    here.is_some() && ctx.memory(|m| m.focused()) == here
}

/// Menü von `resp`. `chosen`: Die Tasten gelten ihm auch ohne Fokus, etwa der gewählten Folie.
pub(super) fn show(resp: &Response, chosen: bool, entries: impl FnOnce(&mut Ui)) {
    let ctx = &resp.ctx;
    let old = ctx.data(|d| d.get_temp::<State>(key())).unwrap_or_default();
    let mut now = old;
    if resp.has_focus() {
        now.here = Some(resp.id);
    }
    let mut menu = Popup::context_menu(resp);
    if resp.secondary_clicked() {
        now.open = now.open.filter(|&id| id != resp.id);
    } else if (chosen || resp.has_focus()) && !Popup::is_any_open(ctx) && ctx.input_mut(menu_key) {
        now.open = Some(resp.id);
        menu = menu.open_memory(Some(SetOpenCommand::Bool(true)));
        // die Pfeiltasten gehören dem Menü
        resp.surrender_focus();
        ignore_resting_pointer(ctx);
    }
    let by_key = now.open == Some(resp.id);
    if by_key {
        menu = menu.at_position(resp.rect.left_bottom() + vec2(24.0_f32.min(resp.rect.width() / 2.0), 2.0));
    }
    if menu.show(entries).is_none() && by_key {
        now.open = None;
        if !chosen && ctx.memory(|m| m.focused().is_none()) {
            super::focus_shown::jump(ctx, resp.id);
        }
    }
    if (now.here, now.open) != (old.here, old.open) {
        ctx.data_mut(|d| d.insert_temp(key(), now));
    }
}
