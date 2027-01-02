//! Menüs für Thema, Linie, Füllung, Größe.

use super::*;
use crate::app::inspector::{shadow_preset, Page, GLOWS, SHADOWS};

/// Gruppe „Themenform“ im Kontext-Register Format: Formatbereich, Fülleffekt, Formkontur, Formeffekte, Form, Größe, Astlinie.
pub(super) fn topic_group(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    // Sperren steht unter Überprüfen › Schützen, Hochgestellt unter Start › Schriftart
    let mut toggle = false;
    let open = group_launch(ui, k, "Themenform", ("dialog.topic", "Thema formatieren: Form, Füllung, Linie, Effekte, Größe und Text", app.gate("dialog.topic")), |ui| {
        if big(ui, k, Icon::FormatPane, "Format-\nbereich", "Formatbereich rechts öffnen: Füllung, Linie, Effekte, Größe und Text im Einzelnen einstellen", app.format_pane_open(), app.gate("dialog.topic")).clicked() {
            toggle = true;
        }
        column(ui, |ui| {
            fill_button(app, ui, k);
            border_button(app, ui, k);
            topic_effects_button(app, ui, k);
        });
        column(ui, |ui| {
            shape_button(app, ui, k);
            topic_size_button(app, ui, k);
            branch_line_button(app, ui, k);
        });
    });
    // ein zweiter Klick schließt den Bereich wieder
    if (open || toggle) && app.format_pane_open() {
        app.show_panel = false;
    } else if open || toggle {
        app.run("dialog.topic");
    }
}

/// Eintrag am Ende eines Menüs, der den Formatbereich auf der passenden Seite öffnet.
fn more_options(app: &mut Mindfrei, ui: &mut Ui, page: Page) {
    ui.separator();
    if syslook::icon_item(ui, Icon::FormatPane, "Weitere Optionen …", true).clicked() {
        app.open_format_pane(page);
        ui.close();
    }
}

/// Formeffekte: Schatten und Leuchten als Voreinstellungen.
pub(super) fn effects_menu(app: &mut Mindfrei, ui: &mut Ui) {
    // `None`: nur manche haben ihn, dann ist nichts hervorgehoben
    let (shadow, glow) = (app.shared_shadow(), app.shared_glow());
    syslook::menu_head(ui, crate::i18n::tr("Schatten"));
    if ui.selectable_label(shadow == Some(None), crate::i18n::tr("Kein Schatten")).clicked() {
        app.exec_sel("node.shadow", serde_json::json!({"shadow": false}));
        ui.close();
    }
    for (i, (label, angle, distance)) in SHADOWS.into_iter().enumerate() {
        let on = shadow.iter().flatten().any(|s| s.angle == angle && s.distance == distance);
        if ui.selectable_label(on, crate::i18n::trc("Formatbereich", label)).clicked() {
            app.exec_sel("node.shadow", shadow_preset(i));
            ui.close();
        }
    }
    syslook::menu_head(ui, crate::i18n::tr("Leuchten"));
    if ui.selectable_label(glow == Some(None), crate::i18n::tr("Kein Leuchten")).clicked() {
        app.exec_sel("node.glow", serde_json::json!({"size": null}));
        ui.close();
    }
    for (label, size) in GLOWS {
        if ui.selectable_label(glow.iter().flatten().any(|g| g.size == size), crate::i18n::trc("Formatbereich", label)).clicked() {
            app.exec_sel("node.glow", serde_json::json!({"size": size}));
            ui.close();
        }
    }
    more_options(app, ui, Page::Effects);
}

/// Rahmen bzw. Astlinie: Stärke, Strichart (und Farbe bzw. Pfeil).
pub(super) fn stroke_menu(app: &mut Mindfrei, ui: &mut Ui, cmd: &str, cur: &[(String, String)], color: bool) {
    let get = |k: &str| crate::more::kv_get(cur, k).map(String::from);
    if color {
        // wie „Formkontur“ in Word: zuerst die Farben, darunter Stärke und Strichart
        app.color_menu(ui, ColorTarget::Sel("node.border", "color"), get("color").as_deref(), MenuOpts::default());
        ui.separator();
    }
    crate::app::syslook::menu_head(ui, crate::i18n::tr("Stärke"));
    ui.horizontal(|ui| {
        for w in [0.5f32, 1.0, 2.0, 3.0, 5.0, 8.0] {
            let on = get("width").and_then(|v| v.parse::<f32>().ok()) == Some(w);
            if ui.selectable_label(on, crate::i18n::number(f64::from(w), 1)).clicked() {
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
        let none = get("none").as_deref() == Some("true");
        if ui.selectable_label(none, crate::i18n::tr("Keine Linie")).clicked() {
            app.exec_sel(cmd, serde_json::json!({"none": if none { None } else { Some(true) }}));
        }
    } else {
        let arrow = get("arrow").as_deref() == Some("true");
        if ui.selectable_label(arrow, crate::i18n::tr("Pfeil am Ende")).clicked() {
            app.exec_sel(cmd, serde_json::json!({"arrow": !arrow}));
        }
    }
    ui.separator();
    if ui.button(crate::i18n::tr("Zurücksetzen")).clicked() {
        app.exec_sel(cmd, if color { serde_json::json!({"width": null, "dash": null, "color": null, "transparency": null, "none": null}) } else { serde_json::json!({"width": null, "dash": null, "arrow": null}) });
        ui.close();
    }
    more_options(app, ui, Page::Fill);
}

/// Vorschläge für die zweite Farbe des Verlaufs
const FILL_TO: [&str; 6] = ["#ffffff", "#000000", "#fff2a8", "#cfe8ff", "#d9f2e3", "#f7dcdc"];

/// Füllung wie „Fülleffekt“ in Word: zuerst die Farben, darunter Verlauf mit zweiter Farbe und Muster.
pub(super) fn fill_menu(app: &mut Mindfrei, ui: &mut Ui, cur: &[(String, String)]) {
    let get = |k: &str| crate::more::kv_get(cur, k).map(String::from);
    let fill = app.shared_node().background;
    app.color_menu(ui, ColorTarget::Sel("node.fill", "color"), fill.as_deref(), MenuOpts { auto: Some("Wie das Design"), none: true, ..Default::default() });
    ui.separator();
    crate::app::syslook::menu_head(ui, crate::i18n::trc("Füllung", "Verlauf"));
    ui.horizontal(|ui| {
        for (label, g) in [("Ohne", "none"), ("Senkrecht", "vertical"), ("Waagrecht", "horizontal"), ("Kreis", "radial")] {
            if ui.selectable_label(get("gradient").as_deref().unwrap_or("none") == g, crate::i18n::tr(label)).clicked() {
                app.exec_sel("node.fill", serde_json::json!({"gradient": g}));
            }
        }
    });
    ui.horizontal(|ui| {
        ui.add_space(12.0);
        for c in FILL_TO {
            let col = crate::theme::parse_hex(c).unwrap_or(Color32::GRAY);
            if swatch(ui, col, get("to").as_deref() == Some(c), c).clicked() {
                app.exec_sel("node.fill", serde_json::json!({"to": c}));
            }
        }
        app.color_wheel_window(ui, ColorTarget::Sel("node.fill", "to"), get("to").as_deref(), &FILL_TO);
    });
    crate::app::syslook::menu_head(ui, crate::i18n::trc("Füllung", "Muster"));
    ui.horizontal(|ui| {
        for (label, m) in [("Ohne", "none"), ("Streifen", "stripes"), ("Punkte", "dots"), ("Gitter", "grid")] {
            if ui.selectable_label(get("pattern").as_deref().unwrap_or("none") == m, crate::i18n::trc("Füllung", label)).clicked() {
                app.exec_sel("node.fill", serde_json::json!({"pattern": m}));
            }
        }
    });
    ui.separator();
    if ui.button(crate::i18n::tr("Zurücksetzen")).clicked() {
        app.exec_sel("node.fill", serde_json::json!({"color": null, "gradient": null, "to": null, "pattern": null, "transparency": null}));
        ui.close();
    }
    more_options(app, ui, Page::Fill);
}

/// Größe: Textbreite, Mindesthöhe, Innenrand.
pub(super) fn size_menu(app: &mut Mindfrei, ui: &mut Ui, n: &crate::model::Node) {
    for (label, key, prop, lo, hi) in [
        ("Textbreite", "width", crate::model::P_WIDTH, 40.0f32, 800.0f32),
        ("Mindesthöhe", "height", crate::model::P_HEIGHT, 16.0, 400.0),
        ("Innenrand", "padding", crate::model::P_PADDING, 0.0, 60.0),
    ] {
        crate::app::syslook::field_row(ui, |ui| {
            let mixed = n.prop(prop) == Some(crate::app::shared_look::MIXED);
            let cur = if mixed { Some(f32::NAN) } else { n.prop_f32(prop) };
            let mut on = cur.is_some();
            if ui.add(syslook::Check::new(&mut on, crate::i18n::tr(label)).mixed(mixed)).changed() {
                let v = if on { serde_json::json!(cur.filter(|v| !v.is_nan()).unwrap_or(if key == "padding" { 10.0 } else { lo * 4.0 })) } else { serde_json::Value::Null };
                app.exec_sel("node.size", serde_json::json!({ key: v }));
            }
            if let Some(mut v) = cur {
                if crate::app::syslook::cm_field(ui, &mut v, lo..=hi).changed() {
                    app.exec_sel("node.size", serde_json::json!({ key: v }));
                }
            }
        });
    }
    ui.separator();
    crate::app::syslook::field_row(ui, |ui| {
        ui.label(crate::i18n::tr("Zeilenabstand"));
        let cur = app.shared_spacing();
        for v in mindfrei_core::look::LINE_SPACINGS {
            if ui.selectable_label((cur - v).abs() < 0.01, crate::i18n::number(f64::from(v), 2)).clicked() {
                app.exec_sel("node.lineSpacing", serde_json::json!({"value": v}));
            }
        }
    });
}
