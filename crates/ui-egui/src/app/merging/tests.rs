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

/// Speichert jemand anders, kommt es von selbst herein, wird gezeigt und fragt nicht.
#[test]
fn what_others_save_comes_in_by_itself() {
    let d = folder("selbst");
    let f = d.join("plan.mm");
    let mut a = headless::app(Map::new("Plan"));
    a.exec("node.addMain", json!({"text": "Budget"}));
    a.s.save_to(f.clone()).unwrap();
    let mut eye = watch::TestEye::default();
    let ctx = egui::Context::default();
    let mut tick = |a: &mut Mindfrei| {
        a.watch_tick(&ctx);
        a.look_now(&mut eye);
        a.watch_tick(&ctx);
    };
    tick(&mut a);
    let mut other = Session::open(&f).unwrap();
    other.author = "Anna".into();
    other.execute("node.addMain", json!({"text": "von Anna"})).unwrap();
    other.execute("file.save", json!({})).unwrap();
    // mitten in einer Eingabe wartet es
    a.start_edit(a.s.map.root, false, None);
    tick(&mut a);
    assert_eq!(texts(&a.s.map), ["Plan", "Budget"]);
    a.commit_edit();
    tick(&mut a);
    assert_eq!(texts(&a.s.map), ["Plan", "Budget", "von Anna"]);
    assert_eq!(a.status, "Anna hat 1 Punkt geändert");
    assert!(!a.s.dirty && !a.disk_conflict);
    // beide arbeiten: AutoSpeichern fragt nicht, danach steht alles in der Datei
    other.execute("node.addMain", json!({"text": "noch einer"})).unwrap();
    other.execute("file.save", json!({})).unwrap();
    a.exec("node.addMain", json!({"text": "von mir"}));
    assert!(!a.save_auto() && !a.disk_conflict);
    tick(&mut a);
    assert!(a.s.dirty && a.save_auto(), "{}", a.status);
    assert_eq!(texts(&Session::open(&f).unwrap().map), ["Plan", "Budget", "von Anna", "noch einer", "von mir"]);
    std::fs::remove_dir_all(d).unwrap();
}

/// Eine Konfliktkopie wird angeboten, übernommen und weggeräumt; eine gewollte zweite Datei nicht.
#[test]
fn a_conflict_copy_is_offered() {
    let d = folder("Dropbox");
    let d = { let c = d.join("Dropbox"); std::fs::create_dir(&c).unwrap(); c };
    let f = d.join("plan.mm");
    let mut a = headless::app(Map::new("Plan"));
    a.s.save_to(f.clone()).unwrap();
    std::fs::copy(&f, d.join("plan 2.mm")).unwrap();
    let mut eye = watch::TestEye::default();
    let ctx = egui::Context::default();
    a.watch_tick(&ctx);
    a.look_now(&mut eye);
    let mut other = Session::open(&f).unwrap();
    other.execute("node.addMain", json!({"text": "Vom Laptop"})).unwrap();
    let copy = d.join("plan-LAPTOP.mm");
    other.save_to(copy.clone()).unwrap();
    let there = mindfrei_core::merge::Sign::put(&f, "Anna").unwrap();
    a.look_now(&mut eye);
    a.watch_tick(&ctx);
    assert_eq!(a.conflict_copies, std::slice::from_ref(&copy));
    assert_eq!(a.others_here().as_deref(), Some("Auch geöffnet: Anna"));
    a.conflict_copies.clear();
    a.merge_copy(&copy);
    assert!(!copy.exists() && !a.s.dirty, "{}", a.status);
    assert_eq!(texts(&Session::open(&f).unwrap().map), ["Plan", "Vom Laptop"]);
    // mit dem Fenster verschwindet das eigene Zeichen
    drop(there);
    let signs = || std::fs::read_dir(&d).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with('.')).count();
    assert_eq!(signs(), 1);
    drop(a);
    assert_eq!(signs(), 0);
    std::fs::remove_dir_all(d.parent().unwrap()).unwrap();
}
