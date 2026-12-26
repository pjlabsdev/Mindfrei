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
    let there = mindfrei_core::merge::Sign::put(&f, "Anna", "anderer Rechner").unwrap();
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

/// Eine Mindmap in einem Cloud-Ordner, die Ben offen hat, und Anna mit derselben Datei.
fn in_the_cloud(name: &str) -> (std::path::PathBuf, std::path::PathBuf, Mindfrei, Session) {
    let d = folder(name).join("Dropbox");
    std::fs::create_dir(&d).unwrap();
    let f = d.join("plan.mm");
    let mut a = headless::app(Map::new("Plan"));
    a.author = "Ben".into();
    a.exec("node.addMain", json!({"text": "Budget"}));
    a.s.save_to(f.clone()).unwrap();
    let mut anna = Session::open(&f).unwrap();
    anna.author = "Anna".into();
    (d, f, a, anna)
}

fn look(a: &mut Mindfrei, eye: &mut watch::TestEye) {
    let ctx = egui::Context::default();
    a.watch_tick(&ctx);
    a.look_now(eye);
    a.watch_tick(&ctx);
}

/// War die Mindmap zu, zeigt Mindfrei beim Öffnen, was andere inzwischen geändert haben. Eigenes nicht.
#[test]
fn opening_tells_what_others_did_meanwhile() {
    let (d, f, mut a, mut anna) = in_the_cloud("inzwischen");
    look(&mut a, &mut Default::default());
    a.exec("node.addMain", json!({"text": "zuletzt von mir"}));
    assert!(a.save(false));
    // das Fenster geht zu, ehe der Thread noch einmal nachsieht
    a.watch_tick(&egui::Context::default());
    drop(a);
    anna.merge_from_disk().unwrap();
    for t in ["Halle", "Stand"] {
        anna.execute("node.addMain", json!({"text": t})).unwrap();
    }
    anna.execute("file.save", json!({})).unwrap();
    let open = || {
        let mut a = headless::app(Map::new("leer"));
        a.author = "Ben".into();
        a.s = Session::open(&f).unwrap();
        look(&mut a, &mut Default::default());
        a
    };
    let mut a = open();
    let told: Vec<&str> = a.news.list.iter().flat_map(|s| &s.changes).map(|c| c.text.as_str()).collect();
    assert_eq!((told, a.news.unseen), (vec!["Halle", "Stand"], 2));
    assert_eq!(a.status, "Seit dem letzten Öffnen: 2 Änderungen");
    assert!(a.news.list[0].title.ends_with("von Anna"));
    look(&mut a, &mut Default::default());
    drop(a);
    assert!(open().news.list.is_empty(), "schon gesehen");
    // an einem anderen Rechner selbst gespeichert
    let mut own = Session::open(&f).unwrap();
    own.author = "Ben".into();
    own.execute("node.addMain", json!({"text": "unterwegs"})).unwrap();
    own.execute("file.save", json!({})).unwrap();
    assert!(open().news.list.is_empty());
    std::fs::remove_dir_all(d.parent().unwrap()).unwrap();
}

/// Mit AutoSpeichern kommt eine eindeutige Konfliktkopie ohne Rückfrage herein. Was schon übernommen ist,
/// räumt Mindfrei auf, und eine gewollte Kopie bleibt ohne neue Frage liegen.
#[test]
fn clear_conflict_copies_need_no_question() {
    let (d, f, mut a, mut anna) = in_the_cloud("ohne-frage");
    let mut eye = watch::TestEye::default();
    a.autosave = true;
    look(&mut a, &mut eye);
    anna.execute("node.addMain", json!({"text": "von Anna"})).unwrap();
    let copy = d.join("plan (Annas Konfliktkopie).mm");
    anna.save_to(copy.clone()).unwrap();
    let data = std::fs::read(&copy).unwrap();
    // mit ungesicherten Eingaben wartet es, bis AutoSpeichern gespeichert hat
    a.exec("node.addMain", json!({"text": "von mir"}));
    look(&mut a, &mut eye);
    assert!(copy.exists() && a.conflict_copies.is_empty());
    assert!(a.save_auto());
    look(&mut a, &mut eye);
    assert!(!copy.exists() && a.conflict_copies.is_empty() && !a.s.dirty, "{}", a.status);
    assert_eq!(texts(&Session::open(&f).unwrap().map), ["Plan", "Budget", "von Anna", "von mir"]);
    assert_eq!((a.news.unseen, a.news.list[0].title.starts_with("Anna, ")), (1, true));
    // dieselbe Kopie kommt vom Dienst noch einmal, darin steht nichts Neues
    std::fs::write(&copy, data).unwrap();
    look(&mut a, &mut eye);
    look(&mut a, &mut eye);
    assert!(!copy.exists() && a.news.unseen == 1);
    // ein Name, der nichts verrät: fragen, und nach „Kopie behalten“ nicht wieder
    anna.execute("node.addMain", json!({"text": "Variante"})).unwrap();
    let own = d.join("plan 2.mm");
    anna.save_to(own.clone()).unwrap();
    look(&mut a, &mut eye);
    assert_eq!(a.conflict_copies, std::slice::from_ref(&own));
    a.conflict_copies.clear();
    copies::keep(&own);
    a.sort_copies(vec![own.clone()]);
    assert!(a.conflict_copies.is_empty() && own.exists());
    std::fs::remove_dir_all(d.parent().unwrap()).unwrap();
}

/// Wer keinen Namen eingetragen hat, heißt bei sich „Ich“, bei den anderen aber nicht.
#[test]
fn nobody_else_is_called_me() {
    let (d, _, mut a, mut other) = in_the_cloud("ohne-namen");
    let mut eye = watch::TestEye::default();
    look(&mut a, &mut eye);
    for (name, told) in [("Me", "Jemand hat 1 Punkt geändert"), ("Anna", "Anna hat 1 Punkt geändert")] {
        other.author = name.into();
        other.execute("node.addMain", json!({"text": name})).unwrap();
        other.execute("file.save", json!({})).unwrap();
        look(&mut a, &mut eye);
        assert_eq!(a.status, told);
    }
    assert!(a.news.list[1].title.starts_with("Jemand, "));
    std::fs::remove_dir_all(d.parent().unwrap()).unwrap();
}
