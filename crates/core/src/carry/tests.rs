use crate::model::{Map, NodeId, COMMENT, TAGS, TASK_END, TASK_OWNER, TASK_PROGRESS, TASK_START};

fn full() -> (Map, NodeId) {
    let mut m = Map::new("Plan");
    let id = m.add_child(m.root, "Bau");
    m.add_child(id, "Keller");
    let n = &mut m.nodes[id];
    n.note = "Erste Zeile\n\nNach einer Lücke".into();
    n.callout = Some("Achtung: Lieferzeit".into());
    n.summary = Some("Zusammen\n\n5 Wochen".into());
    n.formula = Some("\\frac{a}{b}".into());
    n.table = Some(vec![vec!["Lkw".into(), "a | b".into()], vec![String::new(), "zwei\nZeilen \\n".into()]]);
    for (k, v) in [(TASK_START, "2027-01-15"), (TASK_END, "2027-02-06"), (TASK_OWNER, "Kim"), (TASK_PROGRESS, "40"), (TAGS, "eilig, groß"), ("Kosten", "120")] {
        n.set_attr(k, Some(v));
    }
    n.attributes.push((COMMENT.into(), "Kim (2027-01-02): Stimmt das?\n\nBitte prüfen: heute".into()));
    n.attributes.push((COMMENT.into(), "Kim (2027-01-03): Ja".into()));
    // ohne Unterpunkte
    let leaf = m.add_child(m.root, "Dach");
    m.nodes[leaf].summary = Some("Rest".into());
    (m, id)
}

fn same(name: &str, m: &Map, back: &Map) {
    for was in m.nodes.iter() {
        let n = back.nodes.iter().find(|n| n.text == was.text).unwrap();
        assert_eq!((&n.note, &n.callout, &n.summary, &n.formula, &n.table), (&was.note, &was.callout, &was.summary, &was.formula, &was.table), "{name}");
        let sorted = |n: &crate::model::Node| {
            let mut a = n.attributes.clone();
            a.sort();
            a
        };
        assert_eq!(sorted(n), sorted(was), "{name}");
    }
}

/// Was ein Format nicht kennt, steht lesbar in der Notiz und kommt beim Öffnen an seinen Platz zurück.
#[test]
fn every_exchange_format_brings_everything_back() {
    let (m, _) = full();
    let json = |s: &str| serde_json::from_str::<serde_json::Value>(s).unwrap();
    let opml = crate::export::opml(&m);
    assert!(opml.contains("Callout: Achtung: Lieferzeit"), "{opml}");
    same("opml", &m, &crate::import::opml(&opml).unwrap());
    same("km", &m, &crate::more::from_km(&json(&crate::more::km(&m))).unwrap());
    same("json", &m, &crate::more::from_json_tree(&crate::more::json_tree(&m)).unwrap());
    same("xmind", &m, &crate::import::xmind(&crate::office::xmind(&m).unwrap()).unwrap());
    same("mmap", &m, &crate::import::mmap(&crate::office::mmap(&m).unwrap()).unwrap());
}

/// Eine gewöhnliche Notiz bleibt, wie sie ist, auch wenn sie einer Angabe ähnlich sieht.
#[test]
fn an_ordinary_note_stays_as_it_is() {
    for note in ["Ende: 06.02.2026", "Callout: so heißt das", "Es gibt Weitere Angaben:\nKosten: 3", "Weitere Angaben:", "Weitere Angaben:\nfreier Text ohne Bezeichnung"] {
        let mut m = Map::new("Plan");
        m.nodes[0].note = note.into();
        super::unpack(&mut m);
        assert_eq!((m.nodes[0].note.as_str(), m.nodes[0].attributes.len()), (note, 0));
    }
}

/// In einem anderen Programm weitergeschrieben: Der neue Text bleibt in der Notiz.
#[test]
fn text_added_below_the_list_stays_in_the_note() {
    let (m, id) = full();
    let mut back = m.clone();
    back.nodes[id].note = format!("{}\n\nneu dazu", super::note(&m.nodes[id], &[]));
    back.nodes[id].attributes.clear();
    super::unpack(&mut back);
    assert_eq!(back.nodes[id].note, "Erste Zeile\n\nNach einer Lücke\nneu dazu");
    assert_eq!(back.nodes[id].attr(TASK_OWNER), Some("Kim"));
}

/// Beziehungen, Bild, Farben und innere Links stehen im eigenen JSON.
#[test]
fn json_keeps_relations_and_inner_links() {
    let (mut m, id) = full();
    let other = m.add_child(m.root, "Ziel");
    m.nodes[other].uid = "ziel".into();
    m.nodes[id].link = Some("#ziel".into());
    m.nodes[id].image = Some("data:image/png;base64,AAAA".into());
    m.nodes[id].background = Some("#ffee00".into());
    m.nodes[id].boundary = Some("#d8e7f8".into());
    m.arrows.push(crate::model::Arrow { from: id, to: other, label: "danach".into(), color: None, bend: None, look: None });
    let back = crate::more::from_json_tree(&crate::more::json_tree(&m)).unwrap();
    let find = |t: &str| back.nodes.iter().position(|n| n.text == t).unwrap();
    let (a, b) = (find("Bau"), find("Ziel"));
    assert_eq!(back.arrows.iter().map(|r| (r.from, r.to, r.label.as_str())).collect::<Vec<_>>(), [(a, b, "danach")]);
    assert_eq!(back.nodes[b].uid, "ziel");
    let (n, was) = (&back.nodes[a], &m.nodes[id]);
    assert_eq!((&n.link, &n.image, &n.background, &n.boundary), (&was.link, &was.image, &was.background, &was.boundary));
}
