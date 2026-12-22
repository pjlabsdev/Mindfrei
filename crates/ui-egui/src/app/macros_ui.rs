//! Makros in der Oberfläche: Menü im Register Ansicht, Fenster „Makros“ und „Makro speichern“,
//! Anzeige der laufenden Aufnahme in der Statusleiste. Die Arbeit macht `mindfrei_core::macros`.

use super::*;
use crate::i18n::{tr, tr_dyn, trf};
use egui::RichText;
use mindfrei_core::macros::{self, Macro};
use icons::Icon;
use ribbon::Tok;
use sheet_ui::office::{self, Lead};

/// Vorsilbe für „dieses Makro ausführen“ als Befehl der Oberfläche
const RUN: &str = "macro.run:";
/// So viele Makros stehen direkt im Menü; alle anderen im Fenster
const IN_MENU: usize = 12;

/// Zustand der Makro-Fenster.
#[derive(Default)]
pub struct MacroUi {
    /// zuletzt gelesene Liste
    list: Vec<Macro>,
    dlg: Option<Dlg>,
}

enum Dlg {
    /// Verwaltung: gewähltes Makro, neuer Name beim Umbenennen, Rückfrage beim Löschen
    Manage { sel: usize, rename: Option<String>, delete: bool, error: Option<String> },
    /// Ende der Aufnahme: Name
    Save { name: String, error: Option<String> },
}

impl Mindfrei {
    /// Führt einen Makro-Befehl der Oberfläche aus; `false`, wenn `id` keiner ist.
    pub(super) fn run_macro(&mut self, id: &str) -> bool {
        match id {
            "macro.manage" => {
                self.commit_edit();
                self.read_macros();
                self.macros.dlg = Some(Dlg::Manage { sel: 0, rename: None, delete: false, error: None });
            }
            "macro.record" => {
                self.commit_edit();
                if self.s.recorder.is_some() {
                    self.read_macros();
                    self.macros.dlg = Some(Dlg::Save { name: self.free_macro_name(), error: None });
                } else if self.exec("macro.record", json!({})).is_some() {
                    self.status = "Die Aufnahme läuft: Jede Änderung wird aufgezeichnet.".into();
                }
            }
            _ => match id.strip_prefix(RUN) {
                Some(name) => self.play_macro(name),
                None => return false,
            },
        }
        true
    }

    /// Makro auf alle ausgewählten Themen anwenden.
    fn play_macro(&mut self, name: &str) {
        self.commit_edit();
        let ids = self.targets();
        if let Some(v) = self.exec("macro.run", json!({"name": name, "ids": ids})) {
            self.multi.clear();
            self.reveal(self.s.sel);
            self.status = trf("Makro „{}“ ausgeführt ({} Themen)", &[&name, &v["topics"].as_u64().unwrap_or(0)]);
        }
    }

    fn read_macros(&mut self) {
        match macros::file().map(|f| macros::load(&f)) {
            Some(Ok(l)) => self.macros.list = l,
            Some(Err(e)) => {
                self.macros.list.clear();
                self.status = e;
            }
            None => self.macros.list.clear(),
        }
    }

    fn has_macro(&self, name: &str) -> bool {
        let n = name.trim().to_lowercase();
        self.macros.list.iter().any(|m| m.name.to_lowercase() == n)
    }

    /// „Makro1“, „Makro2“ …: der erste freie Name, wie Word ihn vorschlägt.
    fn free_macro_name(&self) -> String {
        (1..).map(|i| trf("Makro{}", &[&i])).find(|n| !self.has_macro(n)).unwrap_or_default()
    }

    /// Aufnahme in das gerade geöffnete Dokument mitnehmen.
    pub(super) fn carry_recording(&mut self, new: &mut Session) {
        new.recorder = self.s.recorder.take();
        if let Some(r) = &mut new.recorder {
            r.new_document();
        }
    }

    /// Inhalt des Menüs „Makros“.
    pub(super) fn macro_menu(&mut self, ui: &mut egui::Ui, k: &Tok, opened: bool) {
        if opened {
            self.read_macros();
        }
        ui.set_width(250.0);
        let on = self.s.recorder.is_some();
        let mut run: Option<String> = None;
        if office::menu_row(ui, k, Lead::Icon(Icon::Macro), tr("Makros anzeigen …"), "", false, true).clicked() {
            run = Some("macro.manage".into());
        }
        let label = if on { "Aufnahme beenden …" } else { "Makro aufzeichnen" };
        if office::menu_row(ui, k, Lead::None, tr(label), "", false, true).clicked() {
            run = Some("macro.record".into());
        }
        if !on && !self.macros.list.is_empty() {
            ui.separator();
            for m in self.macros.list.iter().take(IN_MENU) {
                if office::menu_row(ui, k, Lead::None, &m.name, "", false, true).clicked() {
                    run = Some(format!("{RUN}{}", m.name));
                }
            }
        }
        if let Some(id) = run {
            self.run(&id);
            ui.close();
        }
    }

    /// Laufende Aufnahme in der Statusleiste; ein Klick beendet sie.
    pub(super) fn macro_status(&mut self, ui: &mut egui::Ui, k: &Tok) {
        use syslook::Tips as _;
        let Some(n) = self.s.recorder.as_ref().map(|r| r.len()) else { return };
        ui.add_space(14.0);
        let text = RichText::new(trf("● Aufnahme: {} Schritte", &[&n])).size(12.5).color(k.accent);
        if ui.add(egui::Label::new(text).selectable(false).sense(egui::Sense::click())).tip(tr("Makro-Aufnahme beenden")).clicked() {
            self.run("macro.record");
        }
    }

    pub(super) fn macro_window(&mut self, ctx: &egui::Context) {
        let Some(dlg) = self.macros.dlg.take() else { return };
        self.macros.dlg = match dlg {
            Dlg::Save { name, error } => self.save_macro_dialog(ctx, name, error),
            Dlg::Manage { sel, rename: Some(to), error, .. } => self.rename_macro_dialog(ctx, sel, to, error),
            Dlg::Manage { sel, delete: true, .. } => self.delete_macro_dialog(ctx, sel),
            Dlg::Manage { sel, error, .. } => self.manage_macros_dialog(ctx, sel, error),
        };
    }

    fn save_macro_dialog(&mut self, ctx: &egui::Context, mut name: String, mut error: Option<String>) -> Option<Dlg> {
        use dialog::{Dialog, Role};
        // Dokument geschlossen oder Aufnahme anderswo beendet
        let (steps, skipped) = self.s.recorder.as_ref().map(|r| (r.len(), r.skipped()))?;
        let exists = self.has_macro(&name);
        let ok = if exists { "Ersetzen" } else { "Speichern" };
        let r = Dialog::new(tr("Makro speichern"))
            .width(380.0)
            .button_if(ok, Role::Default, steps > 0 && !name.trim().is_empty())
            .button("Weiter aufnehmen", Role::Cancel)
            .button("Verwerfen", Role::Aside)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(tr("Name:"));
                    let field = ui.add(egui::TextEdit::singleline(&mut name).desired_width(290.0));
                    if ui.memory(|m| m.focused().is_none()) {
                        field.request_focus();
                    }
                    if field.changed() {
                        error = None;
                    }
                });
                ui.add_space(6.0);
                ui.label(if steps == 0 { tr("Noch kein Schritt aufgezeichnet.").to_string() } else { trf("{} Schritte aufgezeichnet.", &[&steps]) });
                if skipped > 0 {
                    ui.label(trf("{} Änderungen ließen sich nicht aufzeichnen, zum Beispiel Ziehen mit der Maus.", &[&skipped]));
                }
                if exists {
                    ui.label(tr("Ein Makro mit diesem Namen gibt es schon."));
                }
                if let Some(e) = &error {
                    ui.colored_label(ui.visuals().error_fg_color, tr_dyn(e));
                }
            });
        if r.is("Verwerfen") {
            self.exec("macro.discard", json!({}));
            self.status = "Aufnahme verworfen".into();
            return None;
        }
        if r.is(ok) {
            match self.s.execute("macro.stop", json!({"name": name, "replace": exists})) {
                Ok(v) => {
                    self.status = trf("Makro „{}“ gespeichert", &[&v["name"].as_str().unwrap_or("")]);
                    return None;
                }
                Err(e) => error = Some(e),
            }
        }
        (!r.cancel).then_some(Dlg::Save { name, error })
    }

    fn manage_macros_dialog(&mut self, ctx: &egui::Context, mut sel: usize, error: Option<String>) -> Option<Dlg> {
        use dialog::{Dialog, Role};
        let (mut rename, mut delete, mut twice) = (false, false, false);
        sel = sel.min(self.macros.list.len().saturating_sub(1));
        let idle = self.s.recorder.is_none();
        let some = !self.macros.list.is_empty();
        let rec = if idle { "Aufzeichnen" } else { "Aufnahme beenden …" };
        let r = Dialog::new(tr("Makros"))
            .width(420.0)
            .button_if("Ausführen", Role::Default, some && idle)
            .button("Schließen", Role::Cancel)
            .button(rec, Role::Aside)
            .show(ctx, |ui| {
                ui.label(tr("Ein Makro wiederholt aufgezeichnete Änderungen an jedem ausgewählten Thema."));
                ui.add_space(8.0);
                ui.horizontal_top(|ui| {
                    egui::Frame::new().stroke(ui.visuals().widgets.noninteractive.bg_stroke).inner_margin(4.0).show(ui, |ui| {
                        egui::ScrollArea::vertical().max_height(200.0).min_scrolled_height(200.0).auto_shrink([false, false]).max_width(280.0).show(ui, |ui| {
                            for (i, m) in self.macros.list.iter().enumerate() {
                                let r = ui.add(egui::Button::selectable(i == sel, m.name.as_str()).min_size(vec2(272.0, 24.0)));
                                if r.clicked() {
                                    sel = i;
                                }
                                twice |= r.double_clicked();
                            }
                            if !some {
                                ui.label(RichText::new(tr("Noch keine Makros gespeichert.")).weak());
                            }
                        });
                    });
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 8.0;
                        let size = vec2(110.0, 26.0);
                        rename = ui.add_enabled(some, egui::Button::new(tr("Umbenennen")).min_size(size)).clicked();
                        delete = ui.add_enabled(some, egui::Button::new(tr("Löschen")).min_size(size)).clicked();
                    });
                });
                if let Some(m) = self.macros.list.get(sel) {
                    ui.add_space(6.0);
                    ui.label(RichText::new(trf("{} Schritte: {}", &[&m.steps.len(), &summary(m)])).weak());
                }
                if let Some(e) = &error {
                    ui.colored_label(ui.visuals().error_fg_color, tr_dyn(e));
                }
            });
        let name = self.macros.list.get(sel).map(|m| m.name.clone()).unwrap_or_default();
        if r.is(rec) {
            self.run("macro.record");
            // das Beenden öffnet sein eigenes Fenster
            return self.macros.dlg.take();
        }
        if r.is("Ausführen") || twice && idle {
            self.play_macro(&name);
            return None;
        }
        (!r.cancel).then_some(Dlg::Manage { sel, rename: rename.then_some(name), delete, error })
    }

    fn rename_macro_dialog(&mut self, ctx: &egui::Context, sel: usize, mut to: String, mut error: Option<String>) -> Option<Dlg> {
        use dialog::{Dialog, Role};
        let from = self.macros.list.get(sel)?.name.clone();
        let r = Dialog::new(tr("Makro umbenennen")).width(320.0).button_if("OK", Role::Default, !to.trim().is_empty()).button("Abbrechen", Role::Cancel).show(ctx, |ui| {
            let field = ui.add(egui::TextEdit::singleline(&mut to).desired_width(320.0));
            if ui.memory(|m| m.focused().is_none()) {
                field.request_focus();
            }
            if let Some(e) = &error {
                ui.colored_label(ui.visuals().error_fg_color, tr_dyn(e));
            }
        });
        if r.is("OK") {
            match self.s.execute("macro.rename", json!({"name": from, "to": to})) {
                Ok(v) => {
                    self.read_macros();
                    let sel = self.macros.list.iter().position(|m| Some(m.name.as_str()) == v["name"].as_str()).unwrap_or(0);
                    return Some(Dlg::Manage { sel, rename: None, delete: false, error: None });
                }
                Err(e) => error = Some(e),
            }
        }
        let rename = (!r.cancel).then_some(to);
        let error = error.filter(|_| rename.is_some());
        Some(Dlg::Manage { sel, rename, delete: false, error })
    }

    fn delete_macro_dialog(&mut self, ctx: &egui::Context, sel: usize) -> Option<Dlg> {
        use dialog::{Dialog, Role};
        let name = self.macros.list.get(sel)?.name.clone();
        let r = Dialog::new(tr("Makro löschen")).width(320.0).button("Löschen", Role::Default).button("Abbrechen", Role::Cancel).show(ctx, |ui| {
            ui.label(trf("Makro „{}“ löschen? Das lässt sich nicht rückgängig machen.", &[&name]));
        });
        let mut error = None;
        if r.is("Löschen") {
            error = self.s.execute("macro.delete", json!({"name": name})).err();
            self.read_macros();
        }
        Some(Dlg::Manage { sel, rename: None, delete: !r.cancel && !r.is("Löschen"), error })
    }
}

#[cfg(test)]
impl MacroUi {
    /// Jedes Fenster einmal, für die Prüfung der Übersetzung.
    pub(super) fn samples() -> Vec<MacroUi> {
        let step = |c: &str| macros::Step { cmd: c.into(), at: Default::default(), params: json!({}) };
        let list = vec![Macro { name: "Alpha".into(), steps: vec![step("node.addChild"), step("node.font")] }];
        let manage = |rename, delete| Dlg::Manage { sel: 0, rename, delete, error: None };
        [
            (list.clone(), manage(None, false)),
            (Vec::new(), manage(None, false)),
            (list.clone(), manage(Some("Beta".into()), false)),
            (list.clone(), manage(None, true)),
            (list.clone(), Dlg::Save { name: "Alpha".into(), error: None }),
            (list, Dlg::Save { name: "Gamma".into(), error: None }),
        ]
        .into_iter()
        .map(|(list, dlg)| MacroUi { list, dlg: Some(dlg) })
        .collect()
    }
}

/// Die ersten Schritte in Worten: „Unterpunkt anlegen, Text ändern, Fett …“.
fn summary(m: &Macro) -> String {
    let mut out: Vec<String> = m.steps.iter().take(4).map(|s| tr_dyn(mindfrei_core::engine::find_command(&s.cmd).map_or(s.cmd.as_str(), |c| c.label))).collect();
    if m.steps.len() > out.len() {
        out.push("…".into());
    }
    out.join(", ")
}

#[cfg(test)]
mod tests;
