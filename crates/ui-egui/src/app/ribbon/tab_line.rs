//! Kontext-Register Linienformat: Aussehen und Ebene der ausgewählten Beziehung.

use super::*;
use mindfrei_core::look::{ArrowLook, Dash, LineShape};
use serde_json::json;

pub(super) fn tab_line(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let Some(i) = app.picked_arrow() else { return };
    let lk = ArrowLook::of(&app.s.map.arrows[i]);

    let open = group_launch(ui, k, "Linie", ("arrow.format", "Beziehung formatieren: Beschriftung, Form, Strichart, Pfeile, Stärke und Farbe rechts im Bereich"), |ui| {
        column(ui, |ui| {
            line_shape_button(app, ui, k);
            line_color_button(app, ui, k);
            line_width_button(app, ui, k);
        });
    });
    if open {
        app.run("arrow.format");
    }
    group(ui, k, "Pfeile", |ui| {
        column(ui, |ui| {
            for (label, key, on) in [("Anfang", "start", lk.start), ("Ende", "end", lk.end)] {
                if check(ui, label, "Pfeilspitze ein- oder ausschalten", on) {
                    app.run(&format!("arrow.tip.{key}"));
                }
            }
        });
    });
    group(ui, k, "Anordnen", |ui| {
        column(ui, |ui| {
            if small(ui, k, Icon::LineFront, "In den Vordergrund", "Linie und Beschriftung über Themen und Text legen", false, app.gate("arrow.front")).clicked() {
                app.run("arrow.front");
            }
            if small(ui, k, Icon::LineBack, "In den Hintergrund", "Linie hinter Themen und Text legen, damit sie nichts verdeckt", false, app.gate("arrow.back")).clicked() {
                app.run("arrow.back");
            }
            if small(ui, k, Icon::ResetLine, "Linienform zurücksetzen", "Diese Linie wieder automatisch führen", false, app.gate("arrow.resetBend")).clicked() {
                app.run("arrow.resetBend");
            }
        });
    });
    group(ui, k, "Beziehung", |ui| {
        column(ui, |ui| {
            if small(ui, k, Icon::LineSwap, "Umkehren", "Anfang und Ende der Beziehung tauschen", false, true).clicked() {
                app.run("arrow.reverse");
            }
            if small(ui, k, Icon::Delete, "Löschen", "Diese Beziehung löschen; die Punkte bleiben", false, true).clicked() {
                app.run("arrow.delete");
            }
        });
    });
}

/// Aussehen der ausgewählten Beziehung; ohne Auswahl sind die Menüs grau
fn picked_look(app: &Mindfrei) -> ArrowLook {
    app.picked_arrow().map(|i| ArrowLook::of(&app.s.map.arrows[i])).unwrap_or_default()
}

pub(in crate::app) const LINE_SHAPES: [(&str, &str, LineShape); 3] = [("Gebogen", "curve", LineShape::Curve), ("Gerade", "straight", LineShape::Straight), ("Gewinkelt", "elbow", LineShape::Elbow)];
pub(in crate::app) const LINE_WIDTHS: [f32; 7] = [0.5, 1.0, 1.6, 2.0, 3.0, 5.0, 8.0];
pub(in crate::app) const LINE_DASHES: [(&str, Dash); 3] = [("Durchgezogen", Dash::Solid), ("Gestrichelt", Dash::Dash), ("Gepunktet", Dash::Dot)];

pub(in crate::app) fn line_shape_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let lk = picked_look(app);
    let b = small_menu(ui, k, Icon::LineCurve, "Form", "Verlauf der Beziehungslinie", false, app.gate("menu.relationShape"));
    crate::app::syslook::popup(&b).show(|ui| {
        for (label, id, shape) in LINE_SHAPES {
            if ui.selectable_label(lk.shape == shape, crate::i18n::tr(label)).clicked() {
                app.run(&format!("arrow.shape.{id}"));
                ui.close();
            }
        }
    });
}

pub(in crate::app) fn line_color_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let i = app.picked_arrow();
    let color = i.and_then(|i| app.s.map.arrows[i].color.clone());
    let b = small_menu(ui, k, Icon::PenColor, "Farbe", "Farbe der Beziehungslinie", color.is_some(), app.gate("menu.relationColor"));
    crate::app::syslook::popup(&b).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        app.color_menu(ui, ColorTarget::Exec("arrow.set", "color", json!({"index": i})), color.as_deref(), MenuOpts { auto: Some("Automatisch"), none: false, ..Default::default() });
    });
}

pub(in crate::app) fn line_width_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let lk = picked_look(app);
    let b = small_menu(ui, k, Icon::LineStraight, "Stärke", "Stärke und Strichart der Beziehungslinie", false, app.gate("menu.relationWidth"));
    crate::app::syslook::popup(&b).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        crate::app::syslook::menu_head(ui, crate::i18n::tr("Stärke"));
        ui.horizontal(|ui| {
            for w in LINE_WIDTHS {
                if ui.selectable_label(lk.width == w, crate::i18n::number(f64::from(w), 1)).clicked() {
                    app.run(&format!("arrow.width.{w:.1}"));
                }
            }
        });
        crate::app::syslook::menu_head(ui, crate::i18n::tr("Strichart"));
        ui.horizontal(|ui| {
            for (label, d) in LINE_DASHES {
                if ui.selectable_label(lk.dash == d, crate::i18n::tr(label)).clicked() {
                    app.run(&format!("arrow.dash.{}", d.id()));
                }
            }
        });
    });
}
