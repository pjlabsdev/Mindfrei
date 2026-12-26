//! Was eine Vorschau zeigt und welche Dateien keine bekommen.

use super::*;

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mindfrei-vorschau-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn a_preview_is_slim_and_follows_the_file() {
    let d = dir("folgen");
    let mut m = Map::new("Plan");
    for i in 0..20 {
        let a = m.add_child(m.root, &format!("Ast {i}"));
        for j in 0..20 {
            m.add_child(a, &format!("Punkt {j}"));
        }
    }
    let photo = image::DynamicImage::new_rgb8(900, 600);
    photo.save(d.join("foto.png")).unwrap();
    m.nodes[0].image = Some("foto.png".into());
    let mut s = Session::new(m);
    let (plan, secret, broken) = (d.join("Plan.mm"), d.join("Geheim.mm"), d.join("Kaputt.mm"));
    s.save_to(plan.clone()).unwrap();
    s.password = Some("geheim".into());
    s.save_to(secret.clone()).unwrap();
    std::fs::write(&broken, "<map><node").unwrap();

    let ctx = egui::Context::default();
    let files = [&plan, &secret, &broken, &d.join("weg.mm")].map(|p| p.display().to_string());
    let map = |f: &str| state().seen.get(f).and_then(|s| s.map.clone());
    files.iter().for_each(|f| refresh(f, &ctx));
    let first = map(&files[0]).expect("Vorschau");
    assert!(first.nodes[first.nodes[first.root].children[0]].folded, "420 Punkte sind zu viele für ein Bildchen");
    let (small, _) = mindfrei_core::media::data_uri_bytes(first.nodes[first.root].image.as_deref().expect("Foto")).unwrap();
    assert_eq!(image::load_from_memory(&small).unwrap().width(), PHOTO);
    assert!(files[1..].iter().all(|f| map(f).is_none()), "Kennwort, beschädigt, fehlt");

    refresh(&files[0], &ctx);
    assert!(Arc::ptr_eq(&first, &map(&files[0]).unwrap()), "unverändert wird nicht neu gelesen");
    Session::new(Map::new("Neuer Plan")).save_to(plan).unwrap();
    refresh(&files[0], &ctx);
    let now = map(&files[0]).unwrap();
    assert_eq!(now.nodes[now.root].text, "Neuer Plan");
    std::fs::remove_dir_all(d).unwrap();
}
