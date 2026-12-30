use super::super::buttons::Probe;
use super::*;

/// Die Galerie zeigt die Designs aller Tests: Legt ein zweiter gerade eines an, rücken die Karten
/// unter dem Klick weg. Darum laufen diese Tests nacheinander.
static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Die Designs aller Tests liegen in einem Ordner: jeder Test nimmt eigene Namen und räumt auf.
fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mindfrei-ui-designs-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn has(name: &str) -> bool {
    designs::list().iter().any(|d| d.name == name)
}

fn drop_design(name: &str) {
    designs::delete(&designs::dir().unwrap(), name).unwrap();
}

#[test]
fn a_design_goes_out_and_comes_back_through_the_buttons() {
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = temp("knoepfe");
    let mut p = Probe::new(2);
    p.app.exec("style.design", json!({"name": "Buntglas"}));
    native::take_requests();
    native::answer(Some(vec![dir.join("Kirchenfenster.mfdesign")]), false);
    p.app.run("view.designExport");
    let file = dir.join("Kirchenfenster.mfdesign");
    assert!(file.is_file() && p.app.status.contains("exportiert"), "{}", p.app.status);
    p.app.exec("style.design", json!({"name": "Modern"}));

    native::answer(Some(vec![file.clone()]), false);
    p.app.run("view.designImport");
    let asked = native::take_requests();
    assert!(asked.iter().all(|r| r.filters == ["Mindfrei-Design: mfdesign"]) && asked.len() == 2);
    assert!(has("Kirchenfenster"));
    assert_eq!(p.app.s.map.style.design, Some(1003));
    p.app.run("edit.undo");
    assert_ne!(p.app.s.map.style.design, Some(1003), "ein Schritt zurück");

    // die Karte steht in der Galerie und wendet es an
    p.press("Alle Designs");
    for t in ["Design importieren …", "Aktuelles Design exportieren …"] {
        assert!(p.shows(t), "{t}");
    }
    p.press("Kirchenfenster");
    assert_eq!(p.app.s.map.style.design, Some(1003));
    native::answer(None, false);
    drop_design("Kirchenfenster");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn several_or_broken_files_leave_the_map_alone() {
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = temp("mehrere");
    let mut p = Probe::new(2);
    p.frames(vec![], 8);
    for (n, d) in [("Eins M", "Sternbild"), ("Zwei M", "Platine")] {
        p.app.exec("style.design", json!({"name": d}));
        p.app.exec("style.export", json!({"name": n, "path": dir.join(n).to_string_lossy()}));
    }
    let files = vec![dir.join("Eins M.mfdesign"), dir.join("Zwei M.mfdesign")];
    p.app.exec("style.design", json!({"name": "Modern"}));
    let before = p.app.s.map.clone();
    // neben die Themen gezogen
    p.app.take_files(files, None);
    assert!(has("Eins M") && has("Zwei M") && p.app.s.map == before);
    assert!(p.app.status.starts_with("2 Designs"), "{}", p.app.status);
    std::fs::write(dir.join("kaputt.mfdesign"), "{}").unwrap();
    p.app.import_designs(&[dir.join("kaputt.mfdesign")]);
    assert!(p.app.status.contains("keine Designdatei") && p.app.s.map == before, "{}", p.app.status);
    drop_design("Eins M");
    drop_design("Zwei M");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn designs_from_old_settings_become_files() {
    // legt den Ordner der Tests fest
    super::super::headless::app(Map::new("M"));
    let st = crate::model::MapStyle { spacing: 1.3, ..Default::default() }.encode();
    assert!(Mindfrei::move_designs(vec![("Von früher".into(), st.clone())]).is_empty());
    // noch einmal, etwa nach einem Absturz: nichts doppelt
    assert!(Mindfrei::move_designs(vec![("Von früher".into(), st)]).is_empty());
    let l = designs::list();
    let d: Vec<_> = l.iter().filter(|d| d.name.starts_with("Von früher")).collect();
    assert!(d.len() == 1 && d[0].style.spacing == 1.3);
    drop_design("Von früher");
}

#[test]
fn own_designs_travel_with_the_settings() {
    use super::super::{headless::app, settings_io::read};
    let file = temp("einstellungen").join("e.mfs");
    let mut a = app(Map::new("M"));
    let ctx = a.ctx.clone().unwrap();
    a.exec("style.save", json!({"name": "Im Gepäck"}));
    let mut v = a.settings_json();
    // nichts Übriges von anderen Tests mitnehmen
    (v["words"], v["sheetTemplates"], v["colors"]) = (json!([]), json!([]), json!([]));
    let own = |l: &serde_json::Value, name: &str| json!(l.as_array().unwrap().iter().filter(|d| d["name"] == name || d[0] == name).collect::<Vec<_>>());
    v["ownDesigns"] = own(&v["ownDesigns"], "Im Gepäck");
    v["settings"]["designs"] = own(&v["settings"]["designs"], "Im Gepäck");
    assert_eq!((v["ownDesigns"].as_array().unwrap().len(), v["settings"]["designs"].as_array().unwrap().len()), (1, 1));
    // eine Datei bis 0.7.2 kennt nur die zweite Stelle
    let mut old = v.clone();
    old.as_object_mut().unwrap().remove("ownDesigns");
    for v in [v, old] {
        drop_design("Im Gepäck");
        std::fs::write(&file, v.to_string()).unwrap();
        a.take_settings(&ctx, read(&file).unwrap());
        assert!(has("Im Gepäck"));
        assert!(a.current_settings().designs.is_empty());
    }
    drop_design("Im Gepäck");
}
