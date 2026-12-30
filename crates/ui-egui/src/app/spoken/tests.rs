use super::super::buttons::Probe;
use super::*;

/// Namen und Werte aller Felder im letzten Bild.
fn fields(p: &mut Probe) -> Vec<(Role, String, String)> {
    p.frames(vec![], 2);
    let t = p.tree.take().expect("kein Baum für Vorleseprogramme");
    t.nodes.iter().filter(|(_, n)| is_field(n.role())).map(|(_, n)| (n.role(), n.label().unwrap_or("").to_string(), n.value().unwrap_or("").to_string())).collect()
}

fn probe() -> Probe {
    let p = Probe::new(0);
    p.ctx.enable_accesskit();
    p
}

#[test]
fn fields_are_named_after_their_labels() {
    let mut p = probe();
    p.app.run("dialog.watermark");
    let f = fields(&mut p);
    assert!(f.iter().any(|(r, n, _)| *r == Role::TextInput && n == "Text"), "{f:?}");
}

/// Die Beschriftungen der Seitenleiste sind gezeichnet; ihre Felder heißen trotzdem danach.
#[test]
fn every_field_of_the_side_pane_has_a_name() {
    for page in inspector::Page::ALL {
        let mut p = probe();
        p.app.open_format_pane(page);
        p.frames(vec![], 4);
        let f = fields(&mut p);
        assert!(!f.is_empty() && f.iter().all(|x| is_name(&x.1)), "{f:?}");
    }
}

#[test]
fn the_selected_topic_and_notices_are_spoken() {
    let mut p = probe();
    let status = |p: &mut Probe| {
        p.frames(vec![], 2);
        let t = p.tree.take().unwrap();
        let (_, n) = t.nodes.iter().find(|(_, n)| n.role() == Role::Status).expect("keine Zeile zum Vorlesen");
        assert_eq!(n.live(), Some(Live::Polite));
        n.label().unwrap_or("").to_string()
    };
    p.app.s.sel = p.app.s.map.root;
    let root = status(&mut p);
    assert!(root.contains("Zentrales Thema") && root.contains("Unterpunkte: "), "{root}");
    let id = p.app.s.map.nodes[p.app.s.map.root].children[0];
    p.app.s.sel = id;
    p.app.s.map.nodes[id].note = "x".into();
    let first = status(&mut p);
    assert!(first.starts_with(&p.app.s.map.nodes[id].text) && first.contains("Ebene 1") && first.contains("Notiz"), "{first}");
    let n = &mut p.app.s.map.nodes[id];
    (n.callout, n.formula) = (Some("Achtung\nhier".into()), Some("a^2".into()));
    let more = status(&mut p);
    assert!(more.contains("Callout: Achtung hier") && more.contains("Formel"), "{more}");
}

#[test]
fn a_new_format_is_spoken_until_another_topic_is_chosen() {
    crate::i18n::set(Some("de"));
    let mut p = probe();
    let kids = p.app.s.map.nodes[p.app.s.map.root].children.clone();
    p.app.pick_topic(kids[0]);
    p.app.run("node.italic");
    assert_eq!(p.app.spoken(), "Kursiv ein");
    p.app.run("node.italic");
    assert_eq!(p.app.spoken(), "Kursiv aus");
    // auch beim Schreiben, wo sonst das Feld selbst spricht
    p.app.start_edit(kids[0], false, None);
    p.frames(vec![], 2);
    p.app.run("node.underline");
    assert!(p.app.spoken().starts_with("Unterstrichen ein"), "{}", p.app.spoken());
    p.app.commit_edit();
    p.app.exec("node.font", json!({"id": kids[0], "size": 21.5}));
    assert_eq!(p.app.spoken(), "Schriftgröße: 21,5 Pt.");
    p.app.exec("edit.undo", json!({}));
    assert!(p.app.spoken().starts_with("Schriftgröße: "), "auch beim Rückgängigmachen");
    p.app.pick_topic(kids[1]);
    assert!(p.app.spoken().starts_with(&p.app.s.map.nodes[kids[1]].text));
}
