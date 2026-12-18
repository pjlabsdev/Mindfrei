//! Abnahmetests zum Fehlerbericht vom 18.12.2026 (Export, Sicherungen, Sperre, Verlauf).

use super::*;
use std::path::{Path, PathBuf};

/// Wurzel mit Alpha (gesperrt) und Beta; die Wurzel ist ausgewählt.
fn locked_pair() -> (Session, usize, usize) {
    let mut m = Map::new("Root");
    let a = m.add_child(m.root, "Alpha");
    let b = m.add_child(m.root, "Beta");
    let mut s = Session::new(m);
    s.execute("node.lock", json!({"id": a, "locked": true})).unwrap();
    s.sel = s.map.root;
    (s, a, b)
}

/// Leerer Ordner nur für diesen Test; wird beim Verlassen gelöscht.
struct TempDir(PathBuf);

impl TempDir {
    fn new(id: &str) -> Self {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        let d = std::env::temp_dir().join(format!("mf-abnahme-{id}-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        TempDir(d)
    }
    fn join(&self, p: &str) -> PathBuf {
        self.0.join(p)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}

// ----- 01: Export auf die geöffnete Datei -----

#[test]
fn export_refuses_own_file_but_writes_elsewhere() {
    let d = TempDir::new("quelle");
    let p = d.join("Plan.mm");
    let mut s = Session::new(Map::new("Alpha"));
    s.save_to(p.clone()).unwrap();
    let old = std::fs::read(&p).unwrap();
    let undo = s.undo.len();
    // gleicher Pfad, relativ umständlich geschrieben
    let odd = d.0.join(".").join("Plan.mm");
    assert!(s.execute("file.export", json!({"format": "md", "path": odd})).is_err());
    #[cfg(unix)]
    {
        let link = d.join("Verknüpfung.md");
        std::os::unix::fs::symlink(&p, &link).unwrap();
        assert!(s.execute("file.export", json!({"format": "md", "path": link})).is_err());
    }
    // auch der Export eines Astes darf die Datei nicht treffen
    assert!(s.execute("file.exportBranch", json!({"id": s.map.root, "format": "md", "path": p})).is_err());
    assert_eq!(std::fs::read(&p).unwrap(), old);
    assert!(Session::open(&p).is_ok());
    assert_eq!(s.undo.len(), undo);
    let md = d.join("Plan.md");
    let r = s.execute("file.export", json!({"format": "md", "path": md})).unwrap();
    assert_eq!(r["path"], md.display().to_string());
    assert!(std::fs::read_to_string(&md).unwrap().contains("Alpha"));
    // eine vorhandene, ausdrücklich gewählte Datei ersetzt der Export weiterhin
    std::fs::write(&md, "alt").unwrap();
    s.execute("file.export", json!({"format": "md", "path": md})).unwrap();
    assert!(std::fs::read_to_string(&md).unwrap().contains("Alpha"));
}

// ----- 02 und 09: Stapelexport -----

#[test]
fn batch_export_keeps_duplicate_names_apart() {
    let d = TempDir::new("stapel");
    let mut files = vec![];
    for t in ["A", "B"] {
        std::fs::create_dir(d.join(t)).unwrap();
        let p = d.join(t).join("Plan.mm");
        Session::new(Map::new(t)).save_to(p.clone()).unwrap();
        files.push(p);
    }
    let out = d.join("out");
    std::fs::create_dir(&out).unwrap();
    // ein Ziel ist schon belegt
    std::fs::write(out.join("Plan.md"), "fremd").unwrap();
    let r = Session::default().execute("file.exportBatch", json!({"files": files, "format": "md", "dir": out})).unwrap();
    let written: Vec<&str> = r["written"].as_array().unwrap().iter().filter_map(|v| v.as_str()).collect();
    assert_eq!(written.len(), 2, "{r}");
    assert_ne!(written[0], written[1]);
    assert!(written.iter().all(|w| Path::new(w).is_file()));
    assert_eq!(r["exported"], 2);
    assert_eq!(std::fs::read_to_string(out.join("Plan.md")).unwrap(), "fremd");
    assert_eq!(names(&out), ["Plan (2).md", "Plan (3).md", "Plan.md"]);
    let a = std::fs::read_to_string(out.join("Plan (2).md")).unwrap();
    let b = std::fs::read_to_string(out.join("Plan (3).md")).unwrap();
    assert!(a.contains('A') && b.contains('B'));
}

#[test]
fn batch_export_never_writes_into_its_sources() {
    let d = TempDir::new("stapel-quelle");
    let p = d.join("Plan.mm");
    Session::new(Map::new("Alpha")).save_to(p.clone()).unwrap();
    let old = std::fs::read(&p).unwrap();
    let r = Session::default().execute("file.exportBatch", json!({"files": [p], "format": "mm", "dir": d.0})).unwrap();
    assert_eq!(std::fs::read(&p).unwrap(), old);
    assert_eq!(r["written"][0], d.join("Plan (2).mm").display().to_string());
}

// ----- 03: nummerierte Dateien -----

#[test]
fn numbered_targets_are_checked_before_writing() {
    let d = TempDir::new("nummer");
    let none = Default::default();
    std::fs::write(d.join("Plan-2.svg"), "vorher").unwrap();
    let base = d.join("Plan.svg");
    let parts = vec![b"eins".to_vec(), b"zwei".to_vec()];
    // Konflikt erst auf Seite zwei: nichts wird angelegt
    assert!(export::plan(&base, 2, &[], export::Overwrite::Chosen, &none).is_err());
    assert_eq!(names(&d.0), ["Plan-2.svg"]);
    // freie Namen statt Ersetzen
    let t = export::plan(&base, 2, &[], export::Overwrite::Rename, &none).unwrap();
    assert_eq!(t, [d.join("Plan (2)-1.svg"), d.join("Plan (2)-2.svg")]);
    // ausdrückliche Zustimmung ersetzt genau die genannten Dateien
    let t = export::plan(&base, 2, &[], export::Overwrite::All, &none).unwrap();
    assert_eq!(export::existing(&t), [d.join("Plan-2.svg")]);
    export::write(&t, &parts, export::Overwrite::All).unwrap();
    assert_eq!(std::fs::read(d.join("Plan-2.svg")).unwrap(), b"zwei");
}

#[test]
fn exclusive_write_leaves_late_files_alone_and_cleans_up() {
    let d = TempDir::new("spaet");
    let t = export::plan(&d.join("Plan.svg"), 2, &[], export::Overwrite::Chosen, &Default::default()).unwrap();
    // zwischen Planung und Schreiben entsteht Seite zwei
    std::fs::write(&t[1], "neu da").unwrap();
    assert!(export::write(&t, &[b"1".to_vec(), b"2".to_vec()], export::Overwrite::Chosen).is_err());
    assert_eq!(std::fs::read_to_string(&t[1]).unwrap(), "neu da");
    assert!(!t[0].exists(), "Seite eins wurde wieder entfernt");
}

// ----- 04: Sicherungen -----

#[test]
fn backups_in_the_same_second_all_survive() {
    let d = TempDir::new("sicherung");
    let p = d.join("Plan.mm");
    let mut made = Vec::new();
    for t in ["A", "B", "C"] {
        Session::new(Map::new(t)).save_to(p.clone()).unwrap();
        made.push(crate::more::backup_at(&p, 50, "2026-12-18_07-00-00").unwrap());
    }
    let list = crate::more::list_versions(&p);
    assert_eq!(list, ["2026-12-18_07-00-00-001.mm", "2026-12-18_07-00-00-002.mm", "2026-12-18_07-00-00-003.mm"]);
    let texts: Vec<String> = made.iter().map(|f| Session::open(f).unwrap().map.nodes[0].text.clone()).collect();
    assert_eq!(texts, ["A", "B", "C"]);
    // keep = 2: die beiden neuesten bleiben
    Session::new(Map::new("D")).save_to(p.clone()).unwrap();
    crate::more::backup_at(&p, 2, "2026-12-18_07-00-01").unwrap();
    assert_eq!(crate::more::list_versions(&p), ["2026-12-18_07-00-00-003.mm", "2026-12-18_07-00-01-001.mm"]);
}

// ----- 05: Zusammenführen -----

#[test]
fn merge_rejects_locked_target_without_trace() {
    let (mut s, a, b) = locked_pair();
    let (map, sel, undo) = (s.map.clone(), s.sel, s.undo.len());
    assert!(s.execute("node.merge", json!({"ids": [b, a]})).is_err());
    assert!(s.map == map && s.sel == sel && s.undo.len() == undo);
}

#[test]
fn merge_ignores_locked_selection_when_ids_are_free() {
    let mut m = Map::new("Root");
    let a = m.add_child(m.root, "A");
    let b = m.add_child(m.root, "B");
    let c = m.add_child(m.root, "Gesperrt");
    let mut s = Session::new(m);
    s.execute("node.lock", json!({"id": c, "locked": true})).unwrap();
    s.sel = c;
    s.execute("node.merge", json!({"ids": [a, b]})).unwrap();
    assert_eq!(s.map.nodes[a].text, "A\nB");
    assert!(!s.map.nodes[b].alive);
}

// ----- 08: Ersetzen -----

#[test]
fn replace_skips_locked_topics_in_text_and_notes() {
    for notes in [false, true] {
        let mut m = Map::new("Root");
        let a = m.add_child(m.root, "Alpha");
        let b = m.add_child(m.root, "Alpha frei");
        m.nodes[a].note = "Alpha Notiz".into();
        m.nodes[b].note = "Alpha Notiz".into();
        let mut s = Session::new(m);
        s.execute("node.lock", json!({"id": a, "locked": true})).unwrap();
        let start = s.map.clone();
        let r = s.execute("edit.replace", json!({"find": "Alpha", "replace": "Neu", "all": true, "notes": notes})).unwrap();
        assert_eq!(r["replaced"], if notes { 2 } else { 1 });
        assert_eq!(r["locked"], json!([a]));
        assert_eq!((s.map.nodes[a].text.as_str(), s.map.nodes[a].note.as_str()), ("Alpha", "Alpha Notiz"));
        assert_eq!(s.map.nodes[b].text, "Neu frei");
        assert_eq!(s.map.nodes[b].note, if notes { "Neu Notiz" } else { "Alpha Notiz" });
        s.execute("edit.undo", json!({})).unwrap();
        assert!(s.map == start);
    }
    // einzeln auf dem gesperrten Thema: klare Meldung, keine Änderung
    let (mut s, a, _) = locked_pair();
    s.sel = a;
    let e = s.execute("edit.replace", json!({"find": "Alpha", "replace": "X", "all": false})).unwrap_err();
    assert!(e.contains("gesperrt"), "{e}");
    assert!(s.undo.len() == 1 && s.map.nodes[a].text == "Alpha");
}

// ----- 10: Ordnerimport -----

#[test]
fn folder_import_as_new_document_has_no_history() {
    let d = TempDir::new("ordner");
    std::fs::write(d.join("eine.txt"), "x").unwrap();
    // gespeichert und ungespeichert
    for saved in [false, true] {
        let mut s = Session::new(Map::new("Alt"));
        s.execute("node.addChild", json!({"text": "A"})).unwrap();
        if saved {
            s.save_to(d.join("Alt.mm")).unwrap();
        }
        s.execute("file.importFolder", json!({"path": d.0, "as": "new"})).unwrap();
        assert!(s.undo.is_empty() && s.redo.is_empty(), "gespeichert={saved}");
        assert!(s.dirty && s.path.is_none());
        assert!(s.execute("edit.undo", json!({})).is_err() || s.map.nodes[s.map.root].text != "Alt");
    }
    // als Ast: genau ein Schritt
    let mut s = Session::new(Map::new("Alt"));
    let before = s.map.clone();
    s.execute("file.importFolder", json!({"path": d.0, "as": "branch"})).unwrap();
    assert_eq!(s.undo.len(), 1);
    s.execute("edit.undo", json!({})).unwrap();
    assert!(s.map == before);
}
