//! Kontext-Register Bildformat: alles zur Bearbeitung des Bilds am ausgewählten Punkt.

use super::*;
use crate::app::sheet_ui::office::{self, Lead};
use crate::app::syslook::Slider;
use mindfrei_core::imaging::{self, Frame, Fx};
use serde_json::json;

/// Ein Weltpunkt ist bei 100 % ein Punkt (1/72 Zoll).
const CM: f32 = 2.54 / 72.0;

pub(super) fn tab_picture(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let n = &app.s.map.nodes[app.s.sel];
    let key = n.image.as_deref().unwrap_or("");
    // Cliparts sind Zeichnungen: nur Lage, Größe und Text; Zuschneiden und Drehen braucht die Bilddaten
    let pic = !key.starts_with("clip:");
    let embedded = mindfrei_core::media::is_embedded(key);
    let linked = pic && !embedded && !key.contains("://");
    let (fx, fr) = (Fx::of(n), Frame::of(n));
    let (style, pos) = (imaging::style_of(n), imaging::position(n));
    let changed = fx != Fx::default() || fr != Frame::default() || imaging::scale(n) != 1.0;
    let has_alt = !imaging::alt(n).is_empty();
    let (iw, ih) = draw::image_box(&app.s.map, app.s.sel, &app.images).unwrap_or((0.0, 0.0));

    group(ui, k, "Bild", |ui| {
        if big(ui, k, Icon::Image, "Bild\nändern …", "Anderes Bild einsetzen; Größe, Vorlage und Korrekturen bleiben", false, true).clicked() {
            app.run("node.imagePick");
        }
        column(ui, |ui| {
            if small(ui, k, Icon::Save, "Speichern unter …", "Bild mit Korrekturen und Form als PNG- oder JPEG-Datei speichern", false, pic).clicked() {
                app.run("image.saveAs");
            }
            if small(ui, k, Icon::Copy, "Kopieren", "Bild in die Zwischenablage kopieren, zum Einfügen in andere Programme", false, pic).clicked() {
                app.run("image.copy");
            }
            if linked {
                if small(ui, k, Icon::Embed, "Einbetten", "Verknüpfte Bilddatei in die Map übernehmen; danach lässt sich das Bild drehen und zuschneiden", false, true).clicked() {
                    app.run("image.embed");
                }
            } else if small(ui, k, Icon::Delete, "Entfernen", "Bild vom Punkt entfernen", false, true).clicked() {
                app.run("image.remove");
            }
        });
    });
    group(ui, k, "Anpassen", |ui| {
        let on = fx.brightness != 0.0 || fx.contrast != 0.0 || fx.saturation != 0.0;
        let b = big(ui, k, Icon::Brightness, "Korrek-\nturen", "Helligkeit, Kontrast und Sättigung", on, pic);
        popup(&b, pic, |ui| {
            for (label, key, v) in [("Helligkeit", "brightness", fx.brightness), ("Kontrast", "contrast", fx.contrast), ("Sättigung", "saturation", fx.saturation)] {
                slider(app, ui, "image.adjust", label, key, v, -100.0);
            }
            ui.separator();
            if office::menu_row(ui, k, Lead::Icon(Icon::Undo), crate::i18n::tr("Korrekturen zurücksetzen"), "", false, on).clicked() {
                app.exec_sel("image.adjust", json!({"brightness": null, "contrast": null, "saturation": null}));
            }
        });
        column(ui, |ui| {
            let b = small(ui, k, Icon::Rainbow, "Farbe", "Bild einfärben: Graustufen, Sepia, Schwarzweiß und mehr", fx.color != "none", pic);
            choices(app, k, &b, pic, ("image.adjust", "color"), fx.color, &[("none", "Originalfarben"), ("gray", "Graustufen"), ("sepia", "Sepia"), ("blackwhite", "Schwarzweiß"), ("invert", "Umkehren"), ("warm", "Wärmer"), ("cool", "Kühler")]);
            let b = small(ui, k, Icon::Effects, "Effekte", "Weichzeichnen, schärfen oder verpixeln", fx.filter != "none", pic);
            choices(app, k, &b, pic, ("image.adjust", "filter"), fx.filter, &[("none", "Kein Effekt"), ("blur", "Weichzeichnen"), ("sharpen", "Schärfen"), ("mosaic", "Verpixeln")]);
            let b = small(ui, k, Icon::Transparency, "Transparenz", "Wie stark der Hintergrund durch das Bild scheint", fx.transparency > 0.0, pic);
            popup(&b, pic, |ui| slider(app, ui, "image.adjust", "Transparenz", "transparency", fx.transparency, 0.0));
        });
        column(ui, |ui| {
            let b = small(ui, k, Icon::Compress, "Komprimieren", "Bild verkleinern, damit die Map-Datei kleiner wird", false, embedded);
            popup(&b, embedded, |ui| {
                for (label, edge) in [("Hohe Qualität", 2000u32), ("Bildschirm", 1200), ("E-Mail", 600)] {
                    if office::menu_row(ui, k, Lead::Icon(Icon::Compress), crate::i18n::tr(label), &format!("{edge} px"), false, true).clicked() {
                        app.compress_picture(edge);
                        ui.close();
                    }
                }
            });
            if small(ui, k, Icon::ClearFormat, "Zurücksetzen", "Korrekturen, Farbe, Effekte, Form, Rahmen, Schatten und Größe zurücksetzen", false, changed).clicked() {
                app.run("image.reset");
            }
            let b = small(ui, k, Icon::AltText, "Alternativtext", "Beschreibung des Bilds für Vorlesehilfen; steht auch im HTML- und SVG-Export", has_alt, true);
            popup(&b, true, |ui| {
                ui.label(crate::i18n::tr("Was ist auf dem Bild zu sehen?"));
                let mut text = imaging::alt(&app.s.map.nodes[app.s.sel]).to_string();
                if ui.add(egui::TextEdit::multiline(&mut text).desired_rows(3).desired_width(f32::INFINITY)).changed() {
                    app.exec_picture(ui, "image.alt", json!({"text": text}));
                }
            });
        });
    });
    group(ui, k, "Bildvorlagen", |ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
            for row in imaging::STYLES.chunks(4) {
                ui.horizontal(|ui| {
                    for s in row {
                        if style_tile(ui, k, s, style == Some(s.id), pic).clicked() {
                            app.exec_sel("image.style", json!({"name": s.id}));
                        }
                    }
                });
            }
        });
        column(ui, |ui| {
            let b = small(ui, k, Icon::ShapeRounded, "Bildform", "Bild auf eine Form zuschneiden und Kanten weich auslaufen lassen", fx.shape != "rect" || fx.soft > 0.0, pic);
            popup(&b, pic, |ui| {
                for (id, label) in [("rect", "Rechteck"), ("rounded", "Abgerundet"), ("ellipse", "Ellipse")] {
                    if office::menu_row(ui, k, Lead::None, crate::i18n::tr(label), "", fx.shape == id, true).clicked() {
                        app.exec_sel("image.frame", json!({"shape": id}));
                    }
                }
                ui.separator();
                slider(app, ui, "image.frame", "Weiche Kanten", "soft", fx.soft, 0.0);
            });
            let b = small(ui, k, Icon::ShapeRect, "Rahmen", "Farbe, Stärke und Strichart des Bildrahmens", fr.width > 0.0, pic);
            popup(&b, pic, |ui| frame_menu(app, ui, k, &fr));
            if small(ui, k, Icon::Floating, "Schatten", "Weicher Schatten unter dem Bild", fr.shadow, pic).clicked() {
                app.run("image.shadow");
            }
        });
    });
    group(ui, k, "Anordnen", |ui| {
        let b = big(ui, k, Icon::PicturePos, "Position", "Lage des Bilds zum Text", pos != "top", true);
        choices(app, k, &b, true, ("image.position", "at"), pos, &[("top", "Über dem Text"), ("bottom", "Unter dem Text"), ("left", "Links vom Text"), ("right", "Rechts vom Text")]);
        column(ui, |ui| {
            if small(ui, k, Icon::RotateRight, "Rechts drehen", "Bild um 90° nach rechts drehen", false, embedded).clicked() {
                app.run("image.rotateRight");
            }
            if small(ui, k, Icon::RotateLeft, "Links drehen", "Bild um 90° nach links drehen", false, embedded).clicked() {
                app.run("image.rotateLeft");
            }
            let b = small(ui, k, Icon::Flip, "Spiegeln", "Bild waagrecht oder senkrecht spiegeln", false, embedded);
            popup(&b, embedded, |ui| {
                for (label, id) in [("Waagrecht spiegeln", "image.flipH"), ("Senkrecht spiegeln", "image.flipV")] {
                    if office::menu_row(ui, k, Lead::Icon(Icon::Flip), crate::i18n::tr(label), "", false, true).clicked() {
                        app.run(id);
                        ui.close();
                    }
                }
            });
        });
    });
    group(ui, k, "Größe", |ui| {
        if big(ui, k, Icon::Crop, "Zuschneiden", "Ränder abschneiden, frei oder mit festem Seitenverhältnis", app.img_crop.is_some(), embedded).clicked() {
            app.run("image.cropEdit");
        }
        column(ui, |ui| {
            size_field(app, ui, "Höhe", ih);
            size_field(app, ui, "Breite", iw);
            let std = imaging::scale(&app.s.map.nodes[app.s.sel]) == 1.0;
            if small(ui, k, Icon::Zoom100, "Standardgröße", "Bild wieder in der Größe wie nach dem Einfügen zeigen", false, !std).clicked() {
                app.exec_sel("image.scale", json!({"value": null}));
            }
        });
    });
}

/// Menü unter einem Knopf, das bei Klicks darin offen bleibt (Regler, mehrere Einstellungen).
fn popup(b: &egui::Response, enabled: bool, add: impl FnOnce(&mut Ui)) {
    if !enabled {
        return;
    }
    egui::Popup::menu(b).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        // Menüzeilen füllen die ganze Breite: ohne feste Breite würde das Menü so breit wie das Fenster
        ui.set_width(240.0);
        add(ui);
    });
}

/// Menü mit einer Auswahl; `cmd` = Befehl und Parameter.
fn choices(app: &mut Mindfrei, k: &Tok, b: &egui::Response, enabled: bool, cmd: (&str, &str), cur: &str, items: &[(&str, &str)]) {
    popup(b, enabled, |ui| {
        for (id, label) in items {
            if office::menu_row(ui, k, Lead::None, crate::i18n::tr(label), "", cur == *id, true).clicked() {
                app.exec_sel(cmd.0, json!({ cmd.1: id }));
                ui.close();
            }
        }
    });
}

/// Beschrifteter Regler bis 100; Ziehen ergibt einen einzigen Schritt im Verlauf.
fn slider(app: &mut Mindfrei, ui: &mut Ui, cmd: &str, label: &str, key: &str, value: f32, min: f32) {
    ui.label(crate::i18n::tr(label));
    let mut v = value;
    if ui.add(Slider::new(&mut v, min..=100.0).integer().suffix(" %")).changed() {
        app.exec_picture(ui, cmd, json!({ key: v }));
    }
}

/// Höhe oder Breite in Zentimetern; das Seitenverhältnis bleibt immer erhalten.
fn size_field(app: &mut Mindfrei, ui: &mut Ui, label: &str, pt: f32) {
    ui.allocate_ui_with_layout(vec2(0.0, SMALL_H), Layout::left_to_right(Align::Center), |ui| {
        ui.set_min_height(SMALL_H);
        // so hoch wie eine kleine Schaltfläche, sonst ragt die Spalte in den Gruppennamen
        ui.spacing_mut().interact_size.y = SMALL_H - 2.0;
        ui.spacing_mut().button_padding.y = 0.0;
        let label = crate::i18n::tr(label);
        ui.add_space(4.0);
        ui.allocate_ui_with_layout(vec2(48.0, SMALL_H), Layout::left_to_right(Align::Center), |ui| {
            ui.set_min_width(48.0);
            ui.label(RichText::new(label).size(12.5));
        });
        let mut cm = pt * CM;
        // nur Größen anbieten, die `image.scale` auch annimmt
        let full = cm / imaging::scale(&app.s.map.nodes[app.s.sel]);
        let range = full * imaging::SCALE.start()..=full * imaging::SCALE.end();
        let field = egui::DragValue::new(&mut cm).speed(0.02).range(range).fixed_decimals(2).suffix(" cm").update_while_editing(false).custom_parser(|s| s.trim().trim_end_matches("cm").trim().replace(',', ".").parse().ok());
        let r = ui.add_enabled(pt > 0.0, field).on_hover_text(crate::i18n::tr("Größe eintippen oder mit der Maus ziehen; das Seitenverhältnis bleibt"));
        if r.changed() && pt > 0.0 && (cm - pt * CM).abs() > 0.004 {
            app.exec_picture(ui, "image.scale", json!({"by": cm / (pt * CM)}));
        }
    });
}

/// Bildrahmen: Stärke, Strichart, Farbe.
fn frame_menu(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, fr: &Frame) {
    if office::menu_row(ui, k, Lead::None, crate::i18n::tr("Kein Rahmen"), "", fr.width == 0.0, true).clicked() {
        app.exec_sel("image.frame", json!({"width": 0}));
    }
    ui.separator();
    ui.label(RichText::new(crate::i18n::tr("Farbe")).weak());
    ui.horizontal(|ui| {
        for c in ["#ffffff", "#242424", "#9aa0a6", "#c42b1c", "#d08a1f", "#2f8f6b", "#00838a", "#2f6db5", "#8a5cc2"] {
            let col = crate::theme::parse_hex(c).unwrap_or(Color32::GRAY);
            let r = swatch(ui, col, fr.width > 0.0 && fr.color == c, c);
            // Weiß und Schwarz auch auf gleichfarbigem Menü erkennbar
            ui.painter().circle_stroke(r.rect.center(), 8.0, Stroke::new(1.0, k.input_border));
            if r.clicked() {
                app.exec_sel("image.frame", json!({"color": c}));
            }
        }
    });
    let on = fr.width > 0.0;
    slider_width(app, ui, fr.width);
    ui.label(RichText::new(crate::i18n::tr("Strichart")).weak());
    for (id, label) in [("solid", "Durchgezogen"), ("dashed", "Gestrichelt")] {
        if office::menu_row(ui, k, Lead::None, crate::i18n::tr(label), "", on && fr.dash == id, on).clicked() {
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
fn style_tile(ui: &mut Ui, k: &Tok, s: &imaging::Style, on: bool, enabled: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(44.0, 34.0), if enabled { Sense::click() } else { Sense::hover() });
    paint_fill(ui, r, 4.0, &resp, k, on, enabled);
    if on {
        ui.painter().rect_stroke(r, 4.0, Stroke::new(1.0, k.accent), StrokeKind::Inside);
    }
    let fade = |c: Color32| if enabled { c } else { c.gamma_multiply(0.4) };
    let pic = Rect::from_center_size(r.center(), vec2(32.0, 22.0));
    let p = ui.painter();
    if s.shadow {
        for i in 0..4 {
            let q = pic.translate(vec2(1.0, 1.5)).expand(i as f32 * 0.8);
            p.add(egui::Shape::convex_polygon(draw::image_outline(q, s.shape), Color32::from_black_alpha(26), Stroke::NONE));
        }
    }
    let (sky, hill) = (fade(Color32::from_rgb(0x8f, 0xc7, 0xee)), fade(Color32::from_rgb(0x3f, 0x9b, 0x6c)));
    let steps = if s.soft > 0.0 { 5 } else { 1 };
    for i in 0..steps {
        let q = pic.shrink(i as f32 * 1.4);
        let a = if steps == 1 { 1.0 } else { 0.35 };
        p.add(egui::Shape::convex_polygon(draw::image_outline(q, s.shape), sky.gamma_multiply(a), Stroke::NONE));
    }
    let base = pic.bottom() - 5.0;
    p.add(egui::Shape::convex_polygon(vec![pos2(pic.center().x - 9.0, base), pos2(pic.center().x - 1.0, base - 9.0), pos2(pic.center().x + 9.0, base)], hill, Stroke::NONE));
    if let Some((c, w)) = s.border {
        let c = fade(crate::theme::parse_hex(c).unwrap_or(Color32::WHITE));
        let w = w * 0.55;
        p.add(egui::Shape::line(draw::image_outline(pic.shrink(w / 2.0), s.shape), Stroke::new(w, c)));
    } else if s.id == "none" {
        p.rect_stroke(pic, 0.0, Stroke::new(1.0, k.input_border), StrokeKind::Inside);
    }
    resp.on_hover_text(crate::i18n::trc("Bildvorlage", s.name))
}
