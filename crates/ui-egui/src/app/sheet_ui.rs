//! Normblätter in der Oberfläche: Vorlagen verwalten, als Vorlage speichern, importieren
//! und exportieren, Vorschau eines Blatts mit Rahmen und Schriftkopf.

use super::dialog::{Dialog, Role};
use super::*;
use crate::i18n::{tr, tr_dyn};
use mindfrei_core::sheet::{self, SheetTemplate};
use egui::RichText;
use serde_json::json;

/// Offener Dialog der Normblätter.
pub(super) enum SheetDlg {
    /// Vorlagen verwalten: Liste, gewählte Kennung, Umbenennen-Feld, Meldung
    Manage { list: Vec<SheetTemplate>, default: Option<String>, sel: Option<String>, rename: Option<String>, msg: Option<String>, ask_delete: bool },
    /// Schriftkopf und Rahmen der Map als Vorlage speichern
    Save { name: String, description: String, paper: bool, msg: Option<String> },
}

fn load() -> (Vec<SheetTemplate>, Option<String>) {
    let dir = sheet::library_dir();
    (sheet::all_templates(dir.as_deref()), dir.as_deref().and_then(sheet::default_template))
}

/// Name einer Vorlage in der Sprache der Oberfläche (eigene bleiben, wie sie heißen).
pub(super) fn template_name(t: &SheetTemplate) -> String {
    if t.builtin {
        tr_dyn(&t.name)
    } else {
        t.name.clone()
    }
}

impl Mindfrei {
    pub(super) fn open_sheet_manager(&mut self, sel: Option<String>) {
        let (list, default) = load();
        let ps = self.page_setup();
        let sel = sel.or_else(|| list.iter().find(|t| t.matches(&ps)).map(|t| t.id.clone())).or_else(|| list.first().map(|t| t.id.clone()));
        self.sheet_dlg = Some(SheetDlg::Manage { list, default, sel, rename: None, msg: None, ask_delete: false });
    }

    pub(super) fn open_sheet_save(&mut self) {
        let ps = self.page_setup();
        let (list, _) = load();
        // passt die Map zu einer eigenen Vorlage, deren Namen vorschlagen (zum Ersetzen)
        let name = list.iter().find(|t| !t.builtin && t.matches(&ps)).map_or_else(|| tr("Eigene Vorlage").to_string(), |t| t.name.clone());
        self.sheet_dlg = Some(SheetDlg::Save { name, description: String::new(), paper: false, msg: None });
    }

    pub(super) fn page_setup(&self) -> crate::page::PageSetup {
        self.s.map.style.page.as_deref().map(crate::page::PageSetup::decode).unwrap_or_default()
    }

    /// Schriftkopf und Rahmen der Map als Datei weitergeben.
    pub(super) fn export_sheet(&mut self, id: Option<&str>) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let base = match id.and_then(|i| sheet::find_template(sheet::library_dir().as_deref(), i)) {
                Some(t) => template_name(&t),
                None => self.title_text(),
            };
            let Some(p) = rfd::FileDialog::new().add_filter(tr("Normblatt-Vorlage"), &[sheet::EXT]).set_file_name(format!("{base}.{}", sheet::EXT)).save_file() else { return };
            let mut q = json!({"path": p.to_string_lossy()});
            match id {
                Some(i) => q["id"] = json!(i),
                None => q["name"] = json!(base),
            }
            if self.exec("sheet.export", q).is_some() {
                self.status = crate::i18n::trf("Vorlage exportiert: {}", &[&p.display()]);
            }
        }
        #[cfg(target_arch = "wasm32")]
        let _ = id;
    }

    /// Vorlagendatei in die eigenen Vorlagen aufnehmen und gleich anwenden.
    pub(super) fn import_sheet(&mut self) -> Option<String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let p = rfd::FileDialog::new().add_filter(tr("Normblatt-Vorlage"), &[sheet::EXT, "json"]).pick_file()?;
            self.commit_tb_edit();
            let r = self.exec("sheet.import", json!({"path": p.to_string_lossy(), "apply": true}))?;
            let name = r["name"].as_str().unwrap_or_default().to_string();
            self.status = crate::i18n::trf("Vorlage importiert: {}", &[&name]);
            r["id"].as_str().map(String::from)
        }
        #[cfg(target_arch = "wasm32")]
        None
    }

    pub(super) fn sheet_window(&mut self, ctx: &egui::Context) {
        let Some(mut dlg) = self.sheet_dlg.take() else { return };
        let k = ribbon::Tok::of(self.theme());
        let mut keep;
        match &mut dlg {
            SheetDlg::Save { name, description, paper, msg } => {
                let (list, _) = load();
                let exists = list.iter().any(|t| !t.builtin && t.name.eq_ignore_ascii_case(name.trim()));
                let ok = !name.trim().is_empty();
                let r = Dialog::new(tr("Als Vorlage speichern")).width(400.0).button_if("Speichern", Role::Default, ok).button("Abbrechen", Role::Cancel).show(ctx, |ui| {
                    super::dialog::hint(ui, tr("Schriftkopf (Felder, Aufteilung, Inhalte) und Rahmen dieser Map werden zur eigenen Vorlage."));
                    egui::Grid::new("pj_sheet_save").num_columns(2).spacing(vec2(10.0, 8.0)).show(ui, |ui| {
                        ui.label(tr("Name"));
                        ui.add(egui::TextEdit::singleline(name).desired_width(260.0));
                        ui.end_row();
                        ui.label(tr("Beschreibung"));
                        ui.add(egui::TextEdit::singleline(description).desired_width(260.0).hint_text(tr("wofür die Vorlage gedacht ist")));
                        ui.end_row();
                    });
                    ui.checkbox(paper, tr("Papierformat, Rand und Kopfzeile mitspeichern"));
                    if exists {
                        ui.label(RichText::new(tr("Eine eigene Vorlage mit diesem Namen wird ersetzt.")).color(k.accent));
                    }
                    if let Some(m) = msg {
                        ui.label(RichText::new(m.as_str()).color(Color32::from_rgb(0xc0, 0x39, 0x2b)));
                    }
                });
                keep = !r.cancel;
                if r.is("Speichern") {
                    self.commit_tb_edit();
                    match self.s.execute("sheet.save", json!({"name": name.trim(), "description": description.trim(), "paper": *paper, "overwrite": exists})) {
                        Ok(v) => {
                            self.status = crate::i18n::trf("Vorlage gespeichert: {}", &[&v["name"].as_str().unwrap_or_default()]);
                            keep = false;
                        }
                        Err(e) => *msg = Some(tr_dyn(&e)),
                    }
                }
            }
            SheetDlg::Manage { list, default, sel, rename, msg, ask_delete } => {
                let ps = self.page_setup();
                let current = sel.as_ref().and_then(|s| list.iter().find(|t| &t.id == s)).cloned();
                let mut action: Option<&str> = None;
                let r = Dialog::new(tr("Normblatt-Vorlagen")).width(660.0).button("Importieren …", Role::Aside).button("Schließen", Role::Cancel).show(ctx, |ui| {
                    // feste Höhe: die Trennlinie zwischen Liste und Vorschau füllt sonst den ganzen Bildschirm
                    ui.allocate_ui_with_layout(vec2(640.0, 400.0), egui::Layout::left_to_right(egui::Align::Min), |ui| {
                        ui.set_height(400.0);
                        // Liste links
                        ui.vertical(|ui| {
                            ui.set_width(230.0);
                            egui::ScrollArea::vertical().max_height(380.0).id_salt("pj_sheet_list").show(ui, |ui| {
                                for (head, builtin) in [("Mitgeliefert", true), ("Eigene Vorlagen", false)] {
                                    ui.label(RichText::new(tr(head)).small().strong().color(k.dim));
                                    let mut any = false;
                                    for t in list.iter().filter(|t| t.builtin == builtin) {
                                        any = true;
                                        let star = if default.as_deref() == Some(t.id.as_str()) { "  ★" } else { "" };
                                        // Vorlage dieser Map fett
                                        let mut label = RichText::new(format!("{}{star}", template_name(t)));
                                        if t.matches(&ps) {
                                            label = label.strong();
                                        }
                                        let resp = ui.selectable_label(sel.as_deref() == Some(t.id.as_str()), label).on_hover_text(tr_dyn(&t.description));
                                        if resp.clicked() {
                                            *sel = Some(t.id.clone());
                                            *rename = None;
                                            *msg = None;
                                            *ask_delete = false;
                                        }
                                        if resp.double_clicked() {
                                            action = Some("apply");
                                        }
                                    }
                                    if !any {
                                        ui.label(RichText::new(tr("Noch keine – „Als Vorlage speichern“ oder „Importieren“.")).small().weak());
                                    }
                                    ui.add_space(6.0);
                                }
                            });
                        });
                        ui.separator();
                        // Vorschau und Aktionen rechts
                        ui.vertical(|ui| {
                            let Some(t) = &current else {
                                ui.label(RichText::new(tr("Keine Vorlage gewählt.")).weak());
                                return;
                            };
                            let (rect, _) = ui.allocate_exact_size(vec2(390.0, 250.0), Sense::hover());
                            let mut preview = ps.clone();
                            t.apply(&mut preview);
                            paint_sheet_preview(ui.painter(), rect, &preview, &k);
                            ui.add_space(4.0);
                            if let Some(name) = rename.as_mut() {
                                ui.horizontal(|ui| {
                                    let e = ui.add(egui::TextEdit::singleline(name).desired_width(240.0));
                                    if ui.button(tr("OK")).clicked() || (e.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) {
                                        action = Some("rename");
                                    }
                                });
                            } else {
                                ui.label(RichText::new(template_name(t)).strong().size(15.0));
                            }
                            if !t.description.is_empty() {
                                ui.label(RichText::new(tr_dyn(&t.description)).small());
                            }
                            ui.horizontal_wrapped(|ui| {
                                let dim = |s: String| RichText::new(s).small().color(k.dim);
                                ui.label(dim(crate::i18n::trf("{} Felder", &[&t.title_block.fields.len()])));
                                ui.label(dim(match t.frame {
                                    None => tr("Rahmen bleibt, wie er ist").to_string(),
                                    Some(f) => tr(f.kind.name()).to_string(),
                                }));
                                if t.frame.is_some_and(|f| f.on() && f.filing) {
                                    ui.label(dim(tr("Heftrand").to_string()));
                                }
                                if let Some(p) = &t.paper {
                                    ui.label(dim(if p.0 == "custom" { tr("Frei").to_string() } else { p.0.clone() }));
                                }
                            });
                            ui.add_space(6.0);
                            ui.horizontal_wrapped(|ui| {
                                if ui.button(tr("Anwenden")).on_hover_text(tr("Schriftkopf und Rahmen dieser Vorlage auf die Map übernehmen – eingetragene Inhalte bleiben")).clicked() {
                                    action = Some("apply");
                                }
                                let is_def = default.as_deref() == Some(t.id.as_str());
                                if ui.button(tr(if is_def { "Standard aufheben" } else { "Als Standard" })).on_hover_text(tr("Neue Maps bekommen diese Vorlage")).clicked() {
                                    action = Some("default");
                                }
                                if ui.button(tr("Exportieren …")).on_hover_text(tr("Vorlage als Datei speichern, z. B. zum Weitergeben")).clicked() {
                                    action = Some("export");
                                }
                                if ui.add_enabled(!t.builtin, egui::Button::new(tr("Umbenennen"))).clicked() {
                                    *rename = Some(t.name.clone());
                                }
                                if ui.add_enabled(!t.builtin && !*ask_delete, egui::Button::new(tr("Löschen"))).clicked() {
                                    *ask_delete = true;
                                }
                            });
                            // Löschen lässt sich nicht rückgängig machen: erst nachfragen
                            if *ask_delete {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(RichText::new(crate::i18n::trf("Vorlage „{}“ endgültig löschen?", &[&t.name])).color(Color32::from_rgb(0xc0, 0x39, 0x2b)));
                                    if ui.button(tr("Löschen")).clicked() {
                                        action = Some("delete");
                                    }
                                    if ui.button(tr("Abbrechen")).clicked() {
                                        *ask_delete = false;
                                    }
                                });
                            }
                            if let Some(m) = msg {
                                ui.label(RichText::new(m.as_str()).small().color(k.accent));
                            }
                        });
                    });
                });
                keep = !r.cancel;
                if r.is("Importieren …") {
                    action = Some("import");
                }
                if let Some(a) = action {
                    *ask_delete = false;
                    let id = sel.clone().unwrap_or_default();
                    let res: Result<String, String> = match a {
                        "apply" => {
                            self.commit_tb_edit();
                            self.tb_sel = None;
                            match self.exec("sheet.apply", json!({"id": id})) {
                                Some(_) => Ok(tr("Vorlage angewendet.").to_string()),
                                None => Err(self.status.clone()),
                            }
                        }
                        "default" => {
                            let on = default.as_deref() != Some(id.as_str());
                            self.s.execute("sheet.setDefault", json!({"id": if on { json!(id) } else { json!(null) }})).map(|_| tr(if on { "Neue Maps bekommen diese Vorlage." } else { "Neue Maps bekommen keine Vorlage." }).to_string())
                        }
                        "export" => {
                            self.export_sheet(Some(&id));
                            Ok(self.status.clone())
                        }
                        "rename" => {
                            let n = rename.take().unwrap_or_default();
                            self.s.execute("sheet.rename", json!({"id": id, "name": n})).map(|_| tr("Umbenannt.").to_string())
                        }
                        "delete" => self.s.execute("sheet.delete", json!({"id": id})).map(|_| {
                            *sel = None;
                            tr("Gelöscht.").to_string()
                        }),
                        _ => match self.import_sheet() {
                            Some(new_id) => {
                                *sel = Some(new_id);
                                Ok(self.status.clone())
                            }
                            None => Ok(String::new()),
                        },
                    };
                    let (l, d) = load();
                    *list = l;
                    *default = d;
                    if sel.as_ref().is_none_or(|s| !list.iter().any(|t| &t.id == s)) {
                        *sel = list.first().map(|t| t.id.clone());
                    }
                    *msg = Some(match res {
                        Ok(m) => m,
                        Err(e) => tr_dyn(&e),
                    })
                    .filter(|m| !m.is_empty());
                }
            }
        }
        if keep && self.sheet_dlg.is_none() {
            self.sheet_dlg = Some(dlg);
        }
    }
}

/// Kleines Blatt mit Rahmen und Schriftkopf (Vorschau in der Verwaltung).
pub(super) fn paint_sheet_preview(p: &egui::Painter, rect: Rect, ps: &crate::page::PageSetup, k: &ribbon::Tok) {
    let mut o = ps.clone();
    // Vorschau immer quer, damit Rahmen und Kasten gut zu sehen sind
    o.orientation = crate::page::Orientation::Landscape;
    let sheet = o.page_pt(2.0, 1.0);
    let s = (rect.width() / sheet.0).min(rect.height() / sheet.1) * 0.96;
    let size = vec2(sheet.0, sheet.1) * s;
    let top = rect.center() - size / 2.0;
    let paper = Rect::from_min_size(top, size);
    p.rect_filled(paper.translate(vec2(2.0, 3.0)), 1.0, Color32::from_black_alpha(40));
    p.rect_filled(paper, 1.0, Color32::WHITE);
    p.rect_stroke(paper, 1.0, Stroke::new(1.0, k.border), StrokeKind::Outside);
    let ink = Color32::from_gray(40);
    super::draw::paint_frame(p, &o, sheet, top, s, ink);
    if o.title_block.visible() {
        let vars = crate::page::PageVars { title: tr("Titel").to_string(), date: chrono::Local::now().format("%d.%m.%Y").to_string(), page: 1, pages: 1, scale: "100 %".into(), format: tr_dyn(&o.short_label_for(sheet)), ..Default::default() };
        super::draw::paint_title_block(p, &o, sheet, top, s, &vars, Color32::WHITE, ink);
        // Felder ohne lesbare Schrift: Bezeichnungen als feine Striche andeuten
        if crate::page::TB_LABEL_PT * s < 3.0 {
            let (_, cells) = o.title_cells(sheet);
            for c in cells {
                let a = top + vec2(c.x + 1.5 * crate::page::MM_TO_PT, c.y + c.h * 0.62) * s;
                let w = (c.w * 0.55 * s).min(c.w * s - 4.0).max(2.0);
                p.line_segment([a, a + vec2(w, 0.0)], Stroke::new(if c.big { 2.0 } else { 1.0 }, ink.gamma_multiply(if c.big { 0.8 } else { 0.4 })));
            }
        }
    }
}
