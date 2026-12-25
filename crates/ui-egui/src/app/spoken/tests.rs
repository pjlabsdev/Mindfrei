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
}
