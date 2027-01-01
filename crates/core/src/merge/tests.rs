use super::*;
use crate::engine::Session;
use crate::track::Kind;
use serde_json::{json, Value};
use std::path::PathBuf;

pub(super) struct Dir(pub PathBuf);

impl Dir {
    pub fn new(name: &str) -> Self {
        let d = std::env::temp_dir().join(format!("mindfrei-fassungen-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Dir(d)
    }

    pub fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub(super) fn run(s: &mut Session, id: &str, p: Value) -> Value {
    s.execute(id, p.clone()).unwrap_or_else(|e| panic!("{id} {p}: {e}"))
}

pub(super) fn id(s: &Session, text: &str) -> NodeId {
    s.map.preorder().into_iter().find(|&i| s.map.nodes[i].text == text).unwrap_or_else(|| panic!("„{text}“ fehlt in {}", outline(&s.map)))
}

fn add(s: &mut Session, parent: &str, text: &str) {
    let p = id(s, parent);
    run(s, "node.addChild", json!({"id": p, "text": text}));
}

fn edit(s: &mut Session, at: &str, text: &str) {
    let i = id(s, at);
    run(s, "node.edit", json!({"id": i, "newText": text}));
}

fn delete(s: &mut Session, at: &str) {
    let i = id(s, at);
    run(s, "node.delete", json!({"id": i}));
}

fn attach(s: &mut Session, at: &str, parent: &str) {
    let (i, p) = (id(s, at), id(s, parent));
    run(s, "node.reparent", json!({"id": i, "parent": p}));
}

/// „Messe(Budget,Werbung(Flyer))“
pub(super) fn outline(m: &Map) -> String {
    fn go(m: &Map, i: NodeId) -> String {
        let kids: Vec<String> = m.nodes[i].children.iter().map(|&c| go(m, c)).collect();
        if kids.is_empty() { m.nodes[i].text.clone() } else { format!("{}({})", m.nodes[i].text, kids.join(",")) }
    }
    go(m, m.root)
}

/// Eltern und Kinder passen zusammen, keine Kennung fehlt oder steht doppelt.
pub(super) fn sound(m: &Map) {
    // neue Punkte bekommen ihre Kennung erst beim Speichern
    let mut m = m.clone();
    m.name_nodes();
    let mut uids = HashSet::new();
    for i in m.preorder() {
        assert!(m.nodes[i].alive, "tot im Baum: {}", m.nodes[i].text);
        assert!(uids.insert(m.nodes[i].uid.clone()) && !m.nodes[i].uid.is_empty(), "Kennung {:?}", m.nodes[i].uid);
        for &c in &m.nodes[i].children {
            assert_eq!(m.nodes[c].parent, Some(i));
        }
    }
    assert!(m.arrows.iter().all(|a| m.nodes[a.from].alive && m.nodes[a.to].alive));
}

/// Anna und Ben haben dieselbe Datei offen.
pub(super) fn pair(d: &Dir) -> (Session, Session) {
    let f = d.file("Messe.mm");
    let mut s = Session::new(Map::new("Messe"));
    for t in ["Budget", "Werbung", "Termin"] {
        add(&mut s, "Messe", t);
    }
    add(&mut s, "Werbung", "Flyer");
    add(&mut s, "Werbung", "Plakat");
    s.save_to(f.clone()).unwrap();
    let (mut a, mut b) = (Session::open(&f).unwrap(), Session::open(&f).unwrap());
    (a.author, b.author) = ("Anna".into(), "Ben".into());
    (a, b)
}

pub(super) fn save(s: &mut Session) {
    s.save_to(s.path.clone().unwrap()).unwrap();
}

/// Anna speichert zuerst, Ben führt zusammen und speichert, Anna übernimmt das.
fn round(a: &mut Session, b: &mut Session) -> Report {
    save(a);
    assert!(b.save_to(b.path.clone().unwrap()).is_err(), "fremde Änderung übersehen");
    let r = b.merge_from_disk().unwrap();
    sound(&b.map);
    save(b);
    a.merge_from_disk().unwrap();
    sound(&a.map);
    assert!(!a.dirty, "nur übernommen, nichts zu speichern");
    assert_eq!(pages(a), pages(b));
    r
}

#[test]
fn both_sides_arrive() {
    let d = Dir::new("beide");
    let (mut a, mut b) = pair(&d);
    edit(&mut a, "Budget", "Budget 12.000 €");
    add(&mut a, "Messe", "Catering");
    delete(&mut b, "Flyer");
    edit(&mut b, "Termin", "Termin 14. März");
    let r = round(&mut a, &mut b);
    assert_eq!(outline(&a.map), "Messe(Budget 12.000 €,Werbung(Plakat),Termin 14. März,Catering)");
    assert_eq!((r.changed, r.added, r.removed, r.conflicts, r.kept), (1, 1, 0, 0, 0));
    assert!(!a.map.has_changes());
}

#[test]
fn different_fields_of_one_node() {
    let d = Dir::new("felder");
    let (mut a, mut b) = pair(&d);
    let (i, j) = (id(&a, "Budget"), id(&b, "Budget"));
    run(&mut a, "node.set", json!({"id": i, "note": "mit Reserve"}));
    run(&mut a, "node.set", json!({"id": i, "bold": true}));
    edit(&mut b, "Budget", "Kosten");
    round(&mut a, &mut b);
    for s in [&a, &b] {
        let n = &s.map.nodes[id(s, "Kosten")];
        assert_eq!(n.note, "mit Reserve");
        assert!(!n.changes.iter().any(|c| c.kind == Kind::Text));
    }
    assert_eq!(j, id(&b, "Kosten"), "eigene Nummern bleiben");
}

/// Beide ändern denselben Text: Die neuere Fassung gilt, die andere lässt sich zurückholen.
#[test]
fn the_same_text_keeps_both() {
    let d = Dir::new("text");
    let (mut a, mut b) = pair(&d);
    edit(&mut a, "Budget", "Budget 12.000");
    edit(&mut b, "Budget", "Budget 15.000");
    let r = round(&mut a, &mut b);
    assert_eq!(r.conflicts, 1);
    for s in [&mut a, &mut b] {
        let i = id(s, "Budget 15.000");
        let c = &s.map.nodes[i].changes;
        assert_eq!((c.len(), c[0].old_text(), c[0].author.as_str()), (1, Some("Budget 12.000"), "Ben"));
        run(s, "track.reject", json!({"id": i, "index": 0}));
        id(s, "Budget 12.000");
    }
}

#[test]
fn work_in_a_deleted_branch_keeps_it() {
    let d = Dir::new("ast");
    let (mut a, mut b) = pair(&d);
    delete(&mut a, "Werbung");
    add(&mut b, "Flyer", "Auflage");
    let r = round(&mut a, &mut b);
    assert_eq!(r.kept, 1);
    assert_eq!(outline(&a.map), "Messe(Budget,Werbung(Flyer(Auflage),Plakat),Termin)");
    // unberührt gelöscht bleibt gelöscht, auch wenn die andere Seite daneben arbeitet
    delete(&mut a, "Werbung");
    edit(&mut b, "Termin", "Mai");
    round(&mut a, &mut b);
    assert_eq!(outline(&a.map), "Messe(Budget,Mai)");
}

/// Aus einem Ast herausgeschoben und den Ast gelöscht: Der Punkt bleibt am neuen Ort.
#[test]
fn moved_out_survives() {
    let d = Dir::new("hinaus");
    let (mut a, mut b) = pair(&d);
    attach(&mut a, "Flyer", "Budget");
    delete(&mut a, "Werbung");
    edit(&mut b, "Termin", "Mai");
    round(&mut a, &mut b);
    assert_eq!(outline(&b.map), "Messe(Budget(Flyer),Mai)");
}

#[test]
fn branches_moved_into_each_other() {
    let d = Dir::new("kreis");
    let (mut a, mut b) = pair(&d);
    attach(&mut a, "Budget", "Termin");
    attach(&mut b, "Termin", "Budget");
    let r = round(&mut a, &mut b);
    assert_eq!(r.unmoved, 1);
    // Ben hat später gespeichert: Sein Verschieben entfällt
    assert_eq!(outline(&a.map), "Messe(Werbung(Flyer,Plakat),Termin(Budget))");
}

#[test]
fn inserted_at_the_same_spot() {
    let d = Dir::new("ort");
    let (mut a, mut b) = pair(&d);
    add(&mut a, "Werbung", "Radio");
    add(&mut a, "Werbung", "Kino");
    add(&mut b, "Werbung", "Anzeige");
    round(&mut a, &mut b);
    assert_eq!(outline(&a.map), "Messe(Budget,Werbung(Flyer,Plakat,Radio,Kino,Anzeige),Termin)");
}

#[test]
fn comments_relations_style_pages() {
    let d = Dir::new("rest");
    let (mut a, mut b) = pair(&d);
    let i = id(&a, "Budget");
    let comment = |s: &mut Session, t: &str, by: &str, date: &str| run(s, "node.comment", json!({"id": i, "text": t, "author": by, "date": date}));
    comment(&mut a, "Stimmt das?", "Anna", "2026-01-01 10:00");
    round(&mut a, &mut { b.clone() });
    b = Session::open(a.path.clone().unwrap()).unwrap();
    // Ben antwortet, Anna löst auf und schreibt noch etwas
    let j = id(&b, "Budget");
    run(&mut b, "node.comment", json!({"id": j, "text": "Ja", "author": "Ben", "date": "2026-01-01 11:00", "replyTo": 0}));
    run(&mut a, "node.commentResolve", json!({"id": i, "index": 0, "resolved": true}));
    comment(&mut a, "Neu", "Anna", "2026-01-01 12:00");
    let (from, to) = (id(&a, "Budget"), id(&a, "Termin"));
    run(&mut a, "arrow.add", json!({"from": from, "to": to, "label": "bis"}));
    run(&mut b, "page.add", json!({"title": "Zwei"}));
    run(&mut b, "page.switch", json!({"index": 1}));
    // Ben sieht gerade die zweite Seite und bleibt dort
    save(&mut a);
    b.merge_from_disk().unwrap();
    assert_eq!(outline(&b.map), "Zwei");
    run(&mut b, "page.switch", json!({"index": 0}));
    save(&mut b);
    a.merge_from_disk().unwrap();
    sound(&a.map);
    assert_eq!(outline(&a.map), outline(&b.map));
    for s in [&a, &b] {
        let i = id(s, "Budget");
        let list: Vec<(String, bool)> = s.map.nodes[i].comments().into_iter().map(|c| (c.text, c.reply)).collect();
        assert_eq!(list, [("Stimmt das?".into(), false), ("Ja".into(), true), ("Neu".into(), false)]);
        assert!(s.map.nodes[i].comments()[0].resolved);
        assert_eq!(s.map.arrows.len(), 1);
        assert_eq!(s.map.page_titles().len(), 2);
    }
}

/// Eine gelöschte Unterhaltung, auf die inzwischen jemand geantwortet hat, bleibt.
#[test]
fn a_reply_keeps_its_thread() {
    let d = Dir::new("antwort");
    let (mut a, _) = pair(&d);
    let i = id(&a, "Budget");
    for (t, at) in [("Eins", "10:00"), ("Zwei", "10:01")] {
        run(&mut a, "node.comment", json!({"id": i, "text": t, "author": "Anna", "date": format!("2026-01-01 {at}")}));
    }
    save(&mut a);
    let mut b = Session::open(a.path.clone().unwrap()).unwrap();
    run(&mut b, "node.comment", json!({"id": id(&a, "Budget"), "text": "Ja", "author": "Ben", "date": "2026-01-01 11:00", "replyTo": 0}));
    run(&mut a, "node.commentRemove", json!({"id": i, "index": 0}));
    round(&mut a, &mut b);
    let list: Vec<(String, bool)> = a.map.nodes[i].comments().into_iter().map(|c| (c.text, c.reply)).collect();
    assert_eq!(list, [("Eins".into(), false), ("Ja".into(), true), ("Zwei".into(), false)]);
}

/// Rückgängig nach dem Zusammenführen nimmt nur eigene Schritte zurück, Wiederholen bringt sie wieder.
#[test]
fn undo_leaves_the_others_work() {
    let d = Dir::new("zurueck");
    let (mut a, mut b) = pair(&d);
    add(&mut b, "Messe", "Bens Punkt");
    edit(&mut b, "Budget", "Kosten");
    add(&mut a, "Messe", "Annas Punkt");
    edit(&mut a, "Termin", "Mai");
    save(&mut a);
    b.merge_from_disk().unwrap();
    let all = "Messe(Kosten,Werbung(Flyer,Plakat),Mai,Annas Punkt,Bens Punkt)";
    assert_eq!(outline(&b.map), all);
    add(&mut b, "Messe", "Später");
    run(&mut b, "edit.undo", json!({}));
    assert_eq!(outline(&b.map), all);
    run(&mut b, "edit.undo", json!({}));
    assert_eq!(outline(&b.map), all.replace("Kosten", "Budget"));
    run(&mut b, "edit.undo", json!({}));
    assert_eq!(outline(&b.map), "Messe(Budget,Werbung(Flyer,Plakat),Mai,Annas Punkt)");
    sound(&b.map);
    run(&mut b, "edit.redo", json!({"steps": 3}));
    assert_eq!(outline(&b.map), all.replace("Bens Punkt", "Bens Punkt,Später"));
    sound(&b.map);
    // auch nach dem Speichern bleibt es derselbe Punkt
    save(&mut b);
    a.merge_from_disk().unwrap();
    assert_eq!(outline(&a.map), outline(&b.map));
}

/// Ein zurückgenommener eigener Schritt an den Seiten ließ still verschwinden, was andere dort schrieben.
#[test]
fn undoing_a_page_keeps_the_others_work_on_it() {
    let d = Dir::new("seite-zurueck");
    let f = d.0.join("plan.mm");
    let mut a = Session::new(Map::new("Plan"));
    a.execute("page.add", json!({"title": "Zwei"})).unwrap();
    a.save_to(f.clone()).unwrap();
    let mut b = Session::open(&f).unwrap();
    for page in 0..2 {
        b.execute("page.switch", json!({"index": page})).unwrap();
        b.execute("node.addMain", json!({"text": format!("von B {page}")})).unwrap();
    }
    b.execute("file.save", json!({})).unwrap();
    a.take_over(&std::fs::read(&f).unwrap()).unwrap();
    let all = |m: &Map| (0..m.page_count()).filter_map(|i| m.page(i)).map(|p| p.preorder().iter().map(|&i| p.nodes[i].text.clone()).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>();
    assert_eq!(all(&a.map), ["Plan von B 0", "Zwei von B 1"]);
    a.execute("edit.undo", json!({})).unwrap();
    assert_eq!(all(&a.map), ["Plan von B 0", "Zwei von B 1"]);
}

/// Dasselbe, wenn davor noch das zentrale Thema anders hieß: Die Seite davor heißt dann nur noch gleich.
#[test]
fn undoing_a_renamed_topic_keeps_the_others_page() {
    let d = Dir::new("thema-zurueck");
    let f = d.0.join("plan.mm");
    let mut a = Session::new(Map::new("Plan"));
    a.execute("node.edit", json!({"id": a.map.root, "newText": "Plan neu"})).unwrap();
    a.execute("page.add", json!({"title": "Zwei"})).unwrap();
    a.save_to(f.clone()).unwrap();
    let mut b = Session::open(&f).unwrap();
    b.execute("page.switch", json!({"index": 1})).unwrap();
    b.execute("node.addMain", json!({"text": "von B"})).unwrap();
    b.execute("file.save", json!({})).unwrap();
    a.take_over(&std::fs::read(&f).unwrap()).unwrap();
    while !a.undo.is_empty() {
        a.execute("edit.undo", json!({})).unwrap();
        assert!((0..a.map.page_count()).filter_map(|i| a.map.page(i)).any(|p| p.preorder().iter().any(|&i| p.nodes[i].text == "von B")), "{} Schritte übrig", a.undo.len());
    }
    assert_eq!(a.map.page(0).unwrap().nodes[a.map.root].text, "Plan");
}

/// Titel und Inhalt jeder Seite.
fn pages(s: &Session) -> Vec<String> {
    let page = |(i, t): (usize, String)| s.map.page(i).map(|p| format!("{t}: {}", outline(p)));
    s.map.page_titles().into_iter().enumerate().filter_map(page).collect()
}

/// Eine kopierte Seite ist eine eigene, auch in Dateien, in denen sie noch dieselbe Kennung trägt wie ihre
/// Vorlage.
#[test]
fn a_copied_page_is_a_page_of_its_own() {
    copied_page("seite-kopiert", false);
    copied_page("seite-kopiert-alt", true);
}

fn copied_page(name: &str, old_file: bool) {
    let d = Dir::new(name);
    let (mut a, mut b) = pair(&d);
    run(&mut a, "page.add", json!({"copy": true, "title": "Kopie"}));
    if old_file {
        a.map.nodes[a.map.root].uid = a.map.page(0).unwrap().nodes[0].uid.clone();
    }
    edit(&mut a, "Budget", "Budget der Kopie");
    add(&mut b, "Termin", "Mai");
    round(&mut a, &mut b);
    assert_eq!(a.map.page_titles(), ["Seite 1", "Kopie"]);
    let (first, copy) = (outline(a.map.page(0).unwrap()), outline(a.map.page(1).unwrap()));
    assert!(first.contains("Mai") && !first.contains("der Kopie"), "{first}");
    assert!(copy.contains("Budget der Kopie") && !copy.contains("Mai"), "{copy}");

    // beide arbeiten auf der Kopie, einer nennt sie um, und jeder sieht weiter seine Seite
    run(&mut b, "page.switch", json!({"index": 1}));
    add(&mut b, "Termin", "Juni");
    add(&mut a, "Werbung", "Radio");
    run(&mut a, "page.rename", json!({"title": "Messe 2"}));
    round(&mut a, &mut b);
    assert_eq!((a.map.page_index, b.map.page_index), (1, 1));
    assert_eq!(a.map.page_titles(), ["Seite 1", "Messe 2"]);
    assert_eq!(outline(a.map.page(0).unwrap()), first);
    let copy = outline(&a.map);
    assert!(copy.contains("Juni") && copy.contains("Radio"), "{copy}");

    // die Vorlage geht, die Kopie bleibt
    run(&mut a, "page.delete", json!({"index": 0}));
    add(&mut b, "Termin", "Juli");
    round(&mut a, &mut b);
    assert_eq!(a.map.page_titles(), ["Messe 2"]);
    assert!(outline(&a.map).contains("Juli"));
}

/// Beide speichern, bevor die Cloud abgeglichen hat. Der eine findet eine Konfliktkopie, der andere die
/// fremde Datei an seiner Stelle: Beide kommen zum selben Ergebnis, und danach ist Ruhe.
#[test]
fn conflict_copies_converge() {
    let d = Dir::new("kopie");
    let (mut a, mut b) = pair(&d);
    let copy = d.file("Messe-Laptop.mm");
    b.path = Some(copy.clone());
    b.disk = None;
    edit(&mut a, "Budget", "Budget A");
    edit(&mut b, "Budget", "Budget B");
    add(&mut a, "Werbung", "Radio");
    add(&mut b, "Werbung", "Kino");
    delete(&mut a, "Plakat");
    save(&mut a);
    save(&mut b);
    let main = a.path.clone().unwrap();
    a.merge_file(&copy).unwrap();
    b.merge_file(&main).unwrap();
    assert_eq!(outline(&a.map), outline(&b.map));
    assert_eq!(a.map.changes().len(), 1);
    let strip = |s: &Session| s.map.preorder().into_iter().map(|i| s.map.nodes[i].changes.clone()).collect::<Vec<_>>();
    assert_eq!(strip(&a), strip(&b));
    save(&mut a);
    save(&mut b);
    assert!(a.merge_file(&copy).unwrap().is_empty() && !a.dirty);
    assert_eq!(b.merge_file(&main).unwrap(), Report::default());
}

/// Die eigene gespeicherte Fassung wurde von der Cloud ersetzt: Sie ist kein gemeinsamer Stand, sonst
/// gälte die eigene Arbeit als von der anderen Seite gelöscht.
#[test]
fn the_cloud_replaced_my_file() {
    let d = Dir::new("ersetzt");
    let (mut a, mut b) = pair(&d);
    b.path = Some(d.file("woanders.mm"));
    b.disk = None;
    add(&mut a, "Messe", "Annas Punkt");
    add(&mut b, "Messe", "Bens Punkt");
    save(&mut a);
    save(&mut b);
    std::fs::copy(b.path.as_ref().unwrap(), a.path.as_ref().unwrap()).unwrap();
    a.merge_from_disk().unwrap();
    assert!(a.dirty);
    id(&a, "Annas Punkt");
    id(&a, "Bens Punkt");
}

/// Eine Fassung ohne Herkunft, etwa aus Freeplane oder einer älteren Version: Nichts fällt weg.
#[test]
fn without_a_common_state_nothing_is_lost() {
    let d = Dir::new("ohne");
    let (mut a, _) = pair(&d);
    let f = a.path.clone().unwrap();
    let text = std::fs::read_to_string(&f).unwrap();
    let line = text.lines().find(|l| l.contains("Mindfrei-Fassung")).unwrap();
    let other = text.replace(line, "").replace("Budget", "Kosten").replace("TEXT=\"Plakat\"", "TEXT=\"Plakat\" MINDFREI_X=\"1\"");
    std::fs::write(&f, other).unwrap();
    add(&mut a, "Messe", "Neu");
    delete(&mut a, "Flyer");
    let r = a.merge_from_disk().unwrap();
    assert_eq!(outline(&a.map), "Messe(Budget,Werbung(Flyer,Plakat),Termin,Neu)");
    assert_eq!(r.conflicts, 1);
    // eine ganz andere Mindmap wird nicht hineingemischt
    std::fs::write(&f, "<map version=\"1\"><node TEXT=\"Fremd\"/></map>").unwrap();
    let before = a.map.clone();
    assert_eq!(a.merge_from_disk().unwrap_err(), UNRELATED);
    assert_eq!(a.map, before);
}

/// Eine alte Datei ohne Kennungen: Wer sie öffnet, vergibt überall dieselben.
#[test]
fn old_files_get_the_same_ids_everywhere() {
    let d = Dir::new("alt");
    let f = d.file("alt.mm");
    std::fs::write(&f, "<map version=\"1.0\"><node TEXT=\"Alt\"><node TEXT=\"A\"/><node TEXT=\"A\"/><node TEXT=\"B\" ID=\"x\"/><node TEXT=\"C\" ID=\"x\"/></node></map>").unwrap();
    let (mut a, mut b) = (Session::open(&f).unwrap(), Session::open(&f).unwrap());
    sound(&a.map);
    assert_eq!(a.map, b.map);
    edit(&mut a, "B", "B2");
    edit(&mut b, "C", "C2");
    round(&mut a, &mut b);
    assert_eq!(outline(&a.map), "Alt(A,A,B2,C2)");
}

#[test]
fn saving_without_a_change_keeps_the_file() {
    let d = Dir::new("gleich");
    let (mut a, _) = pair(&d);
    let f = a.path.clone().unwrap();
    let before = std::fs::read(&f).unwrap();
    save(&mut a);
    assert_eq!(std::fs::read(&f).unwrap(), before);
    a.author = "Anna -- <b> & Söhne-->".into();
    add(&mut a, "Messe", "Neu");
    save(&mut a);
    let s = Session::open(&f).unwrap();
    assert_eq!(s.line.author(), "Anna -- <b> & Söhne-->");
}

/// Gespeichert und danach rückgängig gemacht: Es bleibt derselbe Punkt, auch für die anderen.
#[test]
fn undo_past_saving_keeps_the_ids() {
    let d = Dir::new("kennung");
    let (mut a, mut b) = pair(&d);
    add(&mut a, "Messe", "Neu");
    edit(&mut a, "Neu", "Neuer");
    save(&mut a);
    let i = id(&a, "Neuer");
    let uid = a.map.nodes[i].uid.clone();
    b.merge_from_disk().unwrap();
    run(&mut a, "edit.undo", json!({}));
    assert_eq!(a.map.nodes[i].uid, uid);
    save(&mut a);
    b.merge_from_disk().unwrap();
    assert_eq!(outline(&b.map), "Messe(Budget,Werbung(Flyer,Plakat),Termin,Neu)");
}

/// Per Befehl: speichern und dabei zusammenführen, und eine Konfliktkopie übernehmen.
#[test]
fn by_command() {
    let d = Dir::new("befehl");
    let (mut a, mut b) = pair(&d);
    edit(&mut a, "Budget", "Kosten");
    save(&mut a);
    add(&mut b, "Messe", "Neu");
    assert!(b.execute("file.save", json!({})).unwrap_err().contains("merge"));
    let r = run(&mut b, "file.save", json!({"merge": true}));
    assert_eq!((&r["merged"]["changed"], b.dirty), (&json!(1), false));
    let copy = d.file("Messe-Laptop.mm");
    std::fs::copy(b.path.as_ref().unwrap(), &copy).unwrap();
    let r = run(&mut a, "file.mergeVersions", json!({"path": copy.to_string_lossy()}));
    assert_eq!(r["added"], 1);
    assert_eq!(outline(&a.map), outline(&b.map));
    assert!(Session::new(Map::new("x")).execute("file.mergeVersions", json!({})).is_err());
}

#[test]
fn protected_files_merge_too() {
    let d = Dir::new("kennwort");
    let (mut a, _) = pair(&d);
    run(&mut a, "file.protect", json!({"password": "geheim"}));
    save(&mut a);
    let mut b = Session::open_with(a.path.clone().unwrap(), Some("geheim")).unwrap();
    edit(&mut a, "Budget", "Kosten");
    edit(&mut b, "Termin", "Mai");
    round(&mut a, &mut b);
    assert_eq!(outline(&a.map), "Messe(Kosten,Werbung(Flyer,Plakat),Mai)");
}

/// Zufällige Bearbeitungen auf beiden Seiten: Das Ergebnis ist immer ein heiler Baum, auf beiden
/// Rechnern derselbe, und nichts Neues geht verloren.
#[test]
fn random_edits_converge() {
    for seed in 0..60u64 {
        let d = Dir::new(&format!("zufall{seed}"));
        let (mut a, mut b) = pair(&d);
        let copy = d.file("Kopie.mm");
        (b.path, b.disk) = (Some(copy.clone()), None);
        let main = a.path.clone().unwrap();
        let mut n = seed;
        let mut pick = |max: usize| {
            n = n.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (n >> 33) as usize % max
        };
        for turn in 0..4 {
            let mut fresh = Vec::new();
            for (who, s) in [("a", &mut a), ("b", &mut b)] {
                for step in 0..6 {
                    let all = s.map.preorder();
                    let at = all[pick(all.len())];
                    let to = all[pick(all.len())];
                    let t = format!("{who}{turn}{step}");
                    let _ = match pick(8) {
                        0 | 1 => {
                            fresh.push(t.clone());
                            s.execute("node.addChild", json!({"id": at, "text": t}))
                        }
                        2 => s.execute("node.set", json!({"id": at, "note": t})),
                        3 => s.execute("node.reparent", json!({"id": at, "parent": to})),
                        4 if all.len() > 5 && !s.map.nodes[at].text.starts_with(who) => s.execute("node.delete", json!({"id": at})),
                        5 => s.execute("arrow.add", json!({"from": at, "to": to})),
                        6 => s.execute("node.moveUp", json!({"id": at})),
                        _ => s.execute("edit.undo", json!({})),
                    };
                }
                let there: HashSet<String> = s.map.preorder().into_iter().map(|i| s.map.nodes[i].text.clone()).collect();
                fresh.retain(|t| !t.starts_with(who) || there.contains(t));
                save(s);
            }
            a.merge_file(&copy).unwrap();
            b.merge_file(&main).unwrap();
            for s in [&a, &b] {
                sound(&s.map);
                for t in &fresh {
                    id(s, t);
                }
            }
            assert_eq!(outline(&a.map), outline(&b.map), "Startwert {seed}, Runde {turn}");
            let notes = |s: &Session| s.map.preorder().into_iter().map(|i| s.map.nodes[i].note.clone()).collect::<Vec<_>>();
            assert_eq!(notes(&a), notes(&b), "Startwert {seed}, Runde {turn}");
            assert_eq!(a.map.arrows.len(), b.map.arrows.len(), "Startwert {seed}, Runde {turn}");
            save(&mut a);
            save(&mut b);
            assert!(a.merge_file(&copy).unwrap().is_empty());
            assert!(b.merge_file(&main).unwrap().is_empty());
        }
    }
}

/// Fremde Änderungen kommen von selbst, solange es einen gemeinsamen Stand gibt.
#[test]
fn news_are_taken_over() {
    let d = Dir::new("selbst");
    let (mut a, mut b) = pair(&d);
    add(&mut a, "Messe", "Neu");
    save(&mut a);
    let data = std::fs::read(a.path.as_ref().unwrap()).unwrap();
    assert_ne!(b.disk_print(), Some(Session::print(&data)));
    let r = b.take_over(&data).unwrap();
    assert_eq!((r.added, r.author.as_str(), r.nodes.len(), b.dirty), (1, "Anna", 1, false));
    assert_eq!(b.disk_print(), Some(Session::print(&data)));
    // halb abgeglichen oder fremd: nichts geschieht
    let before = b.map.clone();
    assert!(b.take_over(&data[..data.len() / 2]).is_err());
    assert_eq!(b.take_over(b"<map version=\"1\"><node TEXT=\"Messe\"/></map>").unwrap_err(), UNRELATED);
    assert_eq!(b.map, before);
}

#[test]
fn conflict_copies_are_found_and_put_away() {
    let d = Dir::new("neben");
    let (mut a, mut b) = pair(&d);
    let own = a.path.clone().unwrap();
    let copy = d.file("Messe-LAPTOP.mm");
    (b.path, b.disk) = (Some(copy.clone()), None);
    add(&mut b, "Messe", "Vom Laptop");
    save(&mut b);
    Session::new(Map::new("Messe")).save_to(d.file("Messe 2.mm")).unwrap();
    std::fs::write(d.file("Messeplan.mm"), "x").unwrap();
    assert_eq!(siblings(&own), [d.file("Messe 2.mm"), copy.clone()]);
    assert!(!a.has_news(&d.file("Messe 2.mm")) && a.has_news(&copy));
    assert_eq!(run(&mut a, "inspect.nearby", json!({}))["copies"], json!([copy.to_string_lossy()]));
    assert!(a.put_away(&copy).is_err() && copy.exists(), "noch nicht übernommen");
    a.merge_file(&copy).unwrap();
    assert!(a.put_away(&copy).is_err() && copy.exists(), "noch nicht gespeichert");
    save(&mut a);
    assert_eq!(run(&mut a, "inspect.nearby", json!({}))["spent"], json!([]), "der Name verrät nichts");
    run(&mut a, "file.putAwayCopy", json!({"path": copy.to_string_lossy()}));
    assert!(!copy.exists() && !crate::more::list_versions(&own).is_empty());
    for (name, yes) in [("Messe (Annas Konfliktkopie 2026-12-26)", true), ("Messe.sync-conflict-20261226", true), ("Messe 2", false), ("Konflikt", false)] {
        assert_eq!(says_conflict(&own, &d.file(&format!("{name}.mm")), Some("Annas-Mac")), yes, "{name}");
    }
}

#[test]
fn signs_say_who_is_there() {
    let d = Dir::new("zeichen");
    let f = d.file("Messe.mm");
    let own = Sign::put(&f, "Anna", "Mac").unwrap();
    assert!(Sign::others(&f, Some(own.file())).is_empty());
    let other = Sign::put(&f, " Ben  Berg ", "Laptop").unwrap();
    Sign::put(&d.file("Anders.mm"), "Kim", "Mac").map(std::mem::forget).unwrap();
    let person = |uid: &str, writing| Person { name: "Ben Berg".into(), spot: Spot { uid: uid.into(), writing } };
    assert_eq!(Sign::others(&f, Some(own.file())), [person("", false)]);
    other.show_spot(&Spot { uid: "abc".into(), writing: true }).unwrap();
    assert_eq!(Sign::others(&f, Some(own.file())), [person("abc", true)]);
    let first = std::fs::read_dir(&d.0).unwrap().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "mindfrei-offen")).filter(|e| std::fs::read_to_string(e.path()).unwrap().contains("Ben"));
    assert_eq!(first.map(|e| std::fs::read_to_string(e.path()).unwrap()).collect::<Vec<_>>(), ["Ben  Berg"], "Mindfrei 0.7 liest das ganze Zeichen als Namen");
    drop(other);
    assert!(!std::fs::read_dir(&d.0).unwrap().flatten().any(|e| e.path().extension().is_some_and(|x| x == "mindfrei-stelle")));
    // nach einem Absturz liegt das eigene Zeichen noch da
    std::mem::forget(own);
    let own = Sign::put(&f, "Anna", "Mac").unwrap();
    assert!(Sign::others(&f, Some(own.file())).is_empty());
    for (p, yes) in [("/Users/a/Library/Mobile Documents/x.mm", true), ("/home/a/Dropbox (Firma)/x.mm", true), ("/home/a/OneDrive.mm", false), ("/home/a/x.mm", false)] {
        assert_eq!(shared_place(std::path::Path::new(p)), yes, "{p}");
    }
}

/// Per Befehl: wer da ist und an welchem Punkt.
#[test]
fn people_are_told_with_their_topic() {
    let d = Dir::new("stelle");
    let (mut a, _b) = pair(&d);
    let f = a.path.clone().unwrap();
    let i = a.resolve_path("0").unwrap();
    let ben = Sign::put(&f, "Ben", "Laptop").unwrap();
    ben.show_spot(&Spot { uid: a.map.nodes[i].uid.clone(), writing: true }).unwrap();
    let r = run(&mut a, "inspect.nearby", json!({}));
    assert_eq!(r["open"], json!(["Ben"]));
    assert_eq!(r["people"], json!([{"name": "Ben", "node": "0", "text": a.map.nodes[i].text, "writing": true}]));
}

/// Quellen, Ansichten, Regeln, Summen und Eigenschaften stehen als Listen am Hauptthema.
#[test]
fn lists_of_the_whole_map() {
    let d = Dir::new("listen");
    let (mut a, mut b) = pair(&d);
    run(&mut a, "source.add", json!({"title": "Alt", "authors": ["Roy, Cy"], "year": "2019"}));
    run(&mut a, "view.save", json!({"name": "Alles"}));
    round(&mut a, &mut b);
    for (s, n) in [(&mut a, "Anna"), (&mut b, "Ben")] {
        run(s, "source.add", json!({"title": format!("Buch von {n}"), "authors": [format!("{n}, X")], "year": "2020"}));
        run(s, "view.save", json!({"name": format!("Sicht {n}")}));
        run(s, "sums.set", json!({"sums": [{"name": n}]}));
    }
    run(&mut a, "rules.add", json!({"preset": "done"}));
    run(&mut b, "rules.add", json!({"preset": "overdue"}));
    run(&mut a, "file.properties", json!({"author": "Anna"}));
    run(&mut b, "file.properties", json!({"subject": "Messe"}));
    round(&mut a, &mut b);
    for s in [&a, &b] {
        let m = &s.map;
        let mut titles: Vec<String> = crate::sources::Library::of(m).list.into_iter().map(|x| x.title).collect();
        titles.sort();
        assert_eq!(titles, ["Alt", "Buch von Anna", "Buch von Ben"]);
        assert_eq!(crate::views::of(m).len(), 3);
        assert_eq!(crate::rules::of(m).len(), 2);
        assert_eq!(crate::rollup::of(m).len(), 2);
        let doc = m.nodes[m.root].prop(crate::props::P_DOC).unwrap();
        assert!(doc.contains("Anna") && doc.contains("Messe"), "{doc}");
    }
    // Gelöschtes bleibt gelöscht, wenn die andere Seite etwas anderes tut
    run(&mut a, "rules.clear", json!({}));
    run(&mut b, "source.add", json!({"title": "Neu", "authors": ["Lee, Jo"], "year": "2021"}));
    round(&mut a, &mut b);
    assert!(crate::rules::of(&b.map).is_empty());
    assert_eq!(crate::sources::Library::of(&a.map).list.len(), 4);
}

/// Das zweite Fenster derselben Mindmap kennt nach dem Speichern auch die neue Fassung.
#[test]
fn a_second_window_knows_the_versions() {
    let d = Dir::new("fenster");
    let (mut a, mut b) = pair(&d);
    let mut twin = a.clone();
    add(&mut a, "Werbung", "Radio");
    twin.follow(&a);
    save(&mut a);
    twin.follow(&a);
    assert!(!twin.follow(&a), "beide gleich");
    add(&mut b, "Werbung", "Kino");
    b.merge_from_disk().unwrap();
    save(&mut b);
    add(&mut twin, "Werbung", "Anzeige");
    twin.merge_from_disk().unwrap();
    let all = outline(&twin.map);
    assert!(["Radio", "Kino", "Anzeige"].iter().all(|t| all.matches(t).count() == 1), "{all}");
    a.follow(&twin);
    assert_eq!(outline(&a.map), all);
}
