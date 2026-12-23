//! Tests des Registers Bildformat ohne Bildschirm.

use super::headless::{app, ribbon_at, sample_picture};
use super::*;

/// Bildformat erscheint nur bei einem ausgewählten Punkt mit Bild, ganz am Schluss der Register.
#[test]
fn picture_tab_only_with_picture_selected() {
    let mut map = Map::new("Mitte");
    let a = map.add_child(map.root, "Mit Bild");
    let b = map.add_child(map.root, "Ohne");
    map.nodes[a].image = Some(sample_picture().into());
    let mut app = app(map);
    app.s.sel = a;
    assert!(app.im_tab_shown());
    app.run("image.tab");
    assert_eq!(app.ribbon_tab, ribbon::IM_TAB);
    // Punkt ohne Bild gewählt: weiter mit Punktformat
    app.s.sel = b;
    assert!(!app.im_tab_shown());
    ribbon_at(&mut app, &egui::Context::default(), 1360.0);
    assert_eq!(app.ribbon_tab, ribbon::PT_TAB);
    // Klick ins Leere: beide Kontext-Register weg
    app.s.sel = a;
    app.deselected = Some(a);
    assert!(!app.im_tab_shown());
    app.deselected = None;
    // Bild entfernt
    app.run("image.remove");
    assert!(app.s.map.nodes[a].image.is_none() && !app.im_tab_shown());
}

/// Ein gezogener Regler ergibt einen Schritt im Verlauf, auch bei mehreren Punkten.
#[test]
fn picture_slider_is_one_undo_step() {
    let mut map = Map::new("Mitte");
    let a = map.add_child(map.root, "A");
    let b = map.add_child(map.root, "B");
    for id in [a, b] {
        map.nodes[id].image = Some(sample_picture().into());
    }
    let mut app = app(map);
    app.s.sel = a;
    let look = |app: &Mindfrei, id: usize| mindfrei_core::imaging::Fx::of(&app.s.map.nodes[id]);
    for multi in [false, true] {
        if multi {
            app.multi.insert(b);
        }
        let steps = app.s.undo.len();
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput { time: Some(if multi { 50.0 } else { 1.0 }), ..Default::default() }, |ui| {
            for v in [10, 20, 30] {
                app.exec_picture(ui, "image.adjust", json!({"brightness": v}));
            }
            app.exec_picture(ui, "image.adjust", json!({"contrast": 5}));
        });
        out.textures_delta.clear();
        assert_eq!(app.s.undo.len(), steps + 2, "Helligkeit und Kontrast sind je ein Schritt");
        assert_eq!(look(&app, a).brightness, 30.0);
        assert_eq!(look(&app, b).brightness, if multi { 30.0 } else { 0.0 });
        app.run("edit.undo");
        app.run("edit.undo");
        assert_eq!((look(&app, a).brightness, look(&app, a).contrast), (0.0, 0.0));
    }
}

/// Der Export zeigt Form, Rahmen, Schatten und Alternativtext des Bilds.
#[test]
fn picture_look_is_exported() {
    let mut map = Map::new("Mitte");
    let a = map.add_child(map.root, "");
    map.nodes[a].image = Some(sample_picture().into());
    let mut app = app(map);
    app.s.sel = a;
    let images = draw::ImageCache::default();
    let svg = |app: &Mindfrei| draw::standalone_svg(&app.s.map, &app.theme().clone(), &images);
    let plain = svg(&app);
    assert_eq!(plain.matches("<image ").count(), 1);
    app.run("image.shadow");
    app.exec("image.frame", json!({"shape": "ellipse", "color": "#c42b1c", "width": 4}));
    app.exec("image.alt", json!({"text": "Farbverlauf"}));
    let out = svg(&app);
    assert_eq!(out.matches("<image ").count(), 2, "Schatten und Bild");
    assert!(out.contains("<title>Farbverlauf</title>") && out.contains("#c42b1c"));
    let png = render_png(&out).expect("PNG");
    assert!(image::load_from_memory(&png).is_ok());
    // kleines Bild lässt sich auch verkleinern
    let mut m = app.s.map.clone();
    m.nodes[a].set_prop(mindfrei_core::imaging::P_IMG_SCALE, Some("0.5"));
    let (w0, w1) = (draw::image_box(&app.s.map, a, &images).unwrap().0, draw::image_box(&m, a, &images).unwrap().0);
    assert!((w1 / w0 - 0.5).abs() < 0.01);
}

/// Eine andere Änderung zwischen zwei Reglerbewegungen bleibt ein eigener Schritt.
#[test]
fn picture_slider_step_ends_with_other_command() {
    let mut map = Map::new("Mitte");
    let a = map.add_child(map.root, "A");
    map.nodes[a].image = Some(sample_picture().into());
    let mut app = app(map);
    app.s.sel = a;
    let steps = app.s.undo.len();
    let ctx = egui::Context::default();
    let mut out = ctx.run_ui(egui::RawInput { time: Some(1.0), ..Default::default() }, |ui| {
        app.exec_picture(ui, "image.adjust", json!({"brightness": 10}));
        app.exec_sel("image.adjust", json!({"color": "sepia"}));
        app.exec_picture(ui, "image.adjust", json!({"brightness": 20}));
    });
    out.textures_delta.clear();
    assert_eq!(app.s.undo.len(), steps + 3);
    app.run("edit.undo");
    let fx = mindfrei_core::imaging::Fx::of(&app.s.map.nodes[a]);
    assert_eq!((fx.brightness, fx.color), (10.0, "sepia"));
}

/// Berechnete Bilder liegen unter kurzen Schlüsseln und begrenzt im Speicher.
#[test]
fn derived_pictures_keep_short_keys() {
    use draw::Images;
    let images = draw::ImageCache::default();
    let pic = sample_picture();
    for v in 1..=80 {
        let fx = mindfrei_core::imaging::Fx { brightness: v as f32, ..Default::default() };
        assert_eq!(images.size(&fx.key(&pic)), Some((240.0, 160.0)));
    }
    let entries = images.entries.borrow();
    assert!(entries.len() <= 65, "{} Einträge", entries.len());
    assert!(entries.keys().filter(|k| k.starts_with("fx:")).all(|k| k.len() < 200));
}

/// Auch Cliparts tragen ihren Alternativtext im SVG.
#[test]
fn clipart_alt_text_is_exported() {
    let mut map = Map::new("Mitte");
    let a = map.add_child(map.root, "");
    let name = mindfrei_core::media::CLIPARTS[0].0;
    map.nodes[a].image = Some(format!("clip:{name}").into());
    let mut app = app(map);
    app.s.sel = a;
    app.exec("image.alt", json!({"text": "Zeichnung"}));
    let out = draw::standalone_svg(&app.s.map, &app.theme().clone(), &draw::ImageCache::default());
    assert!(out.contains("<title>Zeichnung</title>"));
    assert_eq!(out.matches("<g").count(), out.matches("</g>").count());
}

/// Eigenschaften nennen ein eingebettetes Bild beim Namen, statt seine Daten zu zeigen.
#[test]
fn picture_label_never_shows_data() {
    use image_ui::image_label;
    assert_eq!(image_label("data:image/png;base64,iVBOR/Ab+cd/ErkJggg=="), "eingebettet (PNG, 1 KB)");
    assert_eq!(image_label("/bilder/foto.jpg"), "foto.jpg");
    let (id, name) = mindfrei_core::media::CLIPARTS[0];
    assert_eq!(image_label(&format!("clip:{id}")), name);
}
