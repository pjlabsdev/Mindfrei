//! Schriftwahl, Größenfeld und Menüs für Thema, Linie, Füllung, Größe.

use crate::app::syslook::SysUi as _;
use super::*;

/// Auswahlliste der mitgelieferten Schriften, jede in ihrer eigenen Schrift.
/// Rückgabe: Some(None) = Standard/„wie die Map“, Some(Some(name)) = Schrift gewählt.
pub fn font_picker(ui: &mut egui::Ui, id: &str, shown: &str, inherited: bool, with_inherit: bool) -> Option<Option<String>> {
    let mut out = None;
    let label = if inherited && with_inherit { format!("{shown} ({})", crate::i18n::tr("Map")) } else { shown.to_string() };
    crate::app::syslook::combo(id).width(128.0).selected_text(egui::RichText::new(label).family(egui::FontFamily::Name(shown.into()))).height(420.0).show_ui(ui, |ui| {
        if with_inherit && ui.selectable_label(inherited, crate::i18n::tr("Wie die Map")).clicked() {
            out = Some(None);
        }
        let mut group = "";
        for (name, g, _, _) in crate::fonts::FONTS {
            if *g != group {
                group = g;
                crate::app::syslook::menu_head(ui, crate::i18n::tr(g));
            }
            let text = egui::RichText::new(*name).size(15.0).family(egui::FontFamily::Name((*name).into()));
            if ui.selectable_label(!inherited && *name == shown, text).clicked() {
                out = Some(Some(name.to_string()));
            }
        }
    });
    out
}

/// Größenfeld wie in GridCraft: Zahl eintippen und Enter, oder aus der Liste wählen.
/// Gleicher Rahmen, gleiche Höhe und Schrift wie die Schriftart-Auswahl daneben, Pfeil im Feld.
pub(super) fn size_box(ui: &mut Ui, pt: f32) -> Option<f32> {
    let mut out = None;
    let current = format!("{}", (pt * 2.0).round() / 2.0);
    let id = ui.make_persistent_id("pj_size_box");
    let mut text = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_else(|| current.clone());
    let pad = ui.spacing().button_padding;
    let h = ui.spacing().interact_size.y.max(ui.text_style_height(&egui::TextStyle::Button) + 2.0 * pad.y);
    let (rect, frame) = ui.allocate_exact_size(vec2(50.0, h), Sense::hover());
    let arrow_w = ui.spacing().icon_width + pad.x;
    let text_rect = Rect::from_min_max(rect.min + vec2(pad.x, 0.0), pos2(rect.right() - arrow_w, rect.bottom()));
    let arrow_rect = Rect::from_min_max(pos2(rect.right() - arrow_w, rect.top()), rect.max);
    let edit = egui::TextEdit::singleline(&mut text)
        .frame(egui::Frame::NONE)
        .font(egui::TextStyle::Button)
        .margin(egui::Margin::ZERO)
        .align(egui::Align2::LEFT_CENTER)
        .id(id.with("edit"));
    let r = ui.put(text_rect, edit);
    ui.advance_cursor_after_rect(rect);
    let arrow = ui.interact(arrow_rect, id.with("arrow"), Sense::click());
    // Rahmen wie bei der Auswahlliste: Zustand aus Feld und Pfeil zusammen
    let hovered = frame.hovered() || r.hovered() || arrow.hovered();
    let w = ui.visuals().widgets.clone();
    let style = if r.has_focus() || arrow.is_pointer_button_down_on() { &w.active } else if hovered { &w.hovered } else { &w.inactive };
    let painter = ui.painter();
    painter.rect(rect, style.corner_radius, egui::Color32::TRANSPARENT, if r.has_focus() { ui.visuals().selection.stroke } else { style.bg_stroke }, StrokeKind::Inside);
    let c = arrow_rect.center() - vec2(pad.x * 0.5, 0.0);
    crate::app::syslook::chevron(painter, c, ui.visuals().weak_text_color());
    if r.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, text.clone()));
    }
    if r.lost_focus() {
        ui.data_mut(|d| d.remove::<String>(id));
        if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            if let Ok(v) = text.trim().replace(',', ".").parse::<f32>() {
                out = Some(v.clamp(6.0, 96.0));
            }
        }
    }
    r.tip_icon(crate::i18n::tr("Schriftgröße"));
    let arrow = arrow.tip_icon(crate::i18n::tr("Schriftgröße"));
    crate::app::syslook::popup(&arrow).show(|ui| {
        ui.set_min_width(46.0);
        for v in crate::model::FONT_SIZES {
            if ui.selectable_label((v - pt).abs() < 0.25, format!("{}", v as i32)).clicked() {
                out = Some(v);
            }
        }
    });
    out
}

/// Gruppe „Themenform“ im Kontext-Register Punktformat: Form, Rahmen, Füllung, Schatten, Größe, Astlinie.
pub(super) fn topic_group(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let n = app.s.map.nodes[app.s.sel].clone();
    let is_root = app.s.sel == app.s.map.root;
    // Sperren steht unter Start › Bearbeiten, Hochgestellt unter Start › Schriftart
    group(ui, k, "Themenform", |ui| {
        column(ui, |ui| {
            let sh = small_menu(ui, k, Icon::ShapeRounded, "Form", "Eigene Form dieses Themas: Ellipse, Raute, Sechseck, Wolke, Zettel …", n.prop(crate::model::P_SHAPE).is_some(), true);
            crate::app::syslook::popup(&sh).show(|ui| {
                let shapes = [
                    ("Wie das Design", "auto"),
                    ("Abgerundet", "rounded"),
                    ("Rechteck", "rect"),
                    ("Kapsel", "capsule"),
                    ("Ellipse", "ellipse"),
                    ("Kreis", "circle"),
                    ("Raute", "diamond"),
                    ("Sechseck", "hexagon"),
                    ("Wolke", "cloud"),
                    ("Blume", "flower"),
                    ("Explosion", "burst"),
                    ("Herz", "heart"),
                    ("Stern", "star"),
                    ("Dreieck", "triangle"),
                    ("Etikett", "tag"),
                    ("Laubblatt", "leaf"),
                    ("Zettel", "sticky"),
                    ("Parallelogramm", "parallelogram"),
                    ("Achteck", "octagon"),
                    ("Pfeil", "arrow"),
                    ("Sprechblase", "speech"),
                    ("Zylinder", "cylinder"),
                    ("Welle", "wave"),
                    ("Unterstrichen", "underline"),
                    ("Nur Text", "plain"),
                ];
                // dreispaltig, damit die Liste ohne Rollen auf den Bildschirm passt
                ui.set_width(420.0);
                ui.columns(3, |cols| {
                    for (ui, part) in cols.iter_mut().zip(shapes.chunks(shapes.len().div_ceil(3))) {
                        ui.with_layout(Layout::top_down_justified(Align::Min), |ui| {
                            for (label, id) in part {
                                if ui.button(crate::i18n::tr(label)).clicked() {
                                    app.run(&format!("node.shape.{id}"));
                                    ui.close();
                                }
                            }
                        });
                    }
                });
            });
            let border = crate::more::kv(n.prop(crate::model::P_BORDER));
            let b = small_menu(ui, k, Icon::ShapeRect, "Rahmen", "Farbe, Stärke und Strichart des Rahmens", !border.is_empty(), true);
            crate::app::syslook::popup(&b).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| stroke_menu(app, ui, "node.border", &border, true));
            let fill = crate::more::kv(n.prop(crate::model::P_FILL));
            let f = small_menu(ui, k, Icon::Highlight, "Füllung", "Farbverlauf und Muster", !fill.is_empty(), true);
            crate::app::syslook::popup(&f).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| fill_menu(app, ui, &fill));
        });
        column(ui, |ui| {
            let shadow = n.prop(crate::model::P_SHADOW) == Some("true");
            if small(ui, k, Icon::Shadow, "Schatten", "Schatten unter dem Thema", shadow, true).clicked() {
                app.run("node.shadow");
            }
            let sized = n.prop(crate::model::P_WIDTH).is_some() || n.prop(crate::model::P_HEIGHT).is_some() || n.prop(crate::model::P_PADDING).is_some();
            let sz = small_menu(ui, k, Icon::Spacing, "Größe", "Feste Textbreite, Mindesthöhe und Innenrand", sized, true);
            crate::app::syslook::popup(&sz).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| size_menu(app, ui, &n));
            let line = crate::more::kv(n.prop(crate::model::P_LINE));
            let l = small_menu(ui, k, Icon::LineCurve, "Astlinie", "Stärke, Strichart und Pfeil der Linie zu diesem Thema", !line.is_empty(), !is_root);
            crate::app::syslook::popup(&l).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| stroke_menu(app, ui, "node.line", &line, false));
        });
    });
}

/// Rahmen bzw. Astlinie: Stärke, Strichart (und Farbe bzw. Pfeil).
pub(super) fn stroke_menu(app: &mut Mindfrei, ui: &mut Ui, cmd: &str, cur: &[(String, String)], color: bool) {
    let get = |k: &str| crate::more::kv_get(cur, k).map(String::from);
    crate::app::syslook::menu_head(ui, crate::i18n::tr("Stärke"));
    ui.horizontal(|ui| {
        for w in [0.5f32, 1.0, 2.0, 3.0, 5.0, 8.0] {
            let on = get("width").and_then(|v| v.parse::<f32>().ok()) == Some(w);
            if ui.selectable_label(on, format!("{w}")).clicked() {
                app.exec_sel(cmd, serde_json::json!({"width": w}));
            }
        }
    });
    crate::app::syslook::menu_head(ui, crate::i18n::tr("Strichart"));
    ui.horizontal(|ui| {
        for (label, d) in [("Durchgezogen", "solid"), ("Gestrichelt", "dashed"), ("Gepunktet", "dotted")] {
            if ui.selectable_label(get("dash").as_deref() == Some(d), crate::i18n::tr(label)).clicked() {
                app.exec_sel(cmd, serde_json::json!({"dash": d}));
            }
        }
    });
    if color {
        crate::app::syslook::menu_head(ui, crate::i18n::tr("Farbe"));
        ui.horizontal(|ui| {
            for c in ["#242424", "#c42b1c", "#d08a1f", "#2f8f6b", "#00838a", "#2f6db5", "#8a5cc2", "#9aa0a6"] {
                let col = crate::theme::parse_hex(c).unwrap_or(Color32::GRAY);
                if swatch(ui, col, get("color").as_deref() == Some(c), c).clicked() {
                    app.exec_sel(cmd, serde_json::json!({"color": c}));
                }
            }
        });
    } else {
        let arrow = get("arrow").as_deref() == Some("true");
        if ui.selectable_label(arrow, crate::i18n::tr("Pfeil am Ende")).clicked() {
            app.exec_sel(cmd, serde_json::json!({"arrow": !arrow}));
        }
    }
    ui.separator();
    if ui.button(crate::i18n::tr("Zurücksetzen")).clicked() {
        app.exec_sel(cmd, serde_json::json!({"width": null, "dash": null, "color": null, "arrow": null}));
        ui.close();
    }
}

/// Füllung: Verlauf mit zweiter Farbe und Muster.
pub(super) fn fill_menu(app: &mut Mindfrei, ui: &mut Ui, cur: &[(String, String)]) {
    let get = |k: &str| crate::more::kv_get(cur, k).map(String::from);
    crate::app::syslook::menu_head(ui, crate::i18n::tr("Verlauf"));
    ui.horizontal(|ui| {
        for (label, g) in [("Ohne", "none"), ("Senkrecht", "vertical"), ("Waagrecht", "horizontal"), ("Kreis", "radial")] {
            if ui.selectable_label(get("gradient").as_deref().unwrap_or("none") == g, crate::i18n::tr(label)).clicked() {
                app.exec_sel("node.fill", serde_json::json!({"gradient": g}));
            }
        }
    });
    ui.horizontal(|ui| {
        for c in ["#ffffff", "#000000", "#fff2a8", "#cfe8ff", "#d9f2e3", "#f7dcdc"] {
            let col = crate::theme::parse_hex(c).unwrap_or(Color32::GRAY);
            if swatch(ui, col, get("to").as_deref() == Some(c), c).clicked() {
                app.exec_sel("node.fill", serde_json::json!({"to": c}));
            }
        }
    });
    crate::app::syslook::menu_head(ui, crate::i18n::tr("Muster"));
    ui.horizontal(|ui| {
        for (label, m) in [("Ohne", "none"), ("Streifen", "stripes"), ("Punkte", "dots"), ("Gitter", "grid")] {
            if ui.selectable_label(get("pattern").as_deref().unwrap_or("none") == m, crate::i18n::tr(label)).clicked() {
                app.exec_sel("node.fill", serde_json::json!({"pattern": m}));
            }
        }
    });
    ui.separator();
    if ui.button(crate::i18n::tr("Zurücksetzen")).clicked() {
        app.exec_sel("node.fill", serde_json::json!({"gradient": null, "to": null, "pattern": null}));
        ui.close();
    }
}

/// Größe: Textbreite, Mindesthöhe, Innenrand.
pub(super) fn size_menu(app: &mut Mindfrei, ui: &mut Ui, n: &crate::model::Node) {
    for (label, key, prop, lo, hi) in [
        ("Textbreite", "width", crate::model::P_WIDTH, 40.0f32, 800.0f32),
        ("Mindesthöhe", "height", crate::model::P_HEIGHT, 16.0, 400.0),
        ("Innenrand", "padding", crate::model::P_PADDING, 0.0, 60.0),
    ] {
        ui.horizontal(|ui| {
            let cur = n.prop_f32(prop);
            let mut on = cur.is_some();
            if ui.sys_checkbox(&mut on, crate::i18n::tr(label)).changed() {
                let v = if on { serde_json::json!(cur.unwrap_or(if key == "padding" { 10.0 } else { lo * 4.0 })) } else { serde_json::Value::Null };
                app.exec_sel("node.size", serde_json::json!({ key: v }));
            }
            if let Some(mut v) = cur {
                if ui.add(crate::app::syslook::Slider::new(&mut v, lo..=hi).integer()).changed() {
                    app.exec_sel("node.size", serde_json::json!({ key: v }));
                }
            }
        });
    }
    ui.separator();
    ui.horizontal(|ui| {
        ui.label(crate::i18n::tr("Zeilenabstand"));
        let cur = mindfrei_core::look::line_spacing(n);
        for v in [1.0f32, 1.15, 1.5, 2.0] {
            if ui.selectable_label((cur - v).abs() < 0.01, format!("{v}")).clicked() {
                app.exec_sel("node.lineSpacing", serde_json::json!({"value": v}));
            }
        }
    });
}
