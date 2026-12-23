//! Menü-Knöpfe des Registers Bildformat, im Menüband und im Schnellzugriff.

use super::*;
use crate::app::sheet_ui::office::{self, Lead};
use mindfrei_core::imaging::{self, Frame, Fx};
use serde_json::json;
use super::tab_picture::{choices, frame_menu, popup, slider};

pub(in crate::app) fn picture_adjust_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let Picture { pic, fx, .. } = Picture::of(app);
    let on = fx.brightness != 0.0 || fx.contrast != 0.0 || fx.saturation != 0.0;
    let b = big_menu(ui, k, Icon::Brightness, "Korrek-\nturen", "Helligkeit, Kontrast und Sättigung", on, pic);
    popup(&b, pic, |ui| {
        for (label, key, v) in [("Helligkeit", "brightness", fx.brightness), ("Kontrast", "contrast", fx.contrast), ("Sättigung", "saturation", fx.saturation)] {
            slider(app, ui, "image.adjust", label, key, v, -100.0);
        }
        ui.separator();
        if office::menu_row(ui, k, Lead::Icon(Icon::Undo), crate::i18n::tr("Korrekturen zurücksetzen"), "", false, on).clicked() {
            app.exec_sel("image.adjust", json!({"brightness": null, "contrast": null, "saturation": null}));
        }
    });
}

pub(in crate::app) fn picture_color_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let Picture { pic, fx, .. } = Picture::of(app);
    let b = small_menu(ui, k, Icon::PictureColor, "Farbe", "Bild einfärben: Graustufen, Sepia, Schwarzweiß und mehr", fx.color != "none", pic);
    choices(app, k, &b, pic, ("image.adjust", "color"), fx.color, &[("none", "Originalfarben"), ("gray", "Graustufen"), ("sepia", "Sepia"), ("blackwhite", "Schwarzweiß"), ("invert", "Umkehren"), ("warm", "Wärmer"), ("cool", "Kühler")]);
}

pub(in crate::app) fn picture_effects_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let Picture { pic, fx, .. } = Picture::of(app);
    let b = small_menu(ui, k, Icon::Effects, "Effekte", "Weichzeichnen, schärfen oder verpixeln", fx.filter != "none", pic);
    choices(app, k, &b, pic, ("image.adjust", "filter"), fx.filter, &[("none", "Kein Effekt"), ("blur", "Weichzeichnen"), ("sharpen", "Schärfen"), ("mosaic", "Verpixeln")]);
}

pub(in crate::app) fn picture_transparency_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let Picture { pic, fx, .. } = Picture::of(app);
    let b = small_menu(ui, k, Icon::Transparency, "Transparenz", "Wie stark der Hintergrund durch das Bild scheint", fx.transparency > 0.0, pic);
    popup(&b, pic, |ui| slider(app, ui, "image.adjust", "Transparenz", "transparency", fx.transparency, 0.0));
}

pub(in crate::app) fn picture_compress_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let Picture { embedded, .. } = Picture::of(app);
    let b = small_menu(ui, k, Icon::Compress, "Komprimieren", "Bild verkleinern, damit die Map-Datei kleiner wird", false, embedded);
    popup(&b, embedded, |ui| {
        for (label, edge) in [("Hohe Qualität", 2000u32), ("Bildschirm", 1200), ("E-Mail", 600)] {
            if office::menu_row(ui, k, Lead::Icon(Icon::Compress), crate::i18n::tr(label), &format!("{edge} px"), false, true).clicked() {
                app.compress_picture(edge);
                ui.close();
            }
        }
    });
}

pub(in crate::app) fn picture_alt_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let Picture { has_alt, .. } = Picture::of(app);
    let b = small_menu(ui, k, Icon::AltText, "Alternativtext", "Beschreibung des Bilds für Vorlesehilfen; steht auch im HTML- und SVG-Export", has_alt, true);
    popup(&b, true, |ui| {
        ui.label(crate::i18n::tr("Was ist auf dem Bild zu sehen?"));
        let mut text = imaging::alt(&app.s.map.nodes[app.s.sel]).to_string();
        if crate::app::syslook::menu_fields(ui, |ui| ui.add(egui::TextEdit::multiline(&mut text).desired_rows(3).desired_width(f32::INFINITY))).changed() {
            app.exec_picture(ui, "image.alt", json!({"text": text}));
        }
    });
}

pub(in crate::app) fn picture_shape_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let Picture { pic, fx, .. } = Picture::of(app);
    let b = small_menu(ui, k, Icon::ShapeRounded, "Bildform", "Bild auf eine Form zuschneiden und Kanten weich auslaufen lassen", fx.shape != "rect" || fx.soft > 0.0, pic);
    popup(&b, pic, |ui| {
        for (id, label) in [("rect", "Rechteck"), ("rounded", "Abgerundet"), ("ellipse", "Ellipse")] {
            if office::menu_row(ui, k, Lead::None, crate::i18n::tr(label), "", fx.shape == id, true).clicked() {
                app.exec_sel("image.frame", json!({"shape": id}));
            }
        }
        ui.separator();
        slider(app, ui, "image.frame", "Weiche Kanten", "soft", fx.soft, 0.0);
    });
}

pub(in crate::app) fn picture_frame_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let Picture { pic, fr, .. } = Picture::of(app);
    let b = small_menu(ui, k, Icon::ShapeRect, "Rahmen", "Farbe, Stärke und Strichart des Bildrahmens", fr.width > 0.0, pic);
    popup(&b, pic, |ui| frame_menu(app, ui, k, &fr));
}

pub(in crate::app) fn picture_position_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let Picture { pos, .. } = Picture::of(app);
    let b = big_menu(ui, k, Icon::PicturePos, "Position", "Lage des Bilds zum Text", pos != "top", true);
    choices(app, k, &b, true, ("image.position", "at"), pos, &[("top", "Über dem Text"), ("bottom", "Unter dem Text"), ("left", "Links vom Text"), ("right", "Rechts vom Text")]);
}

pub(in crate::app) fn picture_flip_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let Picture { embedded, .. } = Picture::of(app);
    let b = small_menu(ui, k, Icon::Flip, "Spiegeln", "Bild waagrecht oder senkrecht spiegeln", false, embedded);
    popup(&b, embedded, |ui| {
        for (label, id) in [("Waagrecht spiegeln", "image.flipH"), ("Senkrecht spiegeln", "image.flipV")] {
            if office::menu_row(ui, k, Lead::Icon(Icon::Flip), crate::i18n::tr(label), "", false, true).clicked() {
                app.run(id);
                ui.close();
            }
        }
    });
}

pub(in crate::app) fn picture_size_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let b = small_menu(ui, k, Icon::Image, "Größe", "Höhe und Breite des Bilds in Zentimetern", false, true);
    popup(&b, true, |ui| size_fields(app, ui));
}

/// Was die Menüs über das Bild am ausgewählten Punkt wissen müssen.
pub(super) struct Picture {
    /// Bilddaten statt Clipart: Korrekturen, Zuschneiden und Drehen gehen nur damit
    pub pic: bool,
    pub embedded: bool,
    pub fx: Fx,
    pub fr: Frame,
    pub pos: &'static str,
    pub has_alt: bool,
}

impl Picture {
    pub(super) fn of(app: &Mindfrei) -> Self {
        let n = &app.s.map.nodes[app.s.sel];
        let key = n.image.as_deref().unwrap_or("");
        Picture { pic: !key.is_empty() && !key.starts_with("clip:"), embedded: mindfrei_core::media::is_embedded(key), fx: Fx::of(n), fr: Frame::of(n), pos: imaging::position(n), has_alt: !imaging::alt(n).is_empty() }
    }
}
