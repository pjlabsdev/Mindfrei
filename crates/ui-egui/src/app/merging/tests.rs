use super::*;
use crate::engine::Session;
use crate::model::Map;

fn folder(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("mindfrei-gemeinsam-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn texts(m: &Map) -> Vec<String> {
    m.preorder().into_iter().map(|i| m.nodes[i].text.clone()).collect()
}

/// Jemand speichert dieselbe Datei: Beim eigenen Speichern steht „Zusammenführen“ bereit, und danach
/// steht beides in der Datei.
#[test]
fn saving_merges_what_someone_else_saved() {
    let d = folder("speichern");
    let f = d.join("plan.mm");
    let mut a = headless::app(Map::new("Plan"));
    a.author = "Ben".into();
    a.exec("node.addMain", json!({"text": "Budget"}));
    a.s.save_to(f.clone()).unwrap();
    let mut other = Session::open(&f).unwrap();
    other.author = "Anna".into();
    other.execute("node.edit", json!({"path": "0", "newText": "Budget A"})).unwrap();
    other.execute("node.addMain", json!({"text": "von Anna"})).unwrap();
    other.execute("file.save", json!({})).unwrap();
    a.exec("node.edit", json!({"path": "0", "newText": "Budget B"}));
    a.exec("node.addMain", json!({"text": "von Ben"}));
    assert!(!a.save(false) && a.disk_conflict && a.disk_merge);
    a.resolve_disk_conflict(Decision::Merge);
    assert!(!a.disk_conflict && !a.s.dirty, "{}", a.status);
    assert!(a.status.contains("1 neu") && a.status.contains("Überprüfen"), "{}", a.status);
    let saved = Session::open(&f).unwrap();
    assert_eq!(texts(&saved.map), ["Plan", "Budget B", "von Anna", "von Ben"]);
    let n = &saved.map.nodes[saved.resolve_path("0").unwrap()];
    assert_eq!((n.changes.len(), n.changes[0].old_text()), (1, Some("Budget A")));
    // beim Schließen: Speichern, Rückfrage, Zusammenführen, schließt
    other.execute("node.addMain", json!({"text": "später"})).unwrap();
    other.execute("file.save", json!({"merge": true})).unwrap();
    a.exec("node.addMain", json!({"text": "zuletzt"}));
    a.request(Pending::Close);
    a.resolve_confirmation(Decision::Accept);
    assert!(a.disk_merge && !a.allow_close);
    a.resolve_disk_conflict(Decision::Merge);
    assert!(a.allow_close && !a.s.dirty);
    assert_eq!(texts(&Session::open(&f).unwrap().map), ["Plan", "Budget B", "von Anna", "von Ben", "später", "zuletzt"]);
    std::fs::remove_dir_all(d).unwrap();
}

/// Eine ganz andere oder kaputte Datei lässt sich nicht zusammenführen: Dann bleibt es bei den
/// bisherigen Antworten.
#[test]
fn an_unrelated_file_is_not_offered() {
    let d = folder("fremd");
    let f = d.join("plan.mm");
    let mut a = headless::app(Map::new("Plan"));
    a.s.save_to(f.clone()).unwrap();
    for content in ["<map version=\"1\"><node TEXT=\"Fremd\"/></map>", "kaputt"] {
        std::fs::write(&f, content).unwrap();
        a.exec("node.addMain", json!({"text": "Neu"}));
        assert!(!a.save(false) && a.disk_conflict && !a.disk_merge, "{content}");
        a.resolve_disk_conflict(Decision::Cancel);
    }
    std::fs::remove_dir_all(d).unwrap();
}
