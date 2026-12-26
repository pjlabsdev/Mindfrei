use super::*;
use crate::model::{icons, TASK_START};

#[test]
fn every_template_is_worked_out() {
    let mut names = std::collections::HashSet::new();
    let known: std::collections::HashSet<_> = icons().collect();
    for (i, tp) in TEMPLATES.iter().enumerate() {
        assert!(CATEGORIES.contains(&tp.category), "{}: unbekannte Kategorie {}", tp.name, tp.category);
        assert!(names.insert(tp.name), "{} doppelt", tp.name);
        let m = template(i);
        assert_eq!(m.style.layout, tp.layout);
        if i == 0 {
            assert_eq!((m.count(), m.style.design), (1, None), "Leere Mindmap bleibt leer");
            continue;
        }
        assert!(crate::edraw::design_named(tp.design).is_some(), "{}: Design {} gibt es nicht", tp.name, tp.design);
        assert!(m.nodes[m.root].children.len() >= 4 && m.count() >= 15, "{} ist zu dünn: {} Punkte", tp.name, m.count());
        for n in &m.nodes {
            assert!(!n.text.trim().is_empty());
            assert!(n.icons.iter().all(|i| known.contains(i.as_str())), "{}: unbekanntes Symbol an {}: {:?}", tp.name, n.text, n.icons);
            if let Some(t) = &n.table {
                assert!(t.iter().all(|r| r.len() == t[0].len()), "{}: Tabelle mit ungleichen Zeilen", tp.name);
            }
        }
        assert_eq!(m.arrows.len(), tp.outline.matches("\n  -> ").count(), "{}: Beziehung ohne Ziel", tp.name);
    }
    assert_eq!(TEMPLATES[7].layout, LayoutKind::Fishbone, "Nummern bleiben");
}

/// Abwechslung: Kein Design kommt zweimal vor, keine Anordnung öfter als sechsmal.
#[test]
fn templates_differ_from_each_other() {
    let designs: std::collections::HashSet<_> = TEMPLATES.iter().map(|t| t.design).collect();
    assert_eq!(designs.len(), TEMPLATES.len());
    for l in LayoutKind::ALL {
        assert!(TEMPLATES.iter().filter(|t| t.layout == l).count() <= 6, "{l:?} zu oft");
    }
}

#[test]
fn tables_of_nodes_are_complete() {
    for (i, tp) in TEMPLATES.iter().enumerate().filter(|(_, t)| matches!(t.layout, LayoutKind::Matrix | LayoutKind::MatrixColumns)) {
        let m = template(i);
        let sizes: std::collections::HashSet<_> = m.nodes[m.root].children.iter().map(|&c| m.nodes[c].children.len()).collect();
        assert_eq!(sizes.len(), 1, "{}: Zeilen verschieden lang", tp.name);
    }
}

#[test]
fn tasks_start_on_the_next_monday() {
    let first = |today: &str| {
        let m = template_on(8, crate::model::date_day(today).unwrap());
        m.nodes.iter().find_map(|n| n.attr(TASK_START).map(String::from)).unwrap()
    };
    assert_eq!(first("2026-12-26"), "2026-12-28");
    assert_eq!(first("2026-12-28"), "2026-12-28");
    assert_eq!(first("2026-12-29"), "2027-01-04");
}

#[test]
fn localize_reaches_every_text() {
    let mut kinds = [false; 5];
    for i in 0..TEMPLATES.len() {
        let mut m = template(i);
        localize(&mut m, |s| format!("x{s}"));
        assert!(texts(&m).iter().all(|s| s.starts_with('x')));
        let any = |f: fn(&crate::model::Node) -> bool| m.nodes.iter().any(f);
        let has = [any(|n| !n.note.is_empty()), any(|n| n.callout.is_some()), any(|n| n.summary.is_some()), any(|n| n.table.is_some()), !m.arrows.is_empty()];
        kinds.iter_mut().zip(has).for_each(|(k, h)| *k |= h);
    }
    assert_eq!(kinds, [true; 5], "Notiz, Sprechblase, Zusammenfassung, Tabelle, Beziehung kommen alle vor");
}
