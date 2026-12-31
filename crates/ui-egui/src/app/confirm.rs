//! Hilfefenster und Rückfragen.

use super::*;

impl Mindfrei {
    pub(super) fn help_windows(&mut self, ctx: &egui::Context) {
        use dialog::{Dialog, Role};
        self.recent_windows(ctx);
        self.risky_window(ctx);
        if self.show_help {
            let recording = self.key_rec.recording;
            // Eingabetaste gehört der Aufnahme eigener Tastenkürzel
            let r = Dialog::new(crate::i18n::tr("Tastenkürzel")).width(460.0).no_enter().button("Schließen", Role::Cancel).show(ctx, |ui| {
                egui::ScrollArea::vertical().max_height(ctx.content_rect().height() * 0.6).follow(ui, |ui| {
                    egui::Grid::new("keys").num_columns(2).spacing(vec2(24.0, 6.0)).striped(true).show(ui, |ui| {
                        for (k, what) in settings::shortcuts() {
                            ui.label(egui::RichText::new(keys(k)).strong());
                            ui.label(settings::shortcut_text(what));
                            ui.end_row();
                        }
                    });
                    ui.separator();
                    ui.label(crate::app::dialog::lead(ui, crate::i18n::tr("Eigene Tastenkürzel")));
                    self.custom_keys_ui(ui);
                });
            });
            if r.cancel && !recording {
                self.show_help = false;
            }
        }
        if self.show_about {
            let r = Dialog::new(crate::i18n::tr("Über Mindfrei")).width(380.0).button("OK", Role::Default).show(ctx, |ui| {
                ui.label(egui::RichText::new(format!("Mindfrei {}", env!("CARGO_PKG_VERSION"))).size(18.0).strong());
                ui.label(crate::i18n::trf("Build {}", &[&mindfrei_core::build::number()]));
                ui.label(crate::i18n::tr("Nativer Mindmap-Editor in Rust."));
                ui.add_space(6.0);
                ui.label(crate::i18n::tr("Code: MIT oder Apache-2.0"));
                ui.label(crate::i18n::tr("Menüband nach dem Vorbild von GridCraft (MIT/Apache-2.0)"));
                ui.label(crate::i18n::trf("Schriften: {} freie Schriften (SIL Open Font License, Apache-2.0)", &[&crate::fonts::FONTS.len()]));
                if let Some(name) = Self::system_ui_font() {
                    ui.label(crate::i18n::trf("Oberfläche: {} (Systemschrift, nicht mitgeliefert)", &[&crate::i18n::tr_dyn(name)]));
                }
                ui.hyperlink_to("github.com/pjlabsdev/Mindfrei", "https://github.com/pjlabsdev/Mindfrei");
            });
            if r.cancel || r.pressed.is_some() {
                self.show_about = false;
            }
        }
    }

    pub(super) fn confirm_dialog(&mut self, ctx: &egui::Context) {
        use dialog::{Dialog, Role};
        // die Frage nach der fremden Änderung kommt zuerst
        if !self.confirm || self.disk_conflict {
            return;
        }
        let name = self.title_text();
        // wie in Word: Speichern (Standard), Nicht speichern, Abbrechen
        let error = self.dialog_error.clone();
        let r = Dialog::new("Mindfrei")
            .id("ungespeichert")
            .width(380.0)
            .button("Speichern", Role::Default)
            .button("Nicht speichern", Role::Plain)
            .button("Abbrechen", Role::Cancel)
            .show(ctx, |ui| {
                ui.label(crate::app::dialog::lead(ui, crate::i18n::trf("Möchten Sie die Änderungen an „{}“ speichern?", &[&name])));
                ui.add_space(2.0);
                dialog::hint(ui, crate::i18n::tr("Wenn Sie nicht speichern, gehen Ihre Änderungen verloren."));
                if let Some(e) = &error {
                    ui.add_space(4.0);
                    let red = if ui.visuals().dark_mode { Color32::from_rgb(255, 153, 153) } else { Color32::from_rgb(164, 38, 44) };
                    ui.add(egui::Label::new(egui::RichText::new(e).color(red)).wrap());
                }
            });
        let choice = if r.cancel {
            Some(Decision::Cancel)
        } else if r.is("Speichern") {
            Some(Decision::Accept)
        } else if r.is("Nicht speichern") {
            Some(Decision::Discard)
        } else {
            Self::save_answer(ctx)
        };
        if let Some(c) = choice {
            self.resolve_confirmation(c);
            if self.allow_close {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    /// Die Datei hat inzwischen jemand anders geändert (z. B. ein Assistent über MCP), verschoben oder
    /// gelöscht: nicht still überschreiben oder neu anlegen, sondern fragen.
    pub(super) fn disk_conflict_dialog(&mut self, ctx: &egui::Context) {
        use dialog::{Dialog, Role};
        if !self.disk_conflict {
            return;
        }
        let name = self.title_text();
        const MERGE: &str = "Zusammenführen";
        const OTHER: &str = "Unter anderem Namen speichern";
        let (what, why, first, second) = if self.disk_gone {
            (
                crate::i18n::trf("„{}“ wurde inzwischen verschoben, umbenannt oder gelöscht.", &[&name]),
                crate::i18n::tr("Mindfrei legt die Datei nicht von selbst neu an, denn nach einem Verschieben gäbe es sie sonst zweimal."),
                OTHER,
                "Hier neu anlegen",
            )
        } else if self.disk_merge {
            (
                crate::i18n::trf("„{}“ hat inzwischen jemand anders geändert.", &[&name]),
                crate::i18n::tr("Beim Zusammenführen bleiben die Änderungen von beiden erhalten. Haben beide denselben Text geändert, gilt Ihrer; den anderen finden Sie unter „Überprüfen“."),
                MERGE,
                OTHER,
            )
        } else {
            (
                crate::i18n::trf("„{}“ wurde inzwischen von einem anderen Programm geändert.", &[&name]),
                crate::i18n::tr("Beim Überschreiben gehen die Änderungen des anderen Programms verloren. Unter anderem Namen bleiben beide Fassungen erhalten."),
                OTHER,
                "Überschreiben",
            )
        };
        let r = Dialog::new("Mindfrei")
            .id("dateikonflikt")
            .width(420.0)
            .button(first, Role::Default)
            .button(second, Role::Plain)
            .button("Abbrechen", Role::Cancel)
            .show(ctx, |ui| {
                ui.label(crate::app::dialog::lead(ui, what));
                ui.add_space(2.0);
                dialog::hint(ui, why);
            });
        let choice = if r.cancel {
            Decision::Cancel
        } else if r.is(OTHER) {
            Decision::Accept
        } else if r.is(MERGE) {
            Decision::Merge
        } else if r.is(first) || r.is(second) {
            Decision::Discard
        } else {
            return;
        };
        self.resolve_disk_conflict(choice);
        if self.allow_close {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    /// Merge: zusammenführen, Accept: unter anderem Namen, Discard: die fremde Fassung ersetzen oder die verschwundene neu
    /// anlegen, Cancel: nichts speichern.
    pub(super) fn resolve_disk_conflict(&mut self, choice: Decision) {
        self.disk_conflict = false;
        let saved = match choice {
            Decision::Merge => self.merge_and_save(),
            Decision::Accept => self.save(true),
            Decision::Discard => {
                // die bekannte Prüfsumme vergessen: das nächste Speichern ersetzt die Datei
                self.s.disk = None;
                self.save(false)
            }
            Decision::Cancel => false,
        };
        if !saved {
            // AutoSpeichern fragt nicht gleich wieder; erst nach dem nächsten Speichern von Hand
            self.autosave_pause_until = f64::INFINITY;
        } else if self.confirm {
            // war Teil von „Änderungen speichern?“ beim Schließen oder Öffnen: dort weitermachen
            self.resolve_confirmation(Decision::Accept);
        }
    }

    /// Antwort auf „Änderungen speichern?“. Scheitert das Speichern, bleibt die Rückfrage
    /// mit der Fehlermeldung offen; die Sitzung bleibt in jedem Fall erhalten.
    pub(super) fn resolve_confirmation(&mut self, choice: Decision) {
        if !self.confirm || (choice == Decision::Accept && !self.save(false)) {
            return;
        }
        self.confirm = false;
        self.dialog_error = None;
        let pending = std::mem::replace(&mut self.pending, Pending::None);
        match choice {
            Decision::Cancel | Decision::Merge => {}
            Decision::Discard if pending == Pending::Close => {
                self.s.dirty = false;
                self.discarded = true;
                self.do_pending(pending);
            }
            // Bei Abbruch oder Lesefehler im folgenden Dateidialog bleibt die bisherige
            // Sitzung samt Änderungsstatus erhalten.
            _ => self.do_pending(pending),
        }
    }
}
