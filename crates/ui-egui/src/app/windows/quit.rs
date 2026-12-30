//! Fenster schließen und das Programm beenden. Beenden fragt erst in jedem Fenster mit ungespeicherten
//! Änderungen nach und schließt dann alle auf einmal: Wer bei einem abbricht, behält alle.

use super::*;
use updates::When;

/// Wie weit das Beenden ist.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Quit {
    No,
    /// verlangt, aber noch keinem Fenster gesagt
    Wanted,
    /// dieses Fenster soll sich schließen; `true`: es hat schon nachgefragt
    Asked(ViewportId, bool),
    /// alle sind einverstanden, erst wird noch nach Updates gesucht
    Looking,
    /// jetzt schließen
    Now,
}

/// Alle Fenster ohne weitere Rückfrage schließen. `false`: Es gibt keine.
pub(in crate::app) fn leave_all(ctx: &egui::Context) -> bool {
    if running() {
        desk(|d| d.go(ctx));
        return true;
    }
    false
}

/// Vor dem Neustart nach einem Update: Änderungen in allen anderen Fenstern sichern.
pub(in crate::app) fn keep_all(own: Option<Twin>) -> bool {
    let mut kept = true;
    // mehrere Fenster derselben Mindmap sichern sie einmal
    let mut done: Vec<Option<u64>> = own.map(|t| Some(t.group())).into_iter().collect();
    others(|a| {
        let group = a.group();
        if group.is_none() || !done.contains(&group) {
            kept &= a.keep_changes_for_restart();
            done.push(group);
        }
    });
    kept
}

/// Ein Fenster soll zu, das gerade nicht gezeichnet wird: Es ist verkleinert, oder der Rechner kommt mit
/// dem Zeichnen nicht nach. Dann ruft eframe nur [`eframe::App::logic`] auf und beendete das Programm, wenn es
/// das erste Fenster ist, ohne Rückfrage und samt allen anderen. Darum entscheidet erst sein nächstes Bild.
pub(super) fn postpone(ctx: &egui::Context) {
    desk(|d| d.go_after_look(ctx));
    let (time, closing): (f64, Vec<(ViewportId, bool)>) = ctx.input(|i| {
        (i.time, i.raw.viewports.iter().filter(|(_, v)| v.close_requested()).map(|(id, v)| (*id, v.visible() == Some(false))).collect())
    });
    let drawing = desk(|d| d.fed_at == Some(time));
    for (id, unseen) in closing {
        if id == ViewportId::ROOT && !drawing {
            ctx.send_viewport_cmd_to(id, ViewportCommand::CancelClose);
            ctx.send_viewport_cmd_to(id, ViewportCommand::Close);
            refresh(ctx);
        } else if id != ViewportId::ROOT && unseen && known(id) {
            ctx.send_viewport_cmd_to(id, ViewportCommand::RequestPaintWhileHidden);
            ctx.request_repaint_of(id);
        }
    }
}

/// Das System will das Programm beenden: „Beenden“ im Dock, Abmelden, Ausschalten. `false`: Erst fragt ein Fenster
/// nach seinen Änderungen, danach endet das Programm von selbst.
#[cfg(any(target_os = "macos", windows, test))]
pub(in crate::app) fn system_quits(ctx: &egui::Context) -> bool {
    // Mitten in einem Bild, etwa solange ein Dateifenster des Systems offen ist, lässt sich nicht fragen
    DESK.with(|d| d.try_borrow_mut().is_ok_and(|mut d| d.system_quits(ctx)))
}

impl Desk {
    #[cfg(any(target_os = "macos", windows, test))]
    fn system_quits(&mut self, ctx: &egui::Context) -> bool {
        match self.quit {
            Quit::Now | Quit::Looking => return true,
            Quit::Asked(id, _) => {
                raise(ctx, id);
                return false;
            }
            Quit::No | Quit::Wanted => {}
        }
        if self.slots.iter().any(|s| s.app.is_none()) {
            return false;
        }
        let Some(id) = self.unsaved(ctx) else { return true };
        // wer trotz der Frage ausschaltet, bekommt beim nächsten Start den jetzigen Stand angeboten
        for a in self.slots.iter_mut().filter_map(|s| s.app.as_mut()) {
            a.backup_now(ctx);
        }
        self.ask(ctx, id);
        false
    }

    fn go(&mut self, ctx: &egui::Context) {
        self.quit = Quit::Now;
        for a in self.slots.iter_mut().filter_map(|s| s.app.as_mut()) {
            a.allow_close = true;
        }
        ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Close);
        refresh(ctx);
    }

    /// Nach dem Bild von `id`: Wünsche zum Schließen und Beenden erfüllen.
    pub(super) fn after(&mut self, ctx: &egui::Context, id: ViewportId, leaving: Leaving, asking: bool) {
        self.printing.retain_mut(|a| {
            a.print_tick();
            a.printing.busy()
        });
        if self.quit == Quit::Looking && leaving == Leaving::Goes {
            // noch einmal geschlossen: nicht länger warten
            return self.go(ctx);
        }
        match self.quit {
            Quit::Looking => self.go_after_look(ctx),
            Quit::No if leaving == Leaving::Goes => self.close(ctx, id),
            Quit::No | Quit::Now => {}
            Quit::Wanted => self.ask_next(ctx),
            Quit::Asked(who, asked) if who == id => match (leaving, asking) {
                (Leaving::Goes, _) => self.ask_next(ctx),
                (_, true) => self.quit = Quit::Asked(who, true),
                // Rückfrage abgebrochen oder eine offene Eingabe hält das Fenster fest
                (Leaving::Stays, false) => self.stay(),
                (Leaving::No, false) if asked && !self.at(id).and_then(|s| s.app.as_ref()).is_some_and(|a| a.allow_close) => self.stay(),
                _ => {}
            },
            Quit::Asked(..) if leaving == Leaving::Goes => self.close(ctx, id),
            Quit::Asked(..) => {}
        }
        // das erste Fenster schließt eframe selbst, sobald niemand widerspricht
        if id == ViewportId::ROOT && leaving == Leaving::Goes && matches!(self.quit, Quit::Asked(..) | Quit::Looking) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        }
    }

    /// Das erste Fenster, das sich nicht ohne Rückfrage schließen ließe.
    fn unsaved(&mut self, ctx: &egui::Context) -> Option<ViewportId> {
        (0..self.slots.len()).find_map(|i| {
            let id = self.slots[i].id;
            let leaves = self.twin_leaves(i) || self.slots[i].app.as_mut().is_none_or(|a| a.may_leave());
            self.twins(ctx, id);
            (!leaves).then_some(id)
        })
    }

    fn ask(&mut self, ctx: &egui::Context, id: ViewportId) {
        raise(ctx, id);
        // ein Fenster, das gerade erst aufgeht, kommt nach seinem ersten Bild an die Reihe
        self.quit = if known(id) { Quit::Asked(id, false) } else { Quit::Wanted };
        if known(id) {
            ctx.send_viewport_cmd_to(id, ViewportCommand::Close);
        }
    }

    fn ask_next(&mut self, ctx: &egui::Context) {
        match self.unsaved(ctx) {
            Some(id) => self.ask(ctx, id),
            None if self.look_first(ctx, When::Quit) => {}
            None => self.go(ctx),
        }
    }

    /// Das vorderste Fenster, das gerade nicht zeichnet.
    fn front_app(&mut self) -> Option<(ViewportId, &mut Mindfrei)> {
        let front = front();
        let i = self.slots.iter().position(|s| s.id == front && s.app.is_some()).or_else(|| self.slots.iter().rposition(|s| s.app.is_some()))?;
        let s = &mut self.slots[i];
        Some((s.id, s.app.as_deref_mut()?))
    }

    /// Das Programm soll enden: vorher nach Updates suchen, wenn das so eingestellt ist. `true`: Es wartet.
    pub(super) fn look_first(&mut self, ctx: &egui::Context, why: When) -> bool {
        // ein Update läuft schon oder ist gerade eingesetzt
        if self.slots.iter().filter_map(|s| s.app.as_ref()).any(|a| a.updates.busy()) {
            return false;
        }
        let hidden = self.rest == rest::Rest::Yes;
        let Some((id, app)) = self.front_app() else { return false };
        // das letzte Fenster zu schließen beendet das Programm: beide Einstellungen gelten
        if !(app.wants_look(When::Quit) || why == When::Close && app.wants_look(When::Close)) {
            return false;
        }
        app.updates.look_before_quitting(!hidden, waker_of(ctx, id));
        self.quit = Quit::Looking;
        if hidden {
            refresh(ctx);
        } else {
            raise(ctx, id);
        }
        true
    }

    /// Beendet das Programm, sobald die Suche davor erledigt ist.
    fn go_after_look(&mut self, ctx: &egui::Context) {
        if self.quit == Quit::Looking && self.slots.iter_mut().filter_map(|s| s.app.as_mut()).any(|a| a.done_before_quitting()) {
            self.go(ctx);
        }
    }

    /// Ein Fenster ist zu, das Programm läuft weiter: Im vordersten still suchen, wenn das so eingestellt ist.
    pub(super) fn look_after_close(&mut self, ctx: &egui::Context) {
        if let Some((id, app)) = self.front_app().filter(|(_, a)| a.wants_look(When::Close)) {
            app.updates.look_quietly(When::Close, waker_of(ctx, id));
        }
    }

    /// Doch nicht beenden: Fenster, die schon zugestimmt haben, bleiben mit ihren Änderungen offen.
    fn stay(&mut self) {
        self.quit = Quit::No;
        for a in self.slots.iter_mut().filter_map(|s| s.app.as_mut()) {
            a.allow_close = false;
            a.s.dirty |= std::mem::take(&mut a.discarded);
        }
        self.dirty_twins();
    }
}

impl Mindfrei {
    /// Ließe sich das Fenster ohne Rückfrage schließen?
    fn may_leave(&mut self) -> bool {
        self.allow_close || self.commit_document_edits() && {
            self.post_drafts();
            !self.s.dirty
        }
    }

    /// Das ganze Programm beenden.
    pub(in crate::app) fn quit(&mut self, ctx: &egui::Context) {
        if running() {
            desk(|d| {
                if d.quit == Quit::No {
                    d.quit = Quit::Wanted;
                }
            });
            // zum zweiten Mal verlangt: nicht länger auf die Suche nach Updates warten
            self.updates.stop_waiting();
        } else {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }
}
