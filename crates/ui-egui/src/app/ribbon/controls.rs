//! Menüs für Thema, Linie, Füllung, Größe.

use crate::app::syslook::SysUi as _;
use super::*;

/// Gruppe „Themenform“ im Kontext-Register Punktformat: Form, Rahmen, Füllung, Schatten, Größe, Astlinie.
pub(super) fn topic_group(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let n = app.s.map.nodes[app.s.sel].clone();
    let is_root = app.s.sel == app.s.map.root;
    // Sperren steht unter Start › Bearbeiten, Hochgestellt unter Start › Schriftart
    group(ui, k, "Themenform", |ui| {
        column(ui, |ui| {
            let sh = small(ui, k, Icon::ShapeRounded, "Form", "Eigene Form dieses Themas: Ellipse, Raute, Sechseck, Wolke, Zettel …", n.prop(crate::model::P_SHAPE).is_some(), true);
            egui::Popup::menu(&sh).show(|ui| {
                for (label, id) in [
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
                ] {
                    if ui.button(crate::i18n::tr(label)).clicked() {
                        app.run(&format!("node.shape.{id}"));
                        ui.close();
                    }
                }
            });
            let border = crate::more::kv(n.prop(crate::model::P_BORDER));
            let b = small(ui, k, Icon::ShapeRect, "Rahmen", "Farbe, Stärke und Strichart des Rahmens", !border.is_empty(), true);
            egui::Popup::menu(&b).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| stroke_menu(app, ui, "node.border", &border, true));
            let fill = crate::more::kv(n.prop(crate::model::P_FILL));
            let f = small(ui, k, Icon::Highlight, "Füllung", "Farbverlauf und Muster", !fill.is_empty(), true);
            egui::Popup::menu(&f).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| fill_menu(app, ui, &fill));
        });
        column(ui, |ui| {
            let shadow = n.prop(crate::model::P_SHADOW) == Some("true");
            if small(ui, k, Icon::Floating, "Schatten", "Schatten unter dem Thema", shadow, true).clicked() {
                app.run("node.shadow");
            }
            let sized = n.prop(crate::model::P_WIDTH).is_some() || n.prop(crate::model::P_HEIGHT).is_some() || n.prop(crate::model::P_PADDING).is_some();
            let sz = small(ui, k, Icon::Spacing, "Größe", "Feste Textbreite, Mindesthöhe und Innenrand", sized, true);
            egui::Popup::menu(&sz).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| size_menu(app, ui, &n));
            let line = crate::more::kv(n.prop(crate::model::P_LINE));
            let l = small(ui, k, Icon::LineCurve, "Astlinie", "Stärke, Strichart und Pfeil der Linie zu diesem Thema", !line.is_empty(), !is_root);
            egui::Popup::menu(&l).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| stroke_menu(app, ui, "node.line", &line, false));
        });
    });
}

/// Rahmen bzw. Astlinie: Stärke, Strichart (und Farbe bzw. Pfeil).
pub(super) fn stroke_menu(app: &mut Mindfrei, ui: &mut Ui, cmd: &str, cur: &[(String, String)], color: bool) {
    let get = |k: &str| crate::more::kv_get(cur, k).map(String::from);
    ui.label(RichText::new(crate::i18n::tr("Stärke")).weak());
    ui.horizontal(|ui| {
        for w in [0.5f32, 1.0, 2.0, 3.0, 5.0, 8.0] {
            let on = get("width").and_then(|v| v.parse::<f32>().ok()) == Some(w);
            if ui.selectable_label(on, format!("{w}")).clicked() {
                app.exec_sel(cmd, serde_json::json!({"width": w}));
            }
        }
    });
    ui.label(RichText::new(crate::i18n::tr("Strichart")).weak());
    ui.horizontal(|ui| {
        for (label, d) in [("Durchgezogen", "solid"), ("Gestrichelt", "dashed"), ("Gepunktet", "dotted")] {
            if ui.selectable_label(get("dash").as_deref() == Some(d), crate::i18n::tr(label)).clicked() {
                app.exec_sel(cmd, serde_json::json!({"dash": d}));
            }
        }
    });
    if color {
        ui.label(RichText::new(crate::i18n::tr("Farbe")).weak());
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
    ui.label(RichText::new(crate::i18n::tr("Verlauf")).weak());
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
    ui.label(RichText::new(crate::i18n::tr("Muster")).weak());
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
