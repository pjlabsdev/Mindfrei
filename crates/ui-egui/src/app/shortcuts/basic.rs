//! Grundtasten, die in Word auf jedem System gleich oder je System anders sind: Zwischenablage mit
//! Einfg und Entf, „Nur Text einfügen“, Format übertragen, Bild auf und ab, F6 von Bereich zu Bereich.

use super::*;

const MAC: bool = cfg!(target_os = "macos");

/// Bereiche des Fensters in der Reihenfolge von F6.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::app) enum Region {
    Work,
    Below,
    Above,
    Left,
    Right,
}

const REGIONS: [Region; 5] = [Region::Work, Region::Below, Region::Above, Region::Left, Region::Right];

fn region(r: Rect, work: Rect) -> Region {
    let c = r.center();
    if c.y < work.top() {
        Region::Above
    } else if c.x < work.left() {
        Region::Left
    } else if c.x > work.right() {
        Region::Right
    } else if c.y > work.bottom() {
        Region::Below
    } else {
        Region::Work
    }
}

/// Taste mit genau diesen Zusatztasten; auf dem Mac sind ⌃ und ⌘ zweierlei.
fn hit(ctx: &egui::Context, m: Modifiers, k: Key) -> bool {
    ctx.input_mut(|i| (!MAC || i.modifiers.ctrl == m.ctrl) && i.modifiers.matches_exact(m) && i.consume_key(m, k))
}

/// Ziffer 0 der Reihe oben; unter Windows schreibt Strg+Alt+0 auf manchen Tastaturen „}“.
fn zero(ctx: &egui::Context, m: Modifiers) -> bool {
    let hit = hit(ctx, m, Key::Num0);
    if hit {
        ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Text(_))));
    }
    hit
}

impl Mindfrei {
    /// Tasten, die auch in Textfeldern und Fenstern gelten.
    pub(super) fn field_keys(&mut self, ctx: &egui::Context) {
        // Strg+Einfg, Umschalt+Einfg und Umschalt+Entf meldet unter Windows schon das Fenster
        if cfg!(target_os = "linux") {
            if hit(ctx, Modifiers::COMMAND, Key::Insert) {
                ctx.input_mut(|i| i.events.push(egui::Event::Copy));
            }
            if hit(ctx, Modifiers::SHIFT, Key::Delete) {
                ctx.input_mut(|i| i.events.push(egui::Event::Cut));
            }
            if hit(ctx, Modifiers::SHIFT, Key::Insert) {
                ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
            }
        }
        // „Nur Text einfügen“: ein Feld kennt ohnehin nur Text
        let plain = if MAC { Modifiers::COMMAND | Modifiers::ALT | Modifiers::SHIFT } else { Modifiers::COMMAND | Modifiers::SHIFT };
        if hit(ctx, plain, Key::V) {
            if self.edit.is_some() || ctx.memory(|m| m.focused().is_some()) {
                ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
            } else if !self.modal_open() {
                self.run("edit.paste.text");
            }
        }
    }

    /// Tasten für die Map und ihre Ansichten, wenn nicht geschrieben wird.
    pub(super) fn basic_keys(&mut self, ctx: &egui::Context) {
        let cmd = Modifiers::COMMAND;
        if MAC {
            if hit(ctx, cmd | Modifiers::CTRL, Key::V) {
                self.run("edit.pasteSpecial");
            }
        } else {
            for (k, id) in [(Key::C, "format.copy"), (Key::V, "format.paste"), (Key::P, "view.map"), (Key::O, "view.outline"), (Key::I, "file.print")] {
                if hit(ctx, cmd | Modifiers::ALT, k) {
                    self.run(id);
                }
            }
        }
        for (k, down) in [(Key::PageUp, false), (Key::PageDown, true)] {
            if hit(ctx, Modifiers::NONE, k) {
                self.page_by(down);
            }
        }
    }

    /// Zoom und Bereiche wie in Word: Strg+0 zeigt 100 %, F6 geht zum nächsten Bereich.
    pub(super) fn window_keys(&mut self, ctx: &egui::Context) {
        if zero(ctx, Modifiers::COMMAND | Modifiers::ALT) {
            self.run("view.fit");
        }
        if zero(ctx, Modifiers::COMMAND) {
            self.run("view.zoom100");
        }
        // hoch- und tiefgestellt; auf deutschen Tastaturen liegt „+“ dort, wo sonst „]“ ist.
        // Vor dem Zoom prüfen, denn der übersieht die Umschalttaste
        let shift_cmd = Modifiers::COMMAND | Modifiers::SHIFT;
        if self.edit.is_none() && ctx.memory(|m| m.focused().is_none()) {
            if [Key::Plus, Key::Equals, Key::CloseBracket].into_iter().any(|k| hit(ctx, shift_cmd, k)) {
                self.run("format.script.super");
            }
            if hit(ctx, shift_cmd, Key::Minus) {
                self.run("format.script.sub");
            }
        }
        if hit(ctx, Modifiers::COMMAND, Key::G) {
            self.run("find");
        }
        // auf dem Mac ersetzt Word mit ⌃H, denn ⌘H blendet dort das Programm aus
        if MAC && hit(ctx, Modifiers::CTRL, Key::H) {
            self.run("find.replace");
        }
        for (m, back) in [(Modifiers::NONE, false), (Modifiers::SHIFT, true)] {
            if hit(ctx, m, Key::F6) {
                self.next_region(ctx, back);
            }
        }
    }

    /// Einen Bildschirm weiter: Die Map verschiebt sich, die übrigen Ansichten rollen.
    fn page_by(&mut self, down: bool) {
        let Some(area) = self.dev.center.or(self.canvas_rect) else { return };
        // ein Rest des alten Ausschnitts bleibt als Anhalt stehen
        let by = area.height() * 0.9 * if down { -1.0 } else { 1.0 };
        if self.view == View::Map {
            self.glide.want();
            self.pan.y += by;
        } else {
            self.page_scroll = by;
        }
    }

    /// Weg von „Bild auf/ab“ an die Rollfläche der Ansicht geben.
    pub(in crate::app) fn take_page_scroll(&mut self, ui: &mut egui::Ui) {
        let by = std::mem::take(&mut self.page_scroll);
        if by != 0.0 {
            ui.scroll_with_delta(vec2(0.0, by));
        }
    }

    /// F6: Tastaturfokus zum nächsten Bereich, der etwas zum Bedienen hat; Umschalt+F6 rückwärts.
    fn next_region(&mut self, ctx: &egui::Context, back: bool) {
        let Some(work) = self.dev.center else { return };
        self.commit_edit();
        let focus = ctx.memory(|m| m.focused());
        let mut first: [Option<(Rect, egui::Id)>; 5] = [None; 5];
        let mut now = Region::Work;
        ctx.viewport(|v| {
            for (_, ws) in v.prev_pass.widgets.layers().filter(|(l, _)| l.order == egui::Order::Background) {
                for w in ws {
                    let r = region(w.interact_rect, work);
                    if Some(w.id) == focus {
                        now = r;
                    }
                    let usable = w.enabled && w.visible && w.sense.is_focusable() && w.interact_rect.is_positive();
                    let slot = &mut first[r as usize];
                    let before = |(o, _): &(Rect, egui::Id)| (w.interact_rect.top() / 12.0, w.interact_rect.left()) < (o.top() / 12.0, o.left());
                    if usable && slot.as_ref().is_none_or(before) {
                        *slot = Some((w.interact_rect, w.id));
                    }
                }
            }
        });
        let n = REGIONS.len();
        let at = REGIONS.iter().position(|&r| r == now).unwrap_or(0);
        for step in 1..=n {
            let r = REGIONS[(at + if back { n - step } else { step }) % n];
            if r == Region::Work {
                if let Some(f) = focus {
                    ctx.memory_mut(|m| m.surrender_focus(f));
                }
                return;
            }
            if let Some((_, id)) = first[r as usize] {
                ctx.memory_mut(|m| m.request_focus(id));
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests;
