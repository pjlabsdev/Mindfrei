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
fn protected_and_deleted_files_still_save() {
    let d = folder("schutz");
    let f = d.join("plan.mm");
    let mut s = Session { password: Some("geheim".into()), ..Default::default() };
    s.save_to(f.clone()).unwrap();
    // verschlüsselt sieht der Inhalt jedes Mal anders aus
    s.save_to(f.clone()).unwrap();
    let mut o = Session::open_with(&f, Some("geheim")).unwrap();
    o.save_to(f.clone()).unwrap();
    assert_eq!(s.save_to(f.clone()).unwrap_err(), CHANGED_ON_DISK);
    std::fs::remove_file(&f).unwrap();
    s.save_to(f.clone()).unwrap();
    std::fs::remove_dir_all(d).unwrap();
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
