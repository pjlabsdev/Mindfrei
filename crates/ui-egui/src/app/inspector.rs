//! Seitenleiste mit den Eigenschaften des gewählten Punkts.

use crate::app::syslook::{pane_button, pane_menu, pane_toggle, popup, SysUi as _};
use super::icons::Icon;
use super::*;

mod title_block;

impl Mindfrei {
    pub(super) fn inspector(&mut self, ui: &mut egui::Ui) {
        // Schriftkopf-Werkzeuge offen (Klick auf den Schriftkopf): seine Eigenschaften zeigen
        if self.tb_tools {
            self.title_block_inspector(ui);
            return;
        }
        let id = self.s.sel;
        let depth = self.s.map.depth(id);
        ui.add_space(6.0);
        ui.heading(crate::i18n::tr("Eigenschaften"));
        ui.add_space(4.0);


        ui.label(crate::i18n::tr("Text"));
        let mut text = self.s.map.nodes[id].text.clone();
        let r = ui.add(egui::TextEdit::multiline(&mut text).desired_rows(2).desired_width(f32::INFINITY));
        self.panel_snap(&r);
        if r.changed() {
            self.s.map.nodes[id].text.clone_from(&text);
            self.s.rec_typed("node.edit", id, json!({"newText": text}));
            self.run_search();
        }

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(crate::i18n::tr("Notiz"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // Aufzählungsformate wie in Word: Punkt, Zahl, römisch, Buchstaben, Klammern
                let list = pane_menu(ui, crate::i18n::tr("Aufzählung")).tip(crate::i18n::tr("Zeilen der Notiz als Liste: Punkte, Zahlen, Buchstaben …"));
                popup(&list).show(|ui| {
                    for (style, label) in [
                        ("bullet", "• Punkt"),
                        ("dash", "– Strich"),
                        ("check", "☐ Kästchen"),
                        ("number", "1. 2. 3."),
                        ("paren", "1) 2) 3)"),
                        ("parens", "(1) (2) (3)"),
                        ("roman", "I. II. III."),
                        ("romanLower", "i. ii. iii."),
                        ("letter", "A. B. C."),
                        ("letterLower", "a) b) c)"),
                        ("none", "Ohne Aufzählung"),
                    ] {
                        if ui.button(crate::i18n::tr(label)).clicked() {
                            self.exec_sel("note.list", json!({"style": style}));
                            ui.close();
                        }
                    }
                });
            });
        });
        let mut note = self.s.map.nodes[id].note.clone();
        let r = ui.add(
            egui::TextEdit::multiline(&mut note)
                .desired_rows(5)
                .desired_width(f32::INFINITY)
                .hint_text(crate::i18n::tr("Details, Quellen, Gedanken …")),
        );
        if self.focus_note {
            r.request_focus();
            self.focus_note = false;
        }
        self.panel_snap(&r);
        if r.changed() {
            self.s.map.nodes[id].note.clone_from(&note);
            self.s.rec_typed("node.set", id, json!({"note": note}));
        }

        ui.add_space(4.0);
        ui.label(crate::i18n::tr("Link"));
        let mut link = self.s.map.nodes[id].link.clone().unwrap_or_default();
        let r = ui.add(egui::TextEdit::singleline(&mut link).hint_text(crate::i18n::tr("https://…")).desired_width(f32::INFINITY));
        if self.focus_link {
            r.request_focus();
            self.focus_link = false;
        }
        self.panel_snap(&r);
        if r.changed() {
            self.s.map.nodes[id].link = (!link.trim().is_empty()).then(|| link.clone());
            self.s.rec_typed("node.set", id, json!({"link": link.trim()}));
        }
        if let Some(l) = self.s.map.nodes[id].link.clone() {
            // über denselben Weg wie in der Map: auch Punkte, Dateien und Adressen ohne https://
            if ui.link(crate::i18n::tr("Link öffnen ↗")).tip(l).clicked() {
                let ctx = ui.ctx().clone();
                self.follow_link(&ctx, id);
            }
        }

        ui.add_space(8.0);
        ui.separator();
        ui.label(crate::i18n::tr(if depth >= 2 { "Markierung" } else { "Füllung" }));
        ui.horizontal_wrapped(|ui| {
            for (name, col) in MARKERS {
                let current = self.s.map.nodes[id].background.as_deref() == col;
                if swatch_value(ui, col, current, name).clicked() {
                    self.exec("format.marker", json!({"id": id, "color": col}));
                }
            }
            let cur = self.s.map.nodes[id].background.clone();
            let quick: Vec<&str> = MARKERS.iter().filter_map(|m| m.1).collect();
            self.color_wheel(ui, colors_ui::ColorTarget::Exec("format.marker", "color", json!({"id": id})), cur.as_deref(), &quick, colors_ui::MenuOpts { auto: Some("Wie das Design"), none: true });
        });
        if depth >= 1 {
            let branch = self.s.map.branch_of(id).unwrap_or(id);
            ui.label(crate::i18n::tr("Astfarbe"));
            ui.horizontal_wrapped(|ui| {
                let palette = self.branch_choices();
                let mut pick = None;
                if swatch(ui, Color32::TRANSPARENT, self.s.map.nodes[branch].color.is_none(), "automatisch").clicked() {
                    pick = Some(None);
                }
                if swatch_none(ui, theme::is_no_color(self.s.map.nodes[branch].color.as_deref())).clicked() {
                    pick = Some(Some(theme::NO_COLOR.to_string()));
                }
                for c in palette {
                    let hex = to_hex(c);
                    let current = self.s.map.nodes[branch].color.as_deref().map(|s| s.eq_ignore_ascii_case(&hex)).unwrap_or(false);
                    if swatch(ui, c, current, &hex).clicked() {
                        pick = Some(Some(hex));
                    }
                }
                if let Some(color) = pick {
                    self.exec("format.branchColor", json!({"id": branch, "color": color}));
                }
                self.branch_wheel(ui, branch);
            });
        }
        if depth == 1 && self.s.map.style.layout.two_sided() {
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Seite"));
                let side = self.s.map.nodes[id].side;
                if pane_toggle(ui, side == Side::Left, crate::i18n::tr("links")).tip(crate::i18n::tr("Hauptast links vom zentralen Thema")).clicked() && side != Side::Left {
                    self.exec("node.set", json!({"id": id, "side": "left"}));
                }
                if pane_toggle(ui, side == Side::Right, crate::i18n::tr("rechts")).tip(crate::i18n::tr("Hauptast rechts vom zentralen Thema")).clicked() && side != Side::Right {
                    self.exec("node.set", json!({"id": id, "side": "right"}));
                }
            });
        }
        self.inspector_extras(ui, id);
        self.inspector_more(ui, id);
        self.inspector_content(ui, id);
        ui.add_space(8.0);
        ui.separator();
        ui.small(crate::i18n::trf("Ebene {} · {} Unterpunkte · {} Punkte gesamt", &[&depth, &self.s.map.nodes[id].children.len(), &self.s.map.count()]));
    }

    /// Anfang und Ende einer Beziehung tauschen; die Linie behält ihren Verlauf.
    pub(super) fn reverse_arrow(&mut self, i: usize) {
        let Some(a) = self.s.map.arrows.get(i) else { return };
        let bend = a.bend.map(|[p, q]| [q, p]);
        self.exec("arrow.set", json!({"index": i, "from": a.to, "to": a.from, "bend": bend}));
    }

    /// Aufgabe, Tags, Symbole, Zusammenfassung, Umrandung, Beziehungen.
    pub(super) fn inspector_extras(&mut self, ui: &mut egui::Ui, id: NodeId) {
        let k = ribbon::Tok::of(self.theme());
        let head = |ui: &mut egui::Ui, t: &str| {
            ui.add_space(8.0);
            ui.separator();
            ui.label(egui::RichText::new(crate::i18n::tr(t)).strong());
        };

        // Beziehung (ausgewählter Pfeil)
        if let Some(i) = self.sel_arrow.filter(|&i| i < self.s.map.arrows.len()) {
            head(ui, "Beziehung");
            let a = self.s.map.arrows[i].clone();
            ui.small(format!(
                "{}  →  {}",
                self.s.map.nodes[a.from].text.lines().next().unwrap_or(""),
                self.s.map.nodes[a.to].text.lines().next().unwrap_or("")
            ));
            let mut label = a.label.clone();
            let r = ui.add(egui::TextEdit::singleline(&mut label).hint_text(crate::i18n::tr("Beschriftung")).desired_width(f32::INFINITY));
            self.panel_snap(&r);
            if r.changed() {
                self.s.map.arrows[i].label.clone_from(&label);
                self.s.rec_typed("arrow.set", id, json!({"index": i, "label": label}));
                self.s.dirty = true;
            }
            if !self.s.map.arrows[i].label.is_empty() {
                self.label_format_row(ui, mindfrei_core::textfmt::arrow(&a), json!({"part": "arrow", "index": i}));
            }
            self.arrow_look_ui(ui, i);
            ui.horizontal(|ui| {
                if pane_button(ui, None, crate::i18n::tr("Umkehren")).tip(crate::i18n::tr("Anfang und Ende der Beziehung tauschen")).clicked() {
                    self.reverse_arrow(i);
                }
                if pane_button(ui, Icon::Delete, crate::i18n::tr("Löschen")).tip(crate::i18n::tr("Diese Beziehung löschen; die Punkte bleiben")).clicked() {
                    self.exec("arrow.remove", json!({"index": i}));
                    self.sel_arrow = None;
                }
            });
        }

        // Aufgabe
        head(ui, "Aufgabe");
        let open_task = std::mem::take(&mut self.focus_task);
        let n = self.s.map.nodes[id].clone();
        egui::Grid::new("task").num_columns(2).spacing(vec2(8.0, 6.0)).show(ui, |ui| {
            for (label, attr, hint) in [
                ("Start", crate::model::TASK_START, "JJJJ-MM-TT"),
                ("Ende", crate::model::TASK_END, "JJJJ-MM-TT"),
                ("Verantwortlich", crate::model::TASK_OWNER, "Name"),
            ] {
                ui.label(crate::i18n::trc("Aufgabe", label));
                let is_date = attr == crate::model::TASK_START || attr == crate::model::TASK_END;
                let key = ui.make_persistent_id(("pj_task_date", id, attr));
                // Ein Datum wird erst beim Verlassen übernommen; bis dahin zeigt das Feld den getippten Text.
                let typed = if is_date { ui.data(|d| d.get_temp::<String>(key)) } else { None };
                let mut v = typed.unwrap_or_else(|| n.attr(attr).unwrap_or("").to_string());
                let r = ui.add(egui::TextEdit::singleline(&mut v).hint_text(crate::i18n::tr(hint)).desired_width(150.0));
                if open_task && attr == crate::model::TASK_START {
                    r.request_focus();
                }
                self.panel_snap(&r);
                if r.changed() && !is_date {
                    self.s.map.nodes[id].set_attr(attr, Some(&v));
                    if v.is_empty() {
                        self.s.map.nodes[id].set_attr(attr, None);
                    }
                    self.s.rec_typed("node.task", id, json!({"owner": v}));
                    self.s.dirty = true;
                }
                // Ein vollständig getipptes Datum (20261230, 2026-12-30, 30.12.2026 …) gleich übernehmen,
                // alles andere beim Verlassen des Feldes prüfen
                if is_date {
                    let k = if attr == crate::model::TASK_START { "start" } else { "end" };
                    if r.changed() {
                        if date_complete(&v) && self.exec("node.task", json!({"id": id, k: v})).is_some() {
                            ui.data_mut(|d| d.remove_temp::<String>(key));
                        } else {
                            ui.data_mut(|d| d.insert_temp(key, v.clone()));
                        }
                    }
                    if r.lost_focus() {
                        if let Some(t) = ui.data_mut(|d| d.remove_temp::<String>(key)) {
                            // bei einem Fehler nennt die Statuszeile den Grund (ungültig, Ende vor Start)
                            self.exec("node.task", json!({"id": id, k: t}));
                        }
                    }
                }
                ui.end_row();
            }
            ui.label(crate::i18n::tr("Fortschritt"));
            let mut p: f32 = n.attr(crate::model::TASK_PROGRESS).and_then(|v| v.trim_end_matches('%').trim().parse().ok()).unwrap_or(0.0);
            let had = n.attr(crate::model::TASK_PROGRESS).is_some();
            let r = ui.add(crate::app::syslook::Slider::new(&mut p, 0.0..=100.0).step_by(5.0).fixed_decimals(0).suffix(" %"));
            if r.drag_started() || (r.changed() && !r.dragged()) {
                self.s.checkpoint("Fortschritt");
            }
            if r.changed() || (r.clicked() && !had) {
                self.s.map.nodes[id].set_attr(crate::model::TASK_PROGRESS, Some(&format!("{p:.0}")));
                self.s.rec_typed("node.task", id, json!({"progress": p.round()}));
                self.s.dirty = true;
            }
            ui.end_row();
        });
        if n.has_task() && pane_button(ui, Icon::Delete, crate::i18n::tr("Aufgabe entfernen")).tip(crate::i18n::tr("Start, Ende, Verantwortlich und Fortschritt löschen; der Punkt bleibt")).clicked() {
            self.exec("node.task", json!({"start": null, "end": null, "owner": null, "progress": null}));
        }

        // Tags
        head(ui, "Tags");
        let mut tags = n.attr(crate::model::TAGS).unwrap_or("").to_string();
        let r = ui.add(egui::TextEdit::singleline(&mut tags).hint_text(crate::i18n::tr("mit Komma trennen")).desired_width(f32::INFINITY));
        if std::mem::take(&mut self.focus_tags) {
            r.request_focus();
        }
        self.panel_snap(&r);
        if r.changed() {
            self.s.map.nodes[id].set_attr(crate::model::TAGS, Some(&tags));
            self.s.rec_typed("node.tags", id, json!({"tags": tags}));
            self.s.dirty = true;
        }

        // Symbole
        if !n.icons.is_empty() {
            head(ui, "Symbole");
            ui.horizontal_wrapped(|ui| {
                for ic in n.icons.clone() {
                    let (r, resp) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
                    if resp.hovered() {
                        ui.painter().rect_filled(r, 4.0, k.hover);
                    }
                    draw::paint_icon(&mut draw::EguiPen { painter: ui.painter() }, &ic, r.center(), 17.0);
                    if resp.tip_icon(format!("{} – Klick entfernt", ribbon::icon_label(&ic))).clicked() {
                        self.exec("node.icon", json!({"id": id, "icon": ic}));
                    }
                }
            });
        }

        // Zusammenfassung
        if let Some(sm) = n.summary.clone() {
            head(ui, "Zusammenfassung");
            let mut t = sm;
            let r = ui.add(egui::TextEdit::multiline(&mut t).desired_rows(1).desired_width(f32::INFINITY));
            self.panel_snap(&r);
            if r.changed() {
                self.s.rec_typed("node.summary", id, json!({"text": t}));
                self.s.map.nodes[id].summary = Some(t);
                self.s.dirty = true;
            }
            self.label_format_row(ui, mindfrei_core::textfmt::summary(&n), json!({"part": "summary", "id": id}));
        }

        // Umrandung
        if n.boundary.is_some() {
            head(ui, "Umrandung");
            ui.horizontal_wrapped(|ui| {
                for c in BOUNDARIES {
                    let col = parse_hex(c).unwrap_or(Color32::GRAY);
                    if swatch(ui, col, n.boundary.as_deref() == Some(c), c).clicked() {
                        self.exec("node.boundary", json!({"id": id, "color": c}));
                    }
                }
                self.color_wheel(ui, colors_ui::ColorTarget::Exec("node.boundary", "color", json!({"id": id})), n.boundary.as_deref(), &BOUNDARIES, Default::default());
                if pane_button(ui, Icon::Delete, crate::i18n::tr("Entfernen")).tip(crate::i18n::tr("Umrandung entfernen; die Punkte bleiben")).clicked() {
                    self.exec("node.boundary", json!({"id": id, "color": null}));
                }
            });
        }

        // Beziehungen dieses Punkts
        let rel: Vec<usize> = (0..self.s.map.arrows.len()).filter(|&i| self.s.map.arrows[i].from == id || self.s.map.arrows[i].to == id).collect();
        if !rel.is_empty() {
            head(ui, "Beziehungen");
            for i in rel {
                let a = &self.s.map.arrows[i];
                let other = if a.from == id { a.to } else { a.from };
                let arrow = if a.from == id { "→" } else { "←" };
                let label = if a.label.is_empty() { String::new() } else { format!(" ({})", a.label) };
                let txt = format!("{arrow} {}{label}", self.s.map.nodes[other].text.lines().next().unwrap_or(""));
                if ui.selectable_label(self.sel_arrow == Some(i), txt).clicked() {
                    self.sel_arrow = Some(i);
                }
            }
        }

        // Freies Thema
        if n.free.is_some() {
            head(ui, "Freies Thema");
            if pane_button(ui, Icon::MainBranch, crate::i18n::tr("An das zentrale Thema anhängen")).tip(crate::i18n::tr("Freies Thema wird zum Hauptast")).clicked() {
                self.exec("node.attach", json!({"id": id}));
            }
        }
    }

    pub(super) fn set_layout(&mut self, kind: LayoutKind) {
        if self.s.map.style.layout != kind {
            self.exec("style.set", json!({"layout": kind.id()}));
            self.fit_next = true;
        }
    }

    pub(super) fn depth_rel(&self, id: NodeId) -> usize {
        let base = self.view_root.map(|r| self.s.map.depth(r)).unwrap_or(0);
        self.s.map.depth(id).saturating_sub(base)
    }
}

/// Vorschläge für die Farbe einer Umrandung
const BOUNDARIES: [&str; 6] = ["#9ad7d3", "#f6c3c3", "#fbe29a", "#bfe3c8", "#c6d9f5", "#dccbf3"];

pub(super) fn swatch(ui: &mut egui::Ui, c: Color32, selected: bool, tip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::click());
    let p = ui.painter();
    if c == Color32::TRANSPARENT {
        // automatisch: Farbe aus dem Design
        p.circle_stroke(rect.center(), 8.0, Stroke::new(1.0, ui.visuals().weak_text_color()));
        p.text(rect.center(), egui::Align2::CENTER_CENTER, "A", egui::FontId::proportional(10.0), ui.visuals().weak_text_color());
    } else {
        p.circle_filled(rect.center(), 8.0, c);
        // feiner Rand, damit auch Weiß auf Weiß zu sehen ist
        p.circle_stroke(rect.center(), 8.0, Stroke::new(1.0, ui.visuals().weak_text_color().gamma_multiply(0.5)));
    }
    if selected {
        p.circle_stroke(rect.center(), 10.0, Stroke::new(2.0, ui.visuals().selection.stroke.color));
    }
    resp.tip_icon(crate::i18n::tr(tip))
}

/// Feld „Keine Farbe“: weißer Kreis mit roter Diagonale.
pub(super) fn swatch_none(ui: &mut egui::Ui, selected: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::click());
    let p = ui.painter();
    p.circle_filled(rect.center(), 8.0, Color32::WHITE);
    p.circle_stroke(rect.center(), 8.0, Stroke::new(1.0, ui.visuals().weak_text_color()));
    let d = vec2(5.6, 5.6);
    p.line_segment([rect.center() + vec2(-d.x, d.y), rect.center() + vec2(d.x, -d.y)], Stroke::new(1.6, Color32::from_rgb(0xd1, 0x34, 0x38)));
    if selected {
        p.circle_stroke(rect.center(), 10.0, Stroke::new(2.0, ui.visuals().selection.stroke.color));
    }
    resp.tip_icon(crate::i18n::tr("Keine Farbe"))
}

/// Farbfeld zu einem gespeicherten Wert: `None` automatisch, „none“ keine Farbe, sonst die Farbe.
pub(super) fn swatch_value(ui: &mut egui::Ui, value: Option<&str>, selected: bool, tip: &str) -> egui::Response {
    if theme::is_no_color(value) {
        return swatch_none(ui, selected);
    }
    let c = value.and_then(parse_hex).unwrap_or(Color32::TRANSPARENT);
    swatch(ui, c, selected, tip)
}

pub(super) fn sanitize(s: &str) -> String {
    let s: String = s
        .lines()
        .next()
        .unwrap_or("Mindmap")
        .chars()
        .map(|c| if c.is_alphanumeric() || " -_.".contains(c) { c } else { ' ' })
        .collect();
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.is_empty() {
        "Mindmap".into()
    } else {
        s.chars().take(60).collect()
    }
}

/// Ist das getippte Datum fertig? Teilweise Eingaben wie „2026-12-3“ (auf dem Weg zu 2026-12-30)
/// sollen nicht schon als 3. Dezember gespeichert werden.
fn date_complete(t: &str) -> bool {
    let t = t.trim();
    let parts: Vec<&str> = t.split(['-', '.', '/']).collect();
    let full = match parts[..] {
        [one] => one.len() == 8,
        [a, b, c] if a.len() == 4 => b.len() == 2 && c.len() == 2,
        [_, _, c] => c.len() == 4,
        _ => false,
    };
    full && crate::model::normalize_date(t).is_some()
}
