//! Speichern überschreibt keine Änderungen, die ein anderes Programm inzwischen gemacht hat.

use super::*;

fn folder(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mindfrei-disk-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn mains(p: &std::path::Path) -> Vec<String> {
    let m = Session::open(p).unwrap().map;
    m.nodes[m.root].children.iter().map(|&c| m.nodes[c].text.clone()).collect()
}

#[test]
fn two_sessions_do_not_overwrite_each_other() {
    let d = folder("zwei");
    let f = d.join("plan.mm");
    Session::default().save_to(f.clone()).unwrap();
    let (mut a, mut b) = (Session::open(&f).unwrap(), Session::open(&f).unwrap());
    a.execute("node.addMain", json!({"text": "von A"})).unwrap();
    b.execute("node.addMain", json!({"text": "von B"})).unwrap();
    a.execute("file.save", json!({})).unwrap();
    // die eigene Fassung bleibt bekannt: weiter speichern geht
    a.execute("node.addMain", json!({"text": "A2"})).unwrap();
    a.execute("file.save", json!({})).unwrap();
    assert!(b.execute("file.save", json!({})).unwrap_err().contains(CHANGED_ON_DISK));
    assert!(b.dirty);
    // auch nicht über „Speichern unter“ mit demselben Pfad in anderer Schreibweise
    let same = d.join(".").join("plan.mm");
    assert!(b.execute("file.saveAs", json!({"path": same.to_string_lossy()})).unwrap_err().contains(CHANGED_ON_DISK));
    assert_eq!(mains(&f), ["von A", "A2"]);
    b.execute("file.save", json!({"overwrite": true})).unwrap();
    assert_eq!(mains(&f), ["von B"]);
    assert!(a.execute("file.save", json!({})).unwrap_err().contains(CHANGED_ON_DISK));
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn save_as_asks_before_replacing_another_file() {
    let d = folder("anders");
    let (one, two) = (d.join("eins.mm"), d.join("zwei.mm"));
    Session::default().save_to(two.clone()).unwrap();
    let mut s = Session::default();
    s.execute("node.addMain", json!({"text": "neu"})).unwrap();
    s.execute("file.saveAs", json!({"path": one.to_string_lossy()})).unwrap();
    // ohne Endung ist dieselbe Datei gemeint
    let bare = d.join("zwei");
    assert!(s.execute("file.saveAs", json!({"path": bare.to_string_lossy()})).is_err());
    assert_eq!(s.path.as_deref(), Some(one.as_path()));
    assert!(mains(&two).is_empty());
    s.execute("file.saveAs", json!({"path": bare.to_string_lossy(), "overwrite": true})).unwrap();
    assert_eq!(mains(&two), ["neu"]);
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn protected_files_still_save() {
    let d = folder("schutz");
    let f = d.join("plan.mm");
    let mut s = Session { password: Some("geheim".into()), ..Default::default() };
    s.save_to(f.clone()).unwrap();
    // verschlüsselt sieht der Inhalt jedes Mal anders aus
    s.save_to(f.clone()).unwrap();
    let mut o = Session::open_with(&f, Some("geheim")).unwrap();
    o.save_to(f.clone()).unwrap();
    assert_eq!(s.save_to(f.clone()).unwrap_err(), CHANGED_ON_DISK);
    std::fs::remove_dir_all(d).unwrap();
}

/// Verschoben oder gelöscht: Am alten Ort entsteht keine zweite Fassung, solange es niemand verlangt.
#[test]
fn a_moved_file_does_not_come_back_by_itself() {
    let d = folder("verschoben");
    let (f, moved) = (d.join("plan.mm"), d.join("woanders.mm"));
    let mut s = Session::default();
    s.save_to(f.clone()).unwrap();
    std::fs::rename(&f, &moved).unwrap();
    s.execute("node.addMain", json!({"text": "neu"})).unwrap();
    assert!(s.execute("file.save", json!({})).unwrap_err().ends_with(GONE_FROM_DISK));
    assert!(!f.exists() && s.dirty && mains(&moved).is_empty());
    s.execute("file.save", json!({"overwrite": true})).unwrap();
    assert_eq!(mains(&f), ["neu"]);
    // danach ist die Datei wieder bekannt
    s.execute("file.save", json!({})).unwrap();
    // ein anderer Ort war nie bekannt und geht ohne Rückfrage
    std::fs::remove_file(&f).unwrap();
    s.execute("file.saveAs", json!({"path": d.join("neu.mm").to_string_lossy()})).unwrap();
    // fehlt der ganze Ordner (Laufwerk getrennt), nennt die Meldung den Ordner
    std::fs::remove_dir_all(&d).unwrap();
    assert!(s.execute("file.save", json!({})).unwrap_err().contains("ihren Ordner gibt es nicht"));
}

#[test]
fn an_imported_map_file_is_protected_too() {
    let d = folder("import");
    let f = d.join("plan.mm");
    Session::default().save_to(f.clone()).unwrap();
    let mut s = Session::default();
    s.execute("file.import", json!({"path": f.to_string_lossy()})).unwrap();
    s.save_to(f.clone()).unwrap();
    std::fs::write(&f, "<map><node TEXT=\"fremd\"/></map>").unwrap();
    assert_eq!(s.save_to(f.clone()).unwrap_err(), CHANGED_ON_DISK);
    std::fs::remove_dir_all(d).unwrap();
}

/// Speichern über eine Verknüpfung ändert die Datei dahinter, Zugriffsrechte bleiben.
#[cfg(unix)]
#[test]
fn saving_keeps_links_and_permissions() {
    use std::os::unix::fs::PermissionsExt;
    let d = folder("verknuepfung");
    std::fs::create_dir_all(d.join("echt")).unwrap();
    let (real, link) = (d.join("echt/plan.mm"), d.join("plan.mm"));
    Session::default().save_to(real.clone()).unwrap();
    std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o600)).unwrap();
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let mut s = Session::open(&link).unwrap();
    s.execute("node.addMain", json!({"text": "neu"})).unwrap();
    s.execute("file.save", json!({})).unwrap();
    assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
    assert_eq!(mains(&real), ["neu"]);
    assert_eq!(std::fs::metadata(&real).unwrap().permissions().mode() & 0o777, 0o600);
    std::fs::remove_dir_all(d).unwrap();
}

fn tiny_png(path: &std::path::Path) {
    image::RgbImage::from_pixel(4, 3, image::Rgb([200, 10, 10])).save(path).unwrap();
}

#[test]
fn pictures_and_links_survive_another_folder() {
    let d = folder("umzug");
    let (old, new) = (d.join("alt"), d.join("neu"));
    std::fs::create_dir_all(&old).unwrap();
    std::fs::create_dir_all(&new).unwrap();
    tiny_png(&old.join("bild.png"));
    for dir in [&old, &new] {
        std::fs::write(dir.join("beides.pdf"), "x").unwrap();
    }
    let text = r#"<map version="freeplane 1.9.13"><node TEXT="M"><node TEXT="a" LINK="beides.pdf"><hook NAME="ExternalObject" URI="bild.png"/></node><node TEXT="b" LINK="bild.png"/><node TEXT="c" LINK="beispiel.de"/></node></map>"#;
    std::fs::write(old.join("plan.mm"), text).unwrap();
    let mut s = Session::open(old.join("plan.mm")).unwrap();
    let ids = s.map.nodes[s.map.root].children.clone();
    s.execute("node.edit", json!({"id": ids[2], "newText": "c2"})).unwrap();
    s.execute("file.save", json!({})).unwrap();
    assert_eq!(s.map.nodes[ids[0]].image.as_deref(), Some("bild.png"), "im selben Ordner bleibt der kurze Pfad");
    // scheitert das Speichern, gelten die alten Pfade weiter
    assert!(s.save_to(d.join("fehlt/plan.mm")).is_err());
    assert_eq!(s.map.nodes[ids[0]].image.as_deref(), Some("bild.png"));
    s.save_to(new.join("plan.mm")).unwrap();
    let there = old.join("bild.png");
    let check = |s: &Session| {
        let n = |i: usize| &s.map.nodes[ids[i]];
        // unter Windows steht in der Datei `/` statt `\\`
        assert_eq!(n(0).image.as_deref().map(std::path::Path::new), Some(there.as_path()));
        assert_eq!(n(0).link.as_deref(), Some("beides.pdf"), "liegt auch im neuen Ordner");
        assert_eq!(n(1).link.as_deref().map(std::path::Path::new), Some(there.as_path()));
        assert_eq!(n(2).link.as_deref(), Some("beispiel.de"));
    };
    check(&s);
    check(&Session::open(new.join("plan.mm")).unwrap());
    s.execute("edit.undo", json!({})).unwrap();
    assert_eq!(s.map.nodes[ids[2]].text, "c");
    check(&s);
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn an_imported_file_finds_its_neighbours() {
    let d = folder("nachbarn");
    std::fs::write(d.join("plan.pdf"), "x").unwrap();
    std::fs::write(d.join("liste.md"), "# M\n- [Plan](plan.pdf)\n").unwrap();
    let mut s = Session::open(d.join("liste.md")).unwrap();
    let id = s.map.nodes[s.map.root].children[0];
    let r = s.execute("node.openLink", json!({"id": id})).unwrap();
    assert_eq!(r["exists"], true, "{r}");
    s.save_to(d.join("liste.mm")).unwrap();
    assert_eq!(s.map.nodes[id].link.as_deref(), Some("plan.pdf"));
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn documents_carry_linked_pictures() {
    let d = folder("bilder");
    tiny_png(&d.join("bild.png"));
    std::fs::write(d.join("plan.mm"), r#"<map version="freeplane 1.9.13"><node TEXT="M"><node TEXT="a"><hook NAME="ExternalObject" URI="bild.png"/></node><node TEXT="b"><hook NAME="ExternalObject" URI="weg.png"/></node></node></map>"#).unwrap();
    let mut s = Session::open(d.join("plan.mm")).unwrap();
    s.execute("file.export", json!({"path": d.join("o.html").display().to_string()})).unwrap();
    assert!(std::fs::read_to_string(d.join("o.html")).unwrap().contains("data:image/png"));
    for f in ["o.docx", "o.xmind"] {
        s.execute("file.export", json!({"path": d.join(f).display().to_string()})).unwrap();
        let zip = zip::ZipArchive::new(std::fs::File::open(d.join(f)).unwrap()).unwrap();
        assert!(zip.file_names().flatten().any(|n| n.ends_with(".png")), "{f}");
    }
    assert!(!s.dirty);
    std::fs::remove_dir_all(d).unwrap();
}

/// Der Mac setzt „ä“ in Dateinamen oft aus zwei Zeichen zusammen, die Cloud reicht sie so weiter.
#[test]
fn names_from_a_mac_are_ordinary_text() {
    let d = folder("mac-namen");
    for n in ["Pla\u{308}ne 10.txt", "pläne 2.txt", "Zeit.mm"] {
        std::fs::write(d.join(n), "x").unwrap();
    }
    let mut s = Session::new(Map::new("M"));
    s.execute("file.importFolder", json!({"path": d.join(""), "as": "branch"})).unwrap();
    let names: Vec<&str> = s.map.preorder().into_iter().map(|i| s.map.nodes[i].text.as_str()).filter(|t| t.contains('.')).collect();
    assert_eq!(names, ["pläne 2.txt", "Pläne 10.txt", "Zeit.mm"], "nach dem Wert der Zahl geordnet");
    assert_eq!(s.map.search("PLÄNE").len(), 2);
    let copy = d.join("Pla\u{308}ne (Konfliktkopie).mm");
    std::fs::write(&copy, "x").unwrap();
    let own = d.join("Pläne.mm");
    assert_eq!(crate::merge::siblings(&own), std::slice::from_ref(&copy));
    assert!(crate::merge::says_conflict(&own, &copy, None));
    let _ = std::fs::remove_dir_all(d);
}

/// Wie in Word: Führt Rückgängig oder Wiederholen zum gespeicherten Stand zurück, ist nichts mehr zu speichern.
#[test]
fn back_at_the_saved_state_nothing_is_unsaved() {
    let dir = std::env::temp_dir().join(format!("mindfrei-stand-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir(&dir).unwrap();
    let f = dir.join("plan.mm");
    let mut s = Session::new(Map::new("Plan"));
    let add = |s: &mut Session, t: &str| s.execute("node.addMain", json!({"text": t})).unwrap();
    add(&mut s, "eins");
    s.save_to(f.clone()).unwrap();
    for (id, dirty) in [("edit.undo", true), ("edit.redo", false)] {
        s.execute(id, json!({})).unwrap();
        assert_eq!(s.dirty, dirty, "{id}");
    }
    add(&mut s, "zwei");
    add(&mut s, "drei");
    s.execute("edit.undo", json!({})).unwrap();
    assert!(s.dirty);
    s.execute("edit.undo", json!({})).unwrap();
    assert!(!s.dirty);
    // auch nach dem Öffnen
    let mut s = Session::open(&f).unwrap();
    add(&mut s, "vier");
    s.execute("edit.undo", json!({})).unwrap();
    assert!(!s.dirty);
    // ein neues Kennwort steht noch nicht in der Datei
    add(&mut s, "fünf");
    s.execute("file.protect", json!({"password": "abc"})).unwrap();
    s.execute("edit.undo", json!({})).unwrap();
    assert!(s.dirty);
    // ohne Datei gibt es keinen gespeicherten Stand
    let mut s = Session::new(Map::new("Neu"));
    add(&mut s, "eins");
    s.execute("edit.undo", json!({})).unwrap();
    assert!(s.dirty);
    std::fs::remove_dir_all(dir).unwrap();
}
