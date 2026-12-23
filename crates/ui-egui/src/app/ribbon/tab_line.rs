//! Kontext-Register Linienformat: Aussehen und Ebene der ausgewählten Beziehung.

use super::*;
use mindfrei_core::look::{ArrowLook, Dash, LineShape};
use serde_json::json;

pub(super) fn tab_line(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let Some(i) = app.picked_arrow() else { return };
    let color = app.s.map.arrows[i].color.clone();
    let bent = app.s.map.arrows[i].bend.is_some();
    let lk = ArrowLook::of(&app.s.map.arrows[i]);

    group(ui, k, "Linie", |ui| {
        column(ui, |ui| {
            let b = small_menu(ui, k, Icon::LineCurve, "Form", "Verlauf der Beziehungslinie", false, true);
            crate::app::syslook::popup(&b).show(|ui| {
                for (label, id, shape) in [("Gebogen", "curve", LineShape::Curve), ("Gerade", "straight", LineShape::Straight), ("Gewinkelt", "elbow", LineShape::Elbow)] {
                    if ui.selectable_label(lk.shape == shape, crate::i18n::tr(label)).clicked() {
                        app.exec("arrow.style", json!({"index": i, "shape": id}));
                        ui.close();
                    }
                }
            });
            let b = small_menu(ui, k, Icon::PenColor, "Farbe", "Farbe der Beziehungslinie", color.is_some(), true);
            crate::app::syslook::popup(&b).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                app.color_menu(ui, ColorTarget::Exec("arrow.set", "color", json!({"index": i})), color.as_deref(), MenuOpts { auto: Some("Automatisch"), none: false });
            });
            let b = small_menu(ui, k, Icon::LineStraight, "Stärke", "Stärke und Strichart der Beziehungslinie", false, true);
            crate::app::syslook::popup(&b).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                crate::app::syslook::menu_head(ui, crate::i18n::tr("Stärke"));
                ui.horizontal(|ui| {
                    for w in [0.5f32, 1.0, 1.6, 2.0, 3.0, 5.0, 8.0] {
                        if ui.selectable_label(lk.width == w, crate::i18n::number(f64::from(w), 1)).clicked() {
                            app.exec("arrow.style", json!({"index": i, "width": w}));
                        }
                    }
                });
                crate::app::syslook::menu_head(ui, crate::i18n::tr("Strichart"));
                ui.horizontal(|ui| {
                    for (label, d) in [("Durchgezogen", Dash::Solid), ("Gestrichelt", Dash::Dash), ("Gepunktet", Dash::Dot)] {
                        if ui.selectable_label(lk.dash == d, crate::i18n::tr(label)).clicked() {
                            app.exec("arrow.style", json!({"index": i, "dash": d.id()}));
                        }
                    }
                });
            });
        });
    });
    group(ui, k, "Pfeile", |ui| {
        column(ui, |ui| {
            for (label, key, on) in [("Anfang", "start", lk.start), ("Ende", "end", lk.end)] {
                if check(ui, label, "Pfeilspitze ein- oder ausschalten", on) {
                    app.exec("arrow.style", json!({"index": i, key: !on}));
                }
            }
        });
    });
    group(ui, k, "Anordnen", |ui| {
        column(ui, |ui| {
            if small(ui, k, Icon::LineFront, "In den Vordergrund", "Linie und Beschriftung über Themen und Text legen", false, lk.back).clicked() {
                app.run("arrow.front");
            }
            if small(ui, k, Icon::LineBack, "In den Hintergrund", "Linie hinter Themen und Text legen, damit sie nichts verdeckt", false, !lk.back).clicked() {
                app.run("arrow.back");
            }
            if small(ui, k, Icon::ResetLine, "Linienform zurücksetzen", "Diese Linie wieder automatisch führen", false, bent).clicked() {
                app.exec("arrow.set", json!({"index": i, "bend": null}));
            }
        });
    });
    group(ui, k, "Beziehung", |ui| {
        column(ui, |ui| {
            if small(ui, k, Icon::LineSwap, "Umkehren", "Anfang und Ende der Beziehung tauschen", false, true).clicked() {
                app.reverse_arrow(i);
            }
            if small(ui, k, Icon::Delete, "Löschen", "Diese Beziehung löschen; die Punkte bleiben", false, true).clicked() {
                app.remove_arrow(i);
            }
        });
    });
}
