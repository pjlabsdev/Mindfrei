//! Kontext-Register Bildformat: alles zur Bearbeitung des Bilds am ausgewählten Punkt.

use super::*;
use crate::app::sheet_ui::office::{self, Lead};
use crate::app::syslook::{explain, Slider};
use mindfrei_core::imaging::{self, Frame};
use serde_json::json;

/// Ein Weltpunkt ist bei 100 % ein Punkt (1/72 Zoll).
use crate::app::syslook::CM;

pub(super) fn tab_picture(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let style = Picture::shared(app, imaging::style_of).flatten();

    group(ui, k, "Bild", |ui| {
        if big(ui, k, Icon::Image, "Bild\nändern …", "Anderes Bild einsetzen; Größe, Vorlage und Korrekturen bleiben", false, true).clicked() {
            app.run("node.imagePick");
        }
        column(ui, |ui| {
            if small(ui, k, Icon::Save, "Speichern unter …", "Bild mit Korrekturen und Form als PNG- oder JPEG-Datei speichern", false, app.gate("image.saveAs")).clicked() {
                app.run("image.saveAs");
            }
            if small(ui, k, Icon::Copy, "Kopieren", "Bild in die Zwischenablage kopieren, zum Einfügen in andere Programme", false, app.gate("image.copy")).clicked() {
                app.run("image.copy");
            }
            if app.gate("image.embed").open() {
                if small(ui, k, Icon::Embed, "Einbetten", "Verknüpfte Bilddatei in die Map übernehmen; danach lässt sich das Bild drehen und zuschneiden", false, true).clicked() {
                    app.run("image.embed");
                }
            } else if small(ui, k, Icon::Delete, "Entfernen", "Bild vom Punkt entfernen", false, true).clicked() {
                app.run("image.remove");
            }
        });
    });
    let open = group_launch(ui, k, "Anpassen", ("image.format", "Bild formatieren: Helligkeit, Kontrast, Sättigung und Transparenz rechts im Bereich", app.gate("image.format")), |ui| {
        picture_adjust_button(app, ui, k);
        column(ui, |ui| {
            picture_color_button(app, ui, k);
            picture_effects_button(app, ui, k);
            picture_transparency_button(app, ui, k);
        });
        column(ui, |ui| {
            picture_compress_button(app, ui, k);
            if small(ui, k, Icon::ClearFormat, "Zurücksetzen", "Korrekturen, Farbe, Effekte, Form, Rahmen, Schatten und Größe zurücksetzen", false, app.gate("image.reset")).clicked() {
                app.run("image.reset");
            }
            picture_alt_button(app, ui, k);
        });
    });
    if open {
        app.run("image.format");
    }
    group(ui, k, "Bildvorlagen", |ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
            for row in imaging::STYLES.chunks(4) {
                ui.horizontal(|ui| {
                    for s in row {
                        let r = style_tile(ui, k, s, style == Some(s.id), app.gate("image.style"));
                        quick::named(ui, &format!("image.style.{}", s.id), r.rect);
                        if r.clicked() {
                            app.exec_sel("image.style", json!({"name": s.id}));
                        }
                    }
                });
            }
        });
        column(ui, |ui| {
            picture_shape_button(app, ui, k);
            picture_frame_button(app, ui, k);
            if small(ui, k, Icon::Floating, "Schatten", "Weicher Schatten unter dem Bild", app.is_on("image.shadow"), app.gate("image.shadow")).clicked() {
                app.run("image.shadow");
            }
        });
    });
    group(ui, k, "Anordnen", |ui| {
        picture_position_button(app, ui, k);
        column(ui, |ui| {
            if small(ui, k, Icon::RotateRight, "Rechts drehen", "Bild um 90° nach rechts drehen", false, app.gate("image.rotateRight")).clicked() {
                app.run("image.rotateRight");
            }
            if small(ui, k, Icon::RotateLeft, "Links drehen", "Bild um 90° nach links drehen", false, app.gate("image.rotateLeft")).clicked() {
                app.run("image.rotateLeft");
            }
            picture_flip_button(app, ui, k);
        });
    });
    group(ui, k, "Größe", |ui| {
        if big(ui, k, Icon::Crop, "Zuschneiden", "Ränder abschneiden, frei oder mit festem Seitenverhältnis", app.img_crop.is_some(), app.gate("image.cropEdit")).clicked() {
            app.run("image.cropEdit");
        }
        column(ui, |ui| {
            size_fields(app, ui);
            if small(ui, k, Icon::Zoom100, "Standardgröße", "Bild wieder in der Größe wie nach dem Einfügen zeigen", false, app.gate("image.size100")).clicked() {
                app.run("image.size100");
            }
        });
    });
}

/// Menü unter einem Knopf, das bei Klicks darin offen bleibt (Regler, mehrere Einstellungen).
pub(super) fn popup(b: &egui::Response, add: impl FnOnce(&mut Ui)) {
    crate::app::syslook::popup(b).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        // Menüzeilen füllen die ganze Breite: ohne feste Breite würde das Menü so breit wie das Fenster
        ui.set_width(240.0);
        add(ui);
    });
}

/// Menü mit einer Auswahl; `cmd` = Befehl und Parameter.
pub(super) fn choices(app: &mut Mindfrei, k: &Tok, b: &egui::Response, cmd: (&str, &str), cur: &str, items: &[(&str, &str)]) {
    popup(b, |ui| {
        for (id, label) in items {
            if office::menu_row(ui, k, Lead::None, crate::i18n::tr(label), "", cur == *id, true).clicked() {
                app.exec_sel(cmd.0, json!({ cmd.1: id }));
                ui.close();
            }
        }
    });
}

/// Beschrifteter Regler bis 100; Ziehen ergibt einen einzigen Schritt im Verlauf.
pub(super) fn slider(app: &mut Mindfrei, ui: &mut Ui, cmd: &str, label: &str, key: &str, value: f32, min: f32) {
    ui.label(crate::i18n::tr(label));
    let mut v = value;
    if ui.add(Slider::new(&mut v, min..=100.0).integer().suffix(" %")).changed() {
        app.exec_picture(ui, cmd, json!({ key: v }));
    }
}

/// Höhe und Breite des Bilds; bei mehreren Bildern gilt eine Zahl für alle.
pub(super) fn size_fields(app: &mut Mindfrei, ui: &mut Ui) {
    let sizes: Vec<(NodeId, (f32, f32))> = app.meant("image.scale").into_iter().filter_map(|i| Some((i, draw::image_box(&app.s.map, i, &app.images)?))).collect();
    size_field(app, ui, "Höhe", sizes.iter().map(|&(i, (_, h))| (i, h)).collect());
    size_field(app, ui, "Breite", sizes.iter().map(|&(i, (w, _))| (i, w)).collect());
}

/// Höhe oder Breite in Zentimetern; das Seitenverhältnis bleibt immer erhalten.
fn size_field(app: &mut Mindfrei, ui: &mut Ui, label: &str, sizes: Vec<(NodeId, f32)>) {
    let row = ui.allocate_ui_with_layout(vec2(0.0, SMALL_H), Layout::left_to_right(Align::Center), |ui| {
        ui.set_min_height(SMALL_H);
        // so hoch wie eine kleine Schaltfläche, sonst ragt die Spalte in den Gruppennamen
        ui.spacing_mut().interact_size.y = SMALL_H - 2.0;
        ui.spacing_mut().button_padding.y = 0.0;
        let label = crate::i18n::tr(label);
        ui.add_space(4.0);
        ui.allocate_ui_with_layout(vec2(44.0, SMALL_H), Layout::left_to_right(Align::Center), |ui| {
            ui.set_min_width(44.0);
            ui.label(RichText::new(label).size(12.5));
        });
        // Größe in cm bei Maßstab 1
        let full = |app: &Mindfrei, (i, pt): (NodeId, f32)| pt * CM / imaging::scale(&app.s.map.nodes[i]);
        // nur Größen anbieten, die `image.scale` auch annimmt, und zwar bei jedem Bild
        let (lo, hi) = sizes.iter().map(|&s| full(app, s)).fold((0.0f32, f32::MAX), |(lo, hi), f| (lo.max(f * imaging::SCALE.start()), hi.min(f * imaging::SCALE.end())));
        let known = !sizes.is_empty() && sizes.iter().all(|s| s.1 > 0.0);
        // verschieden große Bilder: Das Feld bleibt leer
        let was = match sizes.first() {
            Some(a) if sizes.iter().all(|b| (a.1 - b.1).abs() * CM < 0.02) => a.1 * CM,
            Some(_) => f32::NAN,
            None => 0.0,
        };
        let mut cm = was;
        let range = if known { lo..=hi.max(lo) } else { 0.0..=0.0 };
        let field = |ui: &mut Ui| crate::app::syslook::spin(ui, &mut cm, range, 0.1, 72.0, |d| d.max_decimals(2).suffix(" cm").update_while_editing(false));
        let r = ui.gated(gate(known, "Das Bild fehlt oder lässt sich nicht laden"), label, field).inner.tip(crate::i18n::tr("Größe eintippen oder mit der Maus ziehen; das Seitenverhältnis bleibt"));
        if !r.changed() || !known || cm.is_nan() || (cm - was).abs() <= 0.004 {
            return;
        }
        if sizes.len() == 1 {
            return app.exec_picture(ui, "image.scale", json!({"by": cm / was}));
        }
        let steps = sizes.iter().map(|&s| ("image.scale", json!({"id": s.0, "value": cm / full(app, s)}))).collect();
        app.run_steps("image.scale", steps);
    });
    quick::named(ui, "menu.pictureSize", row.response.rect);
}

/// Bildrahmen: Stärke, Strichart, Farbe.
pub(super) fn frame_menu(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, fr: &Frame) {
    if office::menu_row(ui, k, Lead::None, crate::i18n::tr("Kein Rahmen"), "", fr.width == 0.0, true).clicked() {
        app.exec_sel("image.frame", json!({"width": 0}));
    }
    ui.separator();
    // NaN: verschieden breite
    let on = fr.width != 0.0;
    crate::app::syslook::menu_head(ui, crate::i18n::tr("Farbe"));
    app.color_menu(ui, ColorTarget::Sel("image.frame", "color"), on.then_some(fr.color.as_str()), MenuOpts::default());
    ui.separator();
    slider_width(app, ui, fr.width);
    ui.label(RichText::new(crate::i18n::tr("Strichart")).weak());
    for (id, label) in [("solid", "Durchgezogen"), ("dashed", "Gestrichelt")] {
        if office::menu_row(ui, k, Lead::None, crate::i18n::tr(label), "", on && fr.dash == id, gate(on, "Zuerst eine Stärke einstellen, noch hat das Bild keinen Rahmen")).clicked() {
            app.exec_sel("image.frame", json!({"dash": id}));
        }
    }
}

fn slider_width(app: &mut Mindfrei, ui: &mut Ui, width: f32) {
    ui.label(RichText::new(crate::i18n::tr("Stärke")).weak());
    let mut w = width;
    if ui.add(Slider::new(&mut w, 0.0..=12.0).step_by(0.5).fixed_decimals(1).suffix(" pt")).changed() {
        app.exec_picture(ui, "image.frame", json!({"width": w}));
    }
}

/// Kachel einer Bildvorlage: kleine Landschaft mit Form, Rahmen und Schatten der Vorlage.
fn style_tile(ui: &mut Ui, k: &Tok, s: &imaging::Style, on: bool, gate: Gate) -> egui::Response {
    let enabled = gate.open();
    let (r, resp) = ui.allocate_exact_size(vec2(42.0, 34.0), if enabled { Sense::click() } else { Sense::hover() });
    paint_fill(ui, r, 4.0, &resp, k, on, enabled);
    if on {
        ui.painter().rect_stroke(r, 4.0, Stroke::new(1.0, k.accent), StrokeKind::Inside);
    }
    style_picture(ui.painter(), Rect::from_center_size(r.center(), vec2(32.0, 22.0)), s, enabled, k.input_border);
    let name = crate::i18n::trc("Bildvorlage", s.name);
    explain(resp, &gate, Some(name.to_string()), name, false)
}

/// Landschaft in Form, Rahmen und Schatten einer Bildvorlage.
pub(in crate::app) fn style_picture(p: &egui::Painter, pic: Rect, s: &imaging::Style, enabled: bool, edge: Color32) {
    let fade = |c: Color32| if enabled { c } else { c.gamma_multiply(0.4) };
    let u = pic.width() / 32.0;
    if s.shadow {
        for i in 0..4 {
            let q = pic.translate(vec2(1.0, 1.5) * u).expand(i as f32 * 0.8 * u);
            p.add(egui::Shape::convex_polygon(draw::image_outline(q, s.shape), Color32::from_black_alpha(26), Stroke::NONE));
        }
    }
    let (sky, hill) = (fade(Color32::from_rgb(0x8f, 0xc7, 0xee)), fade(Color32::from_rgb(0x3f, 0x9b, 0x6c)));
    let steps = if s.soft > 0.0 { 5 } else { 1 };
    for i in 0..steps {
        let q = pic.shrink(i as f32 * 1.4 * u);
        let a = if steps == 1 { 1.0 } else { 0.35 };
        p.add(egui::Shape::convex_polygon(draw::image_outline(q, s.shape), sky.gamma_multiply(a), Stroke::NONE));
    }
    let base = pic.bottom() - 5.0 * u;
    p.add(egui::Shape::convex_polygon(vec![pos2(pic.center().x - 9.0 * u, base), pos2(pic.center().x - 1.0 * u, base - 9.0 * u), pos2(pic.center().x + 9.0 * u, base)], hill, Stroke::NONE));
    if let Some((c, w)) = s.border {
        let c = fade(crate::theme::parse_hex(c).unwrap_or(Color32::WHITE));
        let w = w * 0.55 * u;
        p.add(egui::Shape::line(draw::image_outline(pic.shrink(w / 2.0), s.shape), Stroke::new(w, c)));
    } else if s.id == "none" {
        p.rect_stroke(pic, 0.0, Stroke::new(1.0, edge), StrokeKind::Inside);
    }
}
