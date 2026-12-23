use super::*;
use crate::plan;

/// Montag bis Sonntag, samt Jahreswechsel und Schalttag.
fn days() -> impl Iterator<Item = i64> {
    (0..7).map(|d| FALLBACK_DAY + d).chain([20810, 21243, 21244])
}

#[test]
fn schedule_is_consistent_on_every_day() {
    for today in days() {
        let m = project(today);
        let links = plan::links(&m);
        assert_eq!(links.len(), PHASES.iter().flat_map(|p| p.jobs).map(|j| j.after.len()).sum::<usize>(), "jede Abhängigkeit zeigt auf eine Aufgabe");
        for (id, dates) in plan::tasks(&m) {
            let n = &m.nodes[id];
            assert!(plan::pushed(&m, &links, id, dates, plan::Change::Move).is_empty(), "{}: beginnt vor dem Ende eines Vorgängers", n.text);
            let (Some(from), Some(to)) = dates else { panic!("{}: ohne Datum", n.text) };
            for d in [from, to] {
                assert!((d + 3).rem_euclid(7) < 5, "{}: Termin am Wochenende", n.text);
            }
            // Stand passt zum heutigen Tag: nichts überfällig, nichts vor der Zeit erledigt
            match n.attr(TASK_PROGRESS) {
                Some("100%") => assert!(to < today, "{}: schon erledigt", n.text),
                Some("0%") => assert!(from > today, "{}: hätte begonnen", n.text),
                _ => assert!(from <= today && today <= to, "{}: läuft nicht", n.text),
            }
            assert!(plan::baseline(n).is_some(), "{}: ohne ursprünglichen Plan", n.text);
        }
    }
}

#[test]
fn nobody_does_two_things_of_the_same_kind_at_once() {
    // höchstens zwei Aufgaben je Person gleichzeitig
    let jobs: Vec<&Job> = PHASES.iter().flat_map(|p| p.jobs).collect();
    for d in 0..=100 {
        for who in ["Anna", "Ben", "Clara", "David", "Eva"] {
            assert!(jobs.iter().filter(|j| j.owner == who && j.from <= d && d <= j.to).count() <= 2, "{who} an Tag {d}");
        }
    }
}

#[test]
fn icons_exist_and_everything_is_translated() {
    let known: Vec<&str> = crate::model::icons().collect();
    let german = project(FALLBACK_DAY);
    for n in &german.nodes {
        for i in &n.icons {
            assert!(known.contains(&i.as_str()), "Symbol {i}");
        }
    }
    let old = crate::i18n::current().code;
    for l in ["en", "es", "fr", "pt"] {
        crate::i18n::set(Some(l));
        let m = project(FALLBACK_DAY);
        for (a, b) in german.nodes.iter().zip(&m.nodes) {
            assert!(a.note.is_empty() || a.note != b.note, "{l}: Notiz {:?}", a.note);
            // „Budget“ heißt auch anderswo so
            assert!(a.text != b.text || a.text.is_empty() || ["Budget", "Team"].contains(&a.text.as_str()), "{l}: {:?}", a.text);
        }
    }
    crate::i18n::set(Some(old));
}

/// Die Startmindmap bleibt beim Speichern und Öffnen erhalten, samt beiden Seiten.
#[test]
fn survives_saving() {
    let m = welcome_map();
    let back = crate::mm::parse(&crate::mm::write(&m)).expect("lesen");
    assert_eq!(back.pages.len(), 1);
    assert_eq!(plan::links(&back).len(), plan::links(&m).len());
    assert_eq!(plan::tasks(&back).len(), plan::tasks(&m).len());
}

/// Sichtprüfung: `MINDFREI_RENDER_DIR=/tmp/x cargo test -p mindfrei-ui-egui render_welcome`
#[test]
fn render_welcome() {
    let m = welcome_map();
    let theme = crate::theme::themes().into_iter().next().expect("Thema");
    let svg = draw::standalone_svg(&m, &theme, &draw::NoImages);
    assert!(svg.contains("Onlineshop") || svg.contains("shop"));
    if let Ok(dir) = std::env::var("MINDFREI_RENDER_DIR") {
        std::fs::write(format!("{dir}/start.png"), render_png(&svg).expect("PNG")).expect("schreiben");
    }
}
