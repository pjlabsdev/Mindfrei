//! Tests der Bildwerkzeuge.

use super::*;

fn png(w: u32, h: u32) -> String {
    let img = image::RgbImage::from_fn(w, h, |x, _| if x < w / 2 { image::Rgb([255, 0, 0]) } else { image::Rgb([0, 0, 255]) });
    let mut buf = std::io::Cursor::new(Vec::new());
    img.write_to(&mut buf, image::ImageFormat::Png).expect("PNG");
    crate::media::embed_bytes(&buf.into_inner()).expect("einbetten")
}

fn decode(uri: &str) -> image::RgbImage {
    let (b, _) = crate::media::data_uri_bytes(uri).expect("data");
    image::load_from_memory(&b).expect("Bild").to_rgb8()
}

#[test]
fn rotate_flip_crop() {
    let src = png(40, 20);
    let r = decode(&transform(&src, 90, false, false, None).expect("drehen"));
    assert_eq!((r.width(), r.height()), (20, 40));
    // links rot → nach waagrechtem Spiegeln rechts rot
    let f = decode(&transform(&src, 0, true, false, None).expect("spiegeln"));
    assert_eq!(f.get_pixel(39, 0).0, [255, 0, 0]);
    let c = decode(&transform(&src, 0, false, false, Some([0.5, 0.0, 0.5, 1.0])).expect("zuschneiden"));
    assert_eq!((c.width(), c.height()), (20, 20));
    assert_eq!(c.get_pixel(0, 0).0, [0, 0, 255]);
    assert!(transform("clip:star", 90, false, false, None).is_err());
    assert!(transform(&src, 45, false, false, None).is_err());
}

#[test]
fn commands_and_undo() {
    let mut s = crate::engine::Session::new(crate::model::Map::new("Bild"));
    let r = s.map.root;
    let src = png(30, 10);
    s.map.nodes[r].image = Some(src.as_str().into());
    s.execute("image.transform", json!({"rotate": 90})).expect("drehen");
    assert_ne!(s.map.nodes[r].image.as_deref(), Some(src.as_str()));
    s.execute("edit.undo", json!({})).expect("zurück");
    assert_eq!(s.map.nodes[r].image.as_deref(), Some(src.as_str()));
    s.execute("image.scale", json!({"value": 2})).expect("Größe");
    assert_eq!(scale(&s.map.nodes[r]), 2.0);
    s.execute("image.scale", json!({"by": 0.5})).expect("kleiner");
    assert_eq!(scale(&s.map.nodes[r]), 1.0);
    assert!(s.map.nodes[r].prop(P_IMG_SCALE).is_none());
    s.execute("image.position", json!({"at": "left"})).expect("links");
    assert_eq!(position(&s.map.nodes[r]), "left");
    assert!(s.execute("image.position", json!({"at": "middle"})).is_err());
    s.map.nodes[r].image = Some("clip:star".into());
    assert!(s.execute("image.transform", json!({"rotate": 90})).is_err());
    s.execute("image.scale", json!({"value": 2})).expect("Clipart größer");
}

#[test]
fn look_is_kept_apart_from_the_picture() {
    let mut s = crate::engine::Session::new(crate::model::Map::new("Bild"));
    let r = s.map.root;
    let src = png(40, 20);
    s.map.nodes[r].image = Some(src.as_str().into());
    s.execute("image.adjust", json!({"color": "gray", "brightness": 20, "transparency": 50})).expect("Korrektur");
    s.execute("image.style", json!({"name": "oval"})).expect("Vorlage");
    let n = &s.map.nodes[r];
    // das eingebettete Bild bleibt, wie es war
    assert_eq!(n.image.as_deref(), Some(src.as_str()));
    let fx = Fx::of(n);
    assert_eq!((fx.color, fx.brightness, fx.transparency, fx.shape), ("gray", 20.0, 50.0, "ellipse"));
    assert_eq!(style_of(n), Some("oval"));
    let (back, base) = split_key(&fx.key(&src)).map(|(f, b)| (f, b.to_string())).expect("Schlüssel");
    assert!(back == fx && base == src);
    // übersteht Speichern und Öffnen
    let again = crate::mm::parse(&crate::mm::write(&s.map)).expect("lesen");
    assert_eq!(Fx::of(&again.nodes[again.root]), fx);
    // Ecke durchsichtig, Mitte grau und halb durchsichtig
    let uri = rendered_uri(&s.map.nodes[r]).expect("berechnet");
    let (b, _) = crate::media::data_uri_bytes(&uri).expect("data");
    let img = image::load_from_memory(&b).expect("Bild").to_rgba8();
    assert_eq!(img.get_pixel(0, 0).0[3], 0);
    let c = img.get_pixel(20, 10).0;
    assert!(c[0] == c[1] && c[1] == c[2] && (125..=130).contains(&c[3]), "{c:?}");
    // null und Zurücksetzen
    s.execute("image.adjust", json!({"brightness": null})).expect("null");
    assert_eq!(Fx::of(&s.map.nodes[r]).brightness, 0.0);
    s.execute("image.reset", json!({})).expect("zurücksetzen");
    assert!(s.map.nodes[r].prop(P_IMG_FX).is_none() && s.map.nodes[r].prop(P_IMG_FRAME).is_none());
    for bad in [json!({"brightness": "hell"}), json!({"color": "lila"})] {
        assert!(s.execute("image.adjust", bad).is_err());
    }
    assert!(s.execute("image.frame", json!({"color": "rot"})).is_err());
}

#[test]
fn every_look_keeps_the_size() {
    let src = image::load_from_memory(&crate::media::data_uri_bytes(&png(60, 30)).expect("data").0).expect("Bild");
    for color in COLORS {
        for filter in FILTERS {
            for shape in SHAPES {
                let out = apply(&src, &Fx { color, filter, shape, soft: 30.0, ..Fx::default() });
                assert_eq!((out.width(), out.height()), (60, 30));
            }
        }
    }
    // Schatten: Rand rundum, außen durchsichtig, in der Mitte dunkel
    let sh = apply(&src, &Fx { shadow: true, ..Fx::default() });
    let pad = (60.0 * SHADOW_PAD).round() as u32;
    assert_eq!((sh.width(), sh.height()), (60 + 2 * pad, 30 + 2 * pad));
    assert!(sh.get_pixel(0, 0).0[3] < 12 && sh.get_pixel(37, 22).0[3] > 80);
    // winzige Bilder
    let tiny = image::DynamicImage::new_rgba8(1, 1);
    for filter in FILTERS {
        apply(&tiny, &Fx { filter, shape: "ellipse", shadow: true, ..Fx::default() });
        apply(&tiny, &Fx { filter, shape: "ellipse", soft: 100.0, ..Fx::default() });
    }
}

#[test]
fn aspect_compress_save_and_remove() {
    let mut s = crate::engine::Session::new(crate::model::Map::new("Bild"));
    let r = s.map.root;
    s.map.nodes[r].image = Some(png(400, 100).into());
    s.execute("image.transform", json!({"aspect": "1:1"})).expect("Seitenverhältnis");
    let d = decode(s.map.nodes[r].image.as_deref().expect("Bild"));
    assert_eq!((d.width(), d.height()), (100, 100));
    assert!(s.execute("image.transform", json!({"aspect": "0:1"})).is_err());
    // Rauschen lässt sich als PNG kaum packen, als kleineres JPEG gut
    let noise = image::RgbImage::from_fn(600, 400, |x, y| image::Rgb([(x * 7 + y * 13) as u8, (x * y) as u8, (x ^ y) as u8]));
    let mut buf = std::io::Cursor::new(Vec::new());
    noise.write_to(&mut buf, image::ImageFormat::Png).expect("PNG");
    s.map.nodes[r].image = Some(crate::media::embed_bytes(&buf.into_inner()).expect("einbetten").into());
    let v = s.execute("image.compress", json!({"edge": 300})).expect("komprimieren");
    assert!(v["saved"].as_u64().is_some_and(|x| x > 0));
    assert_eq!(decode(s.map.nodes[r].image.as_deref().expect("Bild")).width(), 300);
    let dir = std::env::temp_dir().join(format!("mf-bild-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("Ordner");
    let f = dir.join("bild.png");
    std::fs::write(&f, b"vorher").expect("alt");
    // ohne overwrite bleibt die vorhandene Datei, das Bild bekommt einen freien Namen
    let v = s.execute("image.save", json!({"file": f.to_string_lossy()})).expect("speichern");
    let kept = std::fs::read(&f).expect("alt");
    let new = image::open(v["file"].as_str().expect("Name")).map(|i| i.width());
    s.execute("image.save", json!({"file": f.to_string_lossy(), "overwrite": true})).expect("ersetzen");
    let replaced = image::open(&f).map(|i| i.width());
    let bad = s.execute("image.save", json!({"file": dir.join("bild.txt").to_string_lossy()}));
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(kept, b"vorher");
    assert_eq!((new.ok(), replaced.ok()), (Some(300), Some(300)));
    assert!(bad.is_err());
    // Bild weg: auch sein Aussehen, damit das nächste Bild unverändert erscheint
    s.execute("image.adjust", json!({"color": "sepia"})).expect("Farbe");
    s.execute("image.alt", json!({"text": "Ein Muster"})).expect("Alternativtext");
    assert_eq!(alt(&s.map.nodes[r]), "Ein Muster");
    // der HTML-Export zeigt Bilder der Unterpunkte mit ihrem Aussehen und Alternativtext
    let c = s.map.add_child(r, "Unterpunkt");
    s.map.nodes[c].image = s.map.nodes[r].image.clone();
    s.execute("image.alt", json!({"id": c, "text": "Unten <1>"})).expect("Alternativtext");
    s.execute("image.adjust", json!({"id": c, "color": "gray"})).expect("Farbe");
    let html = crate::export::html(&s.map);
    assert!(html.contains("alt=\"Unten &lt;1&gt;\"") && html.contains("data:image/png"));
    s.execute("node.image", json!({"file": null})).expect("entfernen");
    assert!(s.map.nodes[r].prop(P_IMG_FX).is_none() && alt(&s.map.nodes[r]).is_empty());
}
