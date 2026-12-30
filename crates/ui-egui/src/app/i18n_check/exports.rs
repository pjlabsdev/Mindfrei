//! Auch was in exportierten Dateien steht, folgt der Sprache der Oberfläche.

use super::*;
use mindfrei_core::export::{Selection, View};
use mindfrei_core::office::NAMES;

/// Texte aller XML-Teile einer Office-Datei.
fn parts(file: &[u8]) -> String {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(file)).unwrap();
    (0..z.len())
        .filter_map(|i| {
            let mut s = String::new();
            std::io::Read::read_to_string(&mut z.by_index(i).ok()?, &mut s).ok()?;
            Some(s)
        })
        .collect()
}

/// Was zwischen den Marken und in Titeln, Hinweisen und Blattnamen steht.
fn visible(xml: &str) -> Vec<String> {
    let mut out: Vec<String> = xml.split('<').filter_map(|t| t.split_once('>')).map(|(_, t)| t.to_string()).collect();
    for key in ["prompt=\"", "promptTitle=\"", "<sheet name=\"", "formatCode=\""] {
        out.extend(xml.split(key).skip(1).filter_map(|t| t.split('"').next()).map(String::from));
    }
    out
}

fn plan() -> Session {
    let mut m = Map::new("Alpha");
    let a = m.add_child(m.root, "Beta");
    let (b, c) = (m.add_child(a, "Gamma"), m.add_child(a, "Delta"));
    m.add_child(c, "Epsilon");
    for (id, from, to) in [(b, "2026-03-02", "2026-03-06"), (c, "2026-03-10", "2026-07-13")] {
        for (k, v) in [(crate::model::TASK_START, from), (crate::model::TASK_END, to), (crate::model::TASK_OWNER, "Kim"), (crate::model::TASK_PROGRESS, "40"), (crate::model::TAGS, "x, y")] {
            m.nodes[id].set_attr(k, Some(v));
        }
        m.nodes[id].note = "Zeta".into();
        m.nodes[id].icons.push("full-1".into());
    }
    m.nodes[a].summary = Some("Eta".into());
    m.nodes[c].callout = Some("Theta".into());
    let mut s = Session::new(m);
    s.execute("task.link", serde_json::json!({"from": b, "to": c, "lag": 1})).unwrap();
    s.execute("task.keepPlan", serde_json::json!({})).unwrap();
    s
}

#[test]
fn exported_files_follow_the_language() {
    render::register_renderer();
    let s = plan();
    for l in crate::i18n::languages().iter().filter(|l| l.code != "de") {
        crate::i18n::set(Some(l.code));
        for (k, name) in NAMES.iter().zip(NAMES.map(|n| match l.code { "en" => n[1], "es" => n[2], "fr" => n[3], _ => n[4] })) {
            assert_eq!(crate::i18n::trc("Aufgabe", k[0]), name, "{}: Import erkennt die Bezeichnung nicht", l.code);
        }
        let word = parts(&mindfrei_core::office::docx(&s.map).unwrap());
        let excel = parts(&mindfrei_core::office::workbook(&s.map, &Selection { view: View::All, ..Default::default() }).unwrap());
        let gantt = parts(&mindfrei_core::office::workbook(&s.map, &Selection { view: View::Gantt, ..Default::default() }).unwrap());
        let html = export::html(&s.map);
        if let Ok(dir) = std::env::var("SHOTS") {
            std::fs::write(format!("{dir}/{}.xlsx", l.code), mindfrei_core::office::workbook(&s.map, &Selection { view: View::Gantt, ..Default::default() }).unwrap()).unwrap();
        }
        let html = html.split_once("</style>").unwrap().1.to_string();
        let none = std::collections::HashSet::new();
        // der Mai heißt auf Französisch auch so
        let left: std::collections::BTreeSet<String> = [&word, &excel, &gantt, &html].into_iter().flat_map(|x| visible(x)).map(|t| if l.code == "fr" { t.replace("Mai", "") } else { t }).filter(|t| german(t, &none)).collect();
        assert!(left.is_empty(), "{}: noch deutsch: {left:?}", l.code);
        assert!(word.contains(&format!("{}: ", crate::i18n::tr("Verantwortlich"))));

        // zurück in Mindfrei stehen die Angaben wieder an ihrem Platz
        let from_html = mindfrei_core::more::from_html(&export::html(&s.map), "x");
        let from_word = mindfrei_core::more::from_docx(&mindfrei_core::office::docx(&s.map).unwrap(), "x").unwrap();
        for (what, m) in [("HTML", from_html), ("Word", from_word)] {
            let n = m.nodes.iter().find(|n| n.alive && n.text == "Gamma").unwrap_or_else(|| panic!("{what} {}", l.code));
            let got = [crate::model::TASK_START, crate::model::TASK_END, crate::model::TASK_OWNER, crate::model::TASK_PROGRESS].map(|k| n.attr(k).unwrap_or_default().to_string());
            assert_eq!(got, ["2026-03-02", "2026-03-06", "Kim", "40"], "{what} {}", l.code);
            assert_eq!((n.tags(), n.note.as_str()), (vec!["x".to_string(), "y".into()], "Zeta"), "{what} {}", l.code);
        }
    }
}
