use super::*;

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mindfrei-designs-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn session() -> Session {
    let mut s = Session::new(Map::new("Quelle"));
    for (id, p) in [
        ("style.design", json!({"name": "Sternbild"})),
        ("style.palette", json!({"name": "Tiefsee"})),
        ("style.set", json!({"spacing": 1.4, "numbering": true})),
        ("style.paper", json!({"paper": "A3"})),
    ] {
        s.execute(id, p).unwrap();
    }
    s
}

/// Alles Sichtbare kommt auf dem anderen Rechner an; Papier und Nummerierung der Map dort bleiben.
#[test]
fn a_design_travels_as_a_file() {
    let dir = temp("reise");
    let mut a = session();
    let root = a.map.root;
    a.map.nodes[root].set_prop(P_BG_IMAGE, Some("data:image/png;base64,AAAA"));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("weiter");
    let out = a.execute("style.export", json!({"path": file.to_string_lossy(), "name": "Unser Stil"})).unwrap();
    let file = dir.join("weiter.mfdesign");
    assert_eq!(out["path"], file.display().to_string());

    let d = add(&dir.join("Designs"), read_file(&file).unwrap()).unwrap();
    assert_eq!(d.name, "Unser Stil");
    let mut b = Session::new(Map::new("Ziel"));
    b.execute("style.paper", json!({"paper": "A5"})).unwrap();
    let page = b.map.style.page.clone();
    d.apply(&mut b.map);
    let (x, y) = (&a.map.style, &b.map.style);
    assert_eq!((x.design, x.palette, &x.font, x.spacing, &x.texture, x.layout), (y.design, y.palette, &y.font, y.spacing, &y.texture, y.layout));
    assert_eq!(b.map.nodes[b.map.root].prop(P_BG_IMAGE), Some("data:image/png;base64,AAAA"));
    assert_eq!(b.map.style.page, page);
    assert!(!b.map.style.numbering);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_same_design_comes_only_once_and_nothing_is_replaced_silently() {
    let dir = temp("doppelt");
    let d = OwnDesign::of("Büro: 1/2", &session().map);
    assert_eq!(add(&dir, d.clone()).unwrap().name, "Büro: 1/2");
    assert_eq!(add(&dir, d.clone()).unwrap().name, "Büro: 1/2");
    assert_eq!(files(&dir).len(), 1);
    let other = OwnDesign { style: MapStyle::default(), ..d.clone() };
    assert_eq!(add(&dir, other.clone()).unwrap().name, "Büro: 1/2 (2)");
    assert_eq!(add(&dir, other.clone()).unwrap().name, "Büro: 1/2 (2)");
    // anderer Name, gleicher Dateiname
    add(&dir, OwnDesign { name: "Büro- 1-2".into(), ..d.clone() }).unwrap();
    assert_eq!(files(&dir).len(), 3);
    assert!(save(&dir, &other, false).is_err());
    save(&dir, &OwnDesign { name: "büro: 1/2".into(), ..other }, true).unwrap();
    assert_eq!(files(&dir).len(), 3);
    delete(&dir, "BÜRO: 1/2").unwrap();
    assert!(delete(&dir, "Büro: 1/2").is_err());
    assert_eq!(files(&dir).len(), 2);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn foreign_and_newer_files_are_refused_with_a_reason() {
    let good = OwnDesign::of("X", &session().map).to_json();
    assert!(OwnDesign::from_json(&good).is_ok());
    let with = |k: &str, v: Json| {
        let mut j = good.clone();
        j[k] = v;
        OwnDesign::from_json(&j)
    };
    assert!(with("format", json!("mindfrei-normblatt")).unwrap_err().contains("keine Designdatei"));
    assert!(with("version", json!(2)).unwrap_err().contains("neueren"));
    assert!(with("style", json!("layout=mindmap;design=64000")).unwrap_err().contains("neueren"));
    assert!(with("style", json!("layout=mindmap;palette=64000")).unwrap_err().contains("neueren"));
    assert!(with("style", json!("quatsch")).is_err() && with("style", json!(3)).is_err());
    assert!(with("name", json!(" \n ")).is_err());
    // ein Verweis auf eine Datei des anderen Rechners kommt nicht mit
    assert_eq!(with("image", json!("/home/x/bild.png")).unwrap().image, None);
    assert_eq!(with("image", json!("file:///home/x/bild.png")).unwrap().image, None);
    let dir = temp("fremd");
    std::fs::create_dir_all(&dir).unwrap();
    for bad in ["", "kein json", "[]", "{}"] {
        std::fs::write(dir.join("x.mfdesign"), bad).unwrap();
        assert!(read_file(&dir.join("x.mfdesign")).is_err(), "{bad}");
    }
    assert!(files(&dir).is_empty());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_missing_font_is_named() {
    let mut m = Map::new("M");
    m.style.font = Some("Gibt Es Nicht Sans".into());
    assert_eq!(OwnDesign::of("X", &m).missing_font(), Some("Gibt Es Nicht Sans"));
    m.style.font = Some("Lora".into());
    assert_eq!(OwnDesign::of("X", &m).missing_font(), None);
}
