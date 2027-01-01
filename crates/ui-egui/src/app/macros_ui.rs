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

impl MacroUi {
    pub(super) fn is_open(&self) -> bool {
        self.dlg.is_some()
    }

    /// Fehler im offenen Makro-Fenster
    pub(super) fn error(&self) -> Option<&str> {
        match self.dlg.as_ref()? {
            Dlg::Manage { error, .. } | Dlg::Save { error, .. } => error.as_deref(),
        }
    }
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
            self.status = match v["topics"].as_u64().unwrap_or(0) {
                1 => trf("Makro „{}“ ausgeführt", &[&name]),
                n => trf("Makro „{}“ ausgeführt ({} Themen)", &[&name, &n]),
            };
        }
    }

    fn read_macros(&mut self) {
        match macros::file().map(|f| macros::load(&f)) {
            Some(Ok(l)) => self.macros.list = l,
            Some(Err(e)) => {
                self.macros.list.clear();
                self.failed(&e);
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
        let (icon, label) = if on { (Icon::MacroStop, "Aufnahme beenden …") } else { (Icon::MacroRecord, "Makro aufzeichnen") };
        if office::menu_row(ui, k, Lead::Icon(icon), tr(label), "", false, true).clicked() {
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
        let text = if n == 1 { tr("● Aufnahme: 1 Schritt").to_string() } else { trf("● Aufnahme: {} Schritte", &[&n]) };
        // schmales Fenster: Den Platz brauchen die Seiten, der Wortlaut steht dann im Infotext
        let (shown, tip) = if ui.available_width() > 860.0 { (text, tr("Makro-Aufnahme beenden").to_string()) } else { (format!("● {n}"), format!("{text}\n{}", tr("Makro-Aufnahme beenden"))) };
        if ui.add(egui::Label::new(RichText::new(shown).size(12.5).color(k.link())).selectable(false).sense(egui::Sense::click())).tip(tip).clicked() {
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
            .button_if(ok, Role::Default, gate(steps > 0, "Es ist noch kein Schritt aufgezeichnet").and(!name.trim().is_empty(), gates::NO_NAME))
            .button("Weiter aufnehmen", Role::Cancel)
            .button("Verwerfen", Role::Aside)
            .show(ctx, |ui| {
                syslook::field_row(ui, |ui| {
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
                ui.label(match steps {
                    0 => tr("Noch kein Schritt aufgezeichnet.").to_string(),
                    1 => tr("1 Schritt aufgezeichnet.").to_string(),
                    n => trf("{} Schritte aufgezeichnet.", &[&n]),
                });
                if skipped > 0 {
                    ui.label(trf("Änderungen, die sich nicht aufzeichnen ließen: {}", &[&skipped]));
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
            .button_if("Ausführen", Role::Default, gate(some, "Noch keine Makros gespeichert.").and(idle, "Gerade läuft eine Aufnahme. Zuerst die Aufnahme beenden."))
            .button("Schließen", Role::Cancel)
            .button(rec, Role::Aside)
            .show(ctx, |ui| {
                ui.label(tr("Ein Makro wiederholt aufgezeichnete Änderungen an jedem ausgewählten Thema."));
                ui.add_space(8.0);
                let k = Tok::palette(ui.visuals().dark_mode);
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(290.0);
                        quick::list(ui, &k, "macro_list", 200.0, self.macros.list.len().max(1), |ui, i, w| {
                            let Some(m) = self.macros.list.get(i) else {
                                let r = ui.allocate_exact_size(vec2(w, 24.0), egui::Sense::hover()).0;
                                ui.painter().text(pos2(r.left() + 8.0, r.center().y), egui::Align2::LEFT_CENTER, tr("Noch keine Makros gespeichert."), egui::FontId::proportional(13.0), k.dim);
                                return;
                            };
                            let r = macro_row(ui, &k, w, &m.name, i == sel);
                            if r.clicked() {
                                sel = i;
                            }
                            twice |= r.double_clicked();
                        });
                    });
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 8.0;
                        let mut button = |label| ui.add_gated(gate(some, "Noch keine Makros gespeichert."), label, egui::Button::new(tr(label)).min_size(vec2(118.0, 26.0))).clicked();
                        rename = button("Umbenennen");
                        delete = button("Löschen");
                    });
                });
                if let Some(m) = self.macros.list.get(sel) {
                    ui.add_space(6.0);
                    let what = summary(m);
                    let text = if m.steps.len() == 1 { trf("1 Schritt: {}", &[&what]) } else { trf("{} Schritte: {}", &[&m.steps.len(), &what]) };
                    ui.label(RichText::new(text).weak());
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
        let r = Dialog::new(tr("Makro umbenennen")).width(320.0).button_if("OK", Role::Default, gate(!to.trim().is_empty(), gates::NO_NAME)).button("Abbrechen", Role::Cancel).show(ctx, |ui| {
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

/// Zeile in der Liste der Makros.
fn macro_row(ui: &mut egui::Ui, k: &Tok, w: f32, name: &str, on: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(w, 24.0), egui::Sense::click());
    if on || resp.hovered() {
        ui.painter().rect_filled(r, 3.0, if on { k.accent_soft } else { k.hover });
    }
    let mut job = egui::text::LayoutJob::simple_singleline(name.to_string(), egui::FontId::proportional(13.0), k.text);
    job.wrap = egui::text::TextWrapping::truncate_at_width((w - 16.0).max(20.0));
    let g = ui.painter().layout_job(job);
    let cut = g.elided;
    ui.painter().galley(pos2(r.left() + 8.0, r.center().y - g.size().y / 2.0), g, k.text);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::ListBoxOption, true, on, name));
    if cut { resp.on_hover_text(name) } else { resp }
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
