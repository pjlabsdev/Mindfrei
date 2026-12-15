//! Menüband im Stil von Microsoft Office.
//!
//! Aufbau nach dem Vorbild von GridCraft (github.com/storytold/gridcraft, MIT/Apache-2.0):
//! Registerzeile mit Akzent-Unterstrich, darunter eine abgerundete Karte mit Gruppen aus
//! großen und kleinen Schaltflächen und dem Gruppennamen am unteren Rand.

use super::icons::{self, Icon};
use super::keytips;
use super::*;
use egui::{Align, Layout, RichText, Ui};

pub const TABS: [&str; 5] = ["Start", "Einfügen", "Gestalten", "Ansicht", "Hilfe"];

const TAB_ROW: f32 = 34.0;
const CARD: f32 = 104.0;
const BIG_H: f32 = 70.0;
const SMALL_H: f32 = 23.0;

/// Farben der Bedienoberfläche – die Palette von GridCraft (MIT/Apache-2.0), hell und dunkel,
/// mit Violett statt Grün als Akzent.
#[derive(Clone, Copy)]
pub struct Tok {
    pub dark: bool,
    pub window: Color32,
    pub card: Color32,
    pub border: Color32,
    pub hover: Color32,
    pub pressed: Color32,
    pub separator: Color32,
    pub text: Color32,
    pub dim: Color32,
    pub disabled: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub on_accent: Color32,
    pub input_bg: Color32,
    pub input_border: Color32,
    pub menu_bg: Color32,
}

impl Tok {
    pub fn of(t: &Theme) -> Self {
        Self::palette(t.dark)
    }
    pub fn palette(dark: bool) -> Self {
        let p = |l: u32, d: u32| {
            let v = if dark { d } else { l };
            Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
        };
        Tok {
            dark,
            window: p(0xF3F3F3, 0x292929),
            card: p(0xFFFFFF, 0x333333),
            border: p(0xE3E3E3, 0x404040),
            hover: p(0xEBEBEB, 0x424242),
            pressed: p(0xDDDDDD, 0x4D4D4D),
            separator: p(0xE0E0E0, 0x484848),
            text: p(0x242424, 0xEEEEEE),
            dim: p(0x616161, 0xB0B0B0),
            disabled: p(0xB0B0B0, 0x707070),
            accent: p(0x7719AA, 0xC690F0),
            accent_soft: p(0xF1E6F8, 0x3D2A4D),
            on_accent: p(0xFFFFFF, 0x1E0F2A),
            input_bg: p(0xFFFFFF, 0x1F1F1F),
            input_border: p(0xD1D1D1, 0x505050),
            menu_bg: p(0xFFFFFF, 0x303030),
        }
    }
}

// ---------- Bausteine ----------

/// Große Schaltfläche: Icon oben, Beschriftung (ein- oder zweizeilig) darunter.
fn big(ui: &mut Ui, k: &Tok, icon: Icon, label: &str, tip: &str, on: bool, enabled: bool) -> egui::Response {
    let font = FontId::proportional(12.5);
    let lines: Vec<&str> = label.split('\n').collect();
    let tw = lines
        .iter()
        .map(|l| ui.painter().layout_no_wrap(l.to_string(), font.clone(), k.text).size().x)
        .fold(0.0f32, f32::max);
    let w = (tw + 14.0).max(54.0);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(vec2(w, BIG_H), sense);
    keytips::register(ui.ctx(), label, rect);
    let p = ui.painter();
    if on || resp.is_pointer_button_down_on() {
        p.rect_filled(rect, 5.0, k.pressed);
    } else if resp.hovered() && enabled {
        p.rect_filled(rect, 5.0, k.hover);
    }
    if on {
        p.rect_stroke(rect, 5.0, Stroke::new(1.0, k.accent.gamma_multiply(0.6)), StrokeKind::Inside);
    }
    let (c, a) = if enabled { (k.text, k.accent) } else { (k.disabled, k.disabled) };
    icons::paint(p, Rect::from_center_size(pos2(rect.center().x, rect.top() + 20.0), vec2(28.0, 28.0)), icon, c, a);
    let mut y = rect.top() + 39.0;
    for l in &lines {
        p.text(pos2(rect.center().x, y), Align2::CENTER_TOP, *l, font.clone(), c);
        y += 14.0;
    }
    resp.on_hover_text(tip)
}

/// Kleine Schaltfläche: Icon links, Beschriftung rechts.
fn small(ui: &mut Ui, k: &Tok, icon: Icon, label: &str, tip: &str, on: bool, enabled: bool) -> egui::Response {
    let font = FontId::proportional(12.5);
    let tw = if label.is_empty() { 0.0 } else { ui.painter().layout_no_wrap(label.to_string(), font.clone(), k.text).size().x + 8.0 };
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(vec2(26.0 + tw, SMALL_H), sense);
    if !label.is_empty() {
        keytips::register(ui.ctx(), label, rect);
    }
    let p = ui.painter();
    if on || resp.is_pointer_button_down_on() {
        p.rect_filled(rect, 4.0, k.pressed);
    } else if resp.hovered() && enabled {
        p.rect_filled(rect, 4.0, k.hover);
    }
    let (c, a) = if enabled { (k.text, k.accent) } else { (k.disabled, k.disabled) };
    icons::paint(p, Rect::from_center_size(pos2(rect.left() + 13.0, rect.center().y), vec2(16.0, 16.0)), icon, c, a);
    if !label.is_empty() {
        p.text(pos2(rect.left() + 27.0, rect.center().y), Align2::LEFT_CENTER, label, font, c);
    }
    resp.on_hover_text(tip)
}

/// Eine Gruppe mit Namen am unteren Rand und Trennlinie rechts.
fn group(ui: &mut Ui, k: &Tok, name: &str, add: impl FnOnce(&mut Ui)) {
    let top = ui.cursor().min.y;
    let inner = ui.allocate_ui_with_layout(vec2(0.0, BIG_H + 2.0), Layout::left_to_right(Align::Min), |ui| {
        ui.set_min_height(BIG_H + 2.0);
        ui.spacing_mut().item_spacing = vec2(2.0, 1.0);
        add(ui);
    });
    let font = FontId::proportional(11.5);
    let lw = ui.painter().layout_no_wrap(name.to_string(), font.clone(), k.dim).size().x;
    let mut r = inner.response.rect;
    if r.width() < lw + 8.0 {
        ui.add_space(lw + 8.0 - r.width());
        r.max.x = r.min.x + lw + 8.0;
    }
    let label_y = top + BIG_H + 13.0;
    ui.painter().text(pos2(r.center().x, label_y), Align2::CENTER_CENTER, name, font, k.dim);
    ui.add_space(8.0);
    let x = ui.cursor().min.x;
    ui.painter().line_segment([pos2(x, top + 4.0), pos2(x, label_y + 6.0)], Stroke::new(1.0, k.border));
    ui.add_space(9.0);
}

/// Spalte aus bis zu drei kleinen Schaltflächen.
fn column(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(vec2(0.0, BIG_H), Layout::top_down(Align::Min), |ui| {
        ui.spacing_mut().item_spacing.y = 1.0;
        add(ui);
    });
}

// ---------- Menüband ----------

pub fn show(app: &mut PjMind, root: &mut Ui) {
    keytips::clear_rects(root.ctx());
    let k = Tok::of(app.theme());
    let h = if app.ribbon_collapsed { TAB_ROW + 4.0 } else { TAB_ROW + CARD + 8.0 };
    egui::Panel::top("ribbon")
        .exact_size(h)
        .resizable(false)
        .show_separator_line(false)
        .frame(egui::Frame::NONE.fill(k.window).inner_margin(egui::Margin { left: 8, right: 8, top: 2, bottom: 6 }))
        .show(root, |ui| {
            let (tab_rects, file_rect) = tab_row(app, ui, &k);
            let ctx = ui.ctx().clone();
            if app.ribbon_collapsed {
                keytips::paint(app, &ctx, &tab_rects, file_rect);
                return;
            }
            let card = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), CARD));
            ui.painter().rect_filled(card, 10.0, k.card);
            ui.painter().rect_stroke(card, 10.0, Stroke::new(1.0, k.border), StrokeKind::Inside);
            let inner = card.shrink2(vec2(10.0, 6.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                egui::ScrollArea::horizontal()
                    .id_salt(("ribbon", app.ribbon_tab))
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| match app.ribbon_tab {
                            0 => tab_start(app, ui, &k),
                            1 => tab_insert(app, ui, &k),
                            2 => tab_design(app, ui, &k),
                            3 => tab_view(app, ui, &k),
                            _ => tab_help(app, ui, &k),
                        });
                    });
            });
            keytips::paint(app, &ctx, &tab_rects, file_rect);
        });
}

fn tab_row(app: &mut PjMind, ui: &mut Ui, k: &Tok) -> (Vec<(usize, Rect)>, Option<Rect>) {
    let mut tab_rects = Vec::new();
    let mut file_rect = None;
    let row = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), TAB_ROW));
    ui.scope_builder(egui::UiBuilder::new().max_rect(row), |ui| {
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.add_space(4.0);
            file_rect = Some(file_menu(app, ui, k));

            for (i, name) in TABS.iter().enumerate() {
                let active = app.ribbon_tab == i;
                let font = FontId::new(13.5, if active { family(true) } else { FontFamily::Proportional });
                let tw = ui.painter().layout_no_wrap(name.to_string(), font.clone(), k.text).size().x;
                let (r, resp) = ui.allocate_exact_size(vec2(tw + 22.0, 30.0), Sense::click());
                tab_rects.push((i, r));
                if resp.hovered() && !active {
                    ui.painter().rect_filled(r.shrink2(vec2(2.0, 4.0)), 5.0, k.hover);
                }
                ui.painter().text(r.center(), Align2::CENTER_CENTER, *name, font, if active { k.text } else { k.dim });
                if active && !app.ribbon_collapsed {
                    let ul = Rect::from_center_size(pos2(r.center().x, r.bottom() - 3.0), vec2(tw.clamp(20.0, 40.0), 3.0));
                    ui.painter().rect_filled(ul, 1.5, k.accent);
                }
                if resp.double_clicked() {
                    app.ribbon_collapsed = !app.ribbon_collapsed;
                } else if resp.clicked() {
                    if active && !app.ribbon_collapsed {
                        app.ribbon_collapsed = true;
                    } else {
                        app.ribbon_tab = i;
                        app.ribbon_collapsed = false;
                    }
                }
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(4.0);
                let label = match app.hits.len() {
                    0 if app.search.is_empty() => String::new(),
                    0 => "keine Treffer".into(),
                    1 => "1 Treffer".into(),
                    n => format!("{n} Treffer"),
                };
                ui.label(RichText::new(label).size(12.0).color(k.dim));
                let r = ui.add(
                    egui::TextEdit::singleline(&mut app.search)
                        .hint_text(keys("Suchen (⌘F)"))
                        .desired_width(210.0)
                        .margin(vec2(8.0, 4.0)),
                );
                if app.focus_search {
                    r.request_focus();
                    app.focus_search = false;
                }
                if r.changed() {
                    app.run_search();
                }
                if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    app.next_hit();
                    r.request_focus();
                }
            });
        });
    });
    ui.advance_cursor_after_rect(row);
    (tab_rects, file_rect)
}

fn file_menu(app: &mut PjMind, ui: &mut Ui, k: &Tok) -> Rect {
    let font = FontId::new(13.5, family(true));
    let tw = ui.painter().layout_no_wrap("Datei".into(), font.clone(), k.accent).size().x;
    let (r, resp) = ui.allocate_exact_size(vec2(tw + 24.0, 28.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(r.shrink2(vec2(2.0, 2.0)), 5.0, k.hover);
    }
    ui.painter().text(r.center(), Align2::CENTER_CENTER, "Datei", FontId::proportional(13.5), k.accent);
    let _ = font;
    if resp.on_hover_text("Neu, Öffnen, Speichern, Exportieren").clicked() {
        app.commit_edit();
        app.backstage = Some(super::backstage::Page::Home);
    }
    ui.add_space(6.0);
    r
}

// ---------- Register ----------

fn tab_start(app: &mut PjMind, ui: &mut Ui, k: &Tok) {
    let is_root = app.s.sel == app.s.map.root;
    group(ui, k, "Zwischenablage", |ui| {
        if big(ui, k, Icon::Paste, "Einfügen", &keys("Einfügen (⌘V): Punkte oder Text als Gliederung"), false, true).clicked() {
            app.run("edit.paste");
        }
        column(ui, |ui| {
            if small(ui, k, Icon::Cut, "Ausschneiden", &keys("Ausschneiden (⌘X)"), false, !is_root).clicked() {
                app.run("edit.cut");
            }
            if small(ui, k, Icon::Copy, "Kopieren", &keys("Kopieren (⌘C) – auch als Text für andere Programme"), false, true).clicked() {
                app.run("edit.copy");
            }
            if small(ui, k, Icon::Duplicate, "Duplizieren", &keys("Duplizieren (⌘D)"), false, !is_root).clicked() {
                app.run("edit.duplicate");
            }
        });
    });
    group(ui, k, "Punkte", |ui| {
        if big(ui, k, Icon::Child, "Unterpunkt", "Unterpunkt anlegen (Tab)", false, true).clicked() {
            app.add_child();
        }
        if big(ui, k, Icon::Sibling, "Nachbar-\npunkt", "Nachbarpunkt anlegen (Enter)", false, true).clicked() {
            app.add_sibling();
        }
        column(ui, |ui| {
            if small(ui, k, Icon::Edit, "Bearbeiten", "Text ändern (F2)", false, true).clicked() {
                app.start_edit(app.s.sel, false, None);
            }
            if small(ui, k, Icon::Delete, "Löschen", "Punkt mit Unterpunkten löschen (Entf)", false, !is_root).clicked() {
                app.delete_selected();
            }
            if small(ui, k, Icon::MainBranch, "Hauptast", "Neuen Hauptast am zentralen Thema anlegen", false, true).clicked() {
                app.commit_edit();
                app.s.sel = app.s.map.root;
                app.add_child();
            }
        });
    });
    group(ui, k, "Verlauf", |ui| {
        if big(ui, k, Icon::Undo, "Rück-\ngängig", &keys("Rückgängig (⌘Z)"), false, !app.s.undo.is_empty()).clicked() {
            app.undo();
        }
        column(ui, |ui| {
            if small(ui, k, Icon::Redo, "Wiederholen", &keys("Wiederholen (⇧⌘Z)"), false, !app.s.redo.is_empty()).clicked() {
                app.redo();
            }
        });
    });
    group(ui, k, "Anordnen", |ui| {
        let has_kids = !app.s.map.nodes[app.s.sel].children.is_empty() && !is_root;
        column(ui, |ui| {
            if small(ui, k, Icon::Up, "Nach oben", &keys("Punkt nach oben verschieben (⌘↑)"), false, !is_root).clicked() {
                app.run("node.up");
            }
            if small(ui, k, Icon::Down, "Nach unten", &keys("Punkt nach unten verschieben (⌘↓)"), false, !is_root).clicked() {
                app.run("node.down");
            }
            let folded = app.s.map.nodes[app.s.sel].folded;
            let label = if folded { "Ausklappen" } else { "Einklappen" };
            if small(ui, k, Icon::Fold, label, "Unterpunkte ein- oder ausblenden (Leertaste)", folded, has_kids).clicked() {
                app.toggle_fold(app.s.sel);
            }
        });
    });
    let depth = app.s.map.depth(app.s.sel);
    group(ui, k, "Format", |ui| {
        column(ui, |ui| {
            let bold = app.s.map.nodes[app.s.sel].bold;
            if small(ui, k, Icon::Bold, "Fett", "Text fett darstellen", bold, depth >= 2).clicked() {
                app.s.checkpoint("Änderung");
                let n = &mut app.s.map.nodes[app.s.sel];
                n.bold = !n.bold;
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 1.0;
                ui.add_enabled_ui(depth >= 2, |ui| marker_row(app, ui));
            });
            ui.label(RichText::new("Markierung").size(11.0).color(k.dim));
        });
    });
    group(ui, k, "Suchen", |ui| {
        if big(ui, k, Icon::Search, "Suchen", &keys("Im Text suchen (⌘F)"), false, true).clicked() {
            app.focus_search = true;
        }
        column(ui, |ui| {
            if small(ui, k, Icon::Next, "Nächster Treffer", "Zum nächsten Treffer springen (Enter im Suchfeld)", false, !app.hits.is_empty()).clicked() {
                app.next_hit();
            }
        });
    });
}

fn marker_row(app: &mut PjMind, ui: &mut Ui) {
    let id = app.s.sel;
    for (name, col) in MARKERS {
        let c = col.and_then(parse_hex).unwrap_or(Color32::TRANSPARENT);
        let current = app.s.map.nodes[id].background.as_deref() == col;
        if swatch(ui, c, current, name).clicked() {
            app.s.checkpoint("Änderung");
            app.s.map.nodes[id].background = col.map(String::from);
        }
    }
}

fn tab_insert(app: &mut PjMind, ui: &mut Ui, k: &Tok) {
    group(ui, k, "Punkte", |ui| {
        if big(ui, k, Icon::Child, "Unterpunkt", "Unterpunkt anlegen (Tab)", false, true).clicked() {
            app.add_child();
        }
        if big(ui, k, Icon::Sibling, "Nachbar-\npunkt", "Nachbarpunkt anlegen (Enter)", false, true).clicked() {
            app.add_sibling();
        }
        if big(ui, k, Icon::MainBranch, "Hauptast", "Neuen Hauptast am zentralen Thema anlegen", false, true).clicked() {
            app.commit_edit();
            app.s.sel = app.s.map.root;
            app.add_child();
        }
    });
    group(ui, k, "Inhalt", |ui| {
        let has_note = !app.s.map.nodes[app.s.sel].note.is_empty();
        let has_link = app.s.map.nodes[app.s.sel].link.is_some();
        if big(ui, k, Icon::Note, "Notiz", "Notiz zum Punkt schreiben", has_note, true).clicked() {
            app.show_panel = true;
            app.focus_note = true;
        }
        if big(ui, k, Icon::Link, "Link", "Link am Punkt hinterlegen", has_link, true).clicked() {
            app.show_panel = true;
            app.focus_link = true;
        }
    });
}

fn tab_design(app: &mut PjMind, ui: &mut Ui, k: &Tok) {
    group(ui, k, "Anordnung", |ui| {
        for (kind, icon, label) in [
            (LayoutKind::Mindmap, Icon::LayoutMind, "Mindmap"),
            (LayoutKind::Logic, Icon::LayoutLogic, "Logisch"),
            (LayoutKind::OrgChart, Icon::LayoutOrg, "Organi-\ngramm"),
        ] {
            if big(ui, k, icon, label, kind.label(), app.layout_kind == kind, true).clicked() && app.layout_kind != kind {
                app.layout_kind = kind;
                app.fit_next = true;
            }
        }
    });
    group(ui, k, "Thema", |ui| {
        let mut chosen = None;
        for (i, t) in app.themes.iter().enumerate() {
            if theme_card(ui, k, t, app.theme == i).clicked() {
                chosen = Some(i);
            }
        }
        if let Some(i) = chosen {
            app.theme = i;
            app.apply_style(ui.ctx());
        }
    });
    let depth = app.s.map.depth(app.s.sel);
    group(ui, k, "Astfarbe", |ui| {
        ui.add_enabled_ui(depth >= 1, |ui| {
            let branch = app.s.map.branch_of(app.s.sel).unwrap_or(app.s.sel);
            let palette = app.theme().branches.clone();
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing = vec2(1.0, 3.0);
                for row in [&palette[..4], &palette[4..]] {
                    ui.horizontal(|ui| {
                        for &c in row {
                            let hex = to_hex(c);
                            let current = app.s.map.nodes[branch].color.as_deref().is_some_and(|s| s.eq_ignore_ascii_case(&hex));
                            if swatch(ui, c, current, &hex).clicked() {
                                app.s.checkpoint("Änderung");
                                app.s.map.nodes[branch].color = Some(hex);
                            }
                        }
                    });
                }
                if small(ui, k, Icon::Marker, "Automatisch", "Farbe aus dem Thema verwenden", app.s.map.nodes[branch].color.is_none(), depth >= 1).clicked() {
                    app.s.checkpoint("Änderung");
                    app.s.map.nodes[branch].color = None;
                }
            });
        });
    });
    group(ui, k, "Markierung", |ui| {
        ui.add_enabled_ui(depth >= 2, |ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing = vec2(1.0, 3.0);
                ui.horizontal(|ui| marker_row(app, ui));
                let bold = app.s.map.nodes[app.s.sel].bold;
                if small(ui, k, Icon::Bold, "Fett", "Text fett darstellen", bold, depth >= 2).clicked() {
                    app.s.checkpoint("Änderung");
                    let n = &mut app.s.map.nodes[app.s.sel];
                    n.bold = !n.bold;
                }
            });
        });
    });
}

/// Kleine Vorschau eines Themas.
fn theme_card(ui: &mut Ui, k: &Tok, t: &Theme, on: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(68.0, BIG_H), Sense::click());
    keytips::register(ui.ctx(), t.name, rect);
    let p = ui.painter();
    if on || resp.hovered() {
        p.rect_filled(rect, 5.0, if on { k.pressed } else { k.hover });
    }
    let prev = Rect::from_min_size(rect.min + vec2(6.0, 5.0), vec2(56.0, 40.0));
    p.rect_filled(prev, 4.0, t.background);
    p.rect_stroke(prev, 4.0, Stroke::new(if on { 2.0 } else { 1.0 }, if on { k.accent } else { k.border }), StrokeKind::Outside);
    let c = prev.center();
    for (i, (dx, dy)) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].iter().enumerate() {
        let col = t.branches[i % t.branches.len()];
        let a = c + vec2(dx * 10.0, 0.0);
        let b = c + vec2(dx * 22.0, dy * 11.0);
        let mx = (a.x + b.x) / 2.0;
        p.add(egui::epaint::CubicBezierShape::from_points_stroke(
            [a, pos2(mx, a.y), pos2(mx, b.y), b],
            false,
            Color32::TRANSPARENT,
            Stroke::new(1.8, col),
        ));
    }
    p.rect_filled(Rect::from_center_size(c, vec2(22.0, 9.0)), 4.5, t.root_fill);
    p.text(pos2(rect.center().x, rect.bottom() - 13.0), Align2::CENTER_CENTER, t.name, FontId::proportional(12.5), k.text);
    resp.on_hover_text(format!("Thema „{}“", t.name))
}

fn tab_view(app: &mut PjMind, ui: &mut Ui, k: &Tok) {
    group(ui, k, "Zoom", |ui| {
        if big(ui, k, Icon::Fit, "Einpassen", &keys("Ganze Map zeigen (⌘0)"), false, true).clicked() {
            app.fit_next = true;
        }
        column(ui, |ui| {
            if small(ui, k, Icon::ZoomIn, "Vergrößern", &keys("Vergrößern (⌘+)"), false, true).clicked() {
                app.zoom = (app.zoom * 1.2).min(4.0);
            }
            if small(ui, k, Icon::ZoomOut, "Verkleinern", &keys("Verkleinern (⌘-)"), false, true).clicked() {
                app.zoom = (app.zoom / 1.2).max(0.15);
            }
            if small(ui, k, Icon::Zoom100, &format!("100 %  ({:.0} %)", app.zoom * 100.0), "Originalgröße", false, true).clicked() {
                app.zoom = 1.0;
                app.center_on = Some(app.s.sel);
            }
        });
    });
    group(ui, k, "Gliederung", |ui| {
        if big(ui, k, Icon::CollapseAll, "Alles\neinklappen", "Alle Äste einklappen", false, true).clicked() {
            app.set_fold_all(true);
        }
        if big(ui, k, Icon::ExpandAll, "Alles\nausklappen", "Alle Äste ausklappen", false, true).clicked() {
            app.set_fold_all(false);
        }
    });
    group(ui, k, "Fenster", |ui| {
        column(ui, |ui| {
            if small(ui, k, Icon::Panel, "Eigenschaften", "Seitenleiste mit Text, Notiz und Link", app.show_panel, true).clicked() {
                app.show_panel = !app.show_panel;
            }
            if small(ui, k, Icon::Ribbon, "Menüband minimieren", "Nur die Register zeigen (Doppelklick auf ein Register)", false, true).clicked() {
                app.ribbon_collapsed = true;
            }
        });
    });
}

fn tab_help(app: &mut PjMind, ui: &mut Ui, k: &Tok) {
    group(ui, k, "Hilfe", |ui| {
        if big(ui, k, Icon::Keyboard, "Tasten-\nkürzel", "Alle Tastenkürzel anzeigen", app.show_help, true).clicked() {
            app.show_help = !app.show_help;
        }
        if big(ui, k, Icon::Info, "Über\nPJmind", "Version und Lizenz", app.show_about, true).clicked() {
            app.show_about = !app.show_about;
        }
    });
}

pub const MARKERS: [(&str, Option<&str>); 6] = [
    ("keine", None),
    ("rosa", Some("#f7dcdc")),
    ("gelb", Some("#fbefb3")),
    ("grün", Some("#d6f0dc")),
    ("blau", Some("#d8e7f8")),
    ("lila", Some("#e6dcf5")),
];
