//! Menüband in schmalen Fenstern: Es passt immer, nichts verschwindet, und aufgeklappte Gruppen
//! lassen sich wie im breiten Fenster bedienen.

use super::*;
use crate::app::buttons::{all_tabs, Probe};

const MARGIN: f32 = 36.0;

fn at(tab: usize, width: f32) -> Probe {
    let mut p = Probe::undrawn(tab);
    p.size = vec2(width, 700.0);
    p.frames(vec![], 6);
    p
}

fn shows(p: &mut Probe, t: &str) -> bool {
    p.frames(vec![], 2).1.iter().any(|(_, x)| x == t)
}

fn groups(w: &[(&str, [f32; 3])]) -> Vec<Widths> {
    w.iter().map(|(n, w)| Widths { name: (*n).into(), w: *w }).collect()
}

#[test]
fn groups_shrink_from_the_right_and_the_font_last() {
    use Level::*;
    let g = groups(&[("A", [200.0, 100.0, 60.0]), ("Schriftart", [300.0, 300.0, 70.0]), ("B", [200.0, 100.0, 60.0]), ("Schließen", [80.0, 80.0, 0.0])]);
    assert_eq!(pick(&g, 780.0), (vec![Full, Full, Full, Full], 780.0));
    assert_eq!(pick(&g, 779.0).0, [Full, Full, Small, Full]);
    assert_eq!(pick(&g, 600.0).0, [Small, Full, Small, Full]);
    assert_eq!(pick(&g, 560.0).0, [Small, Full, Button, Full]);
    assert_eq!(pick(&g, 500.0).0, [Button, Full, Button, Full]);
    // die Schriftart hat viel Platz frei gemacht: die übrigen klappen wieder auf
    assert_eq!(pick(&g, 400.0).0, [Small, Button, Small, Full]);
    assert_eq!(pick(&g, 300.0).0, [Button, Button, Button, Full]);
}

/// In jeder erlaubten Breite passt jedes Register ohne Pfeile am Rand.
#[test]
fn every_tab_fits_every_window() {
    for tab in all_tabs() {
        let mut p = at(tab, 1360.0);
        for width in [1360.0, 1200.0, 1024.0, 900.0, 760.0] {
            p.size.x = width;
            p.frames(vec![], 5);
            let g = group_widths(&p.ctx, tab);
            let (levels, total) = pick(&g, width - MARGIN);
            assert!(!g.is_empty() && total <= width - MARGIN, "{} bei {width}: {total} px, {levels:?}", tab_label(tab));
        }
    }
}

/// Nach dem Einteilen ist Ruhe: In keiner Breite entsteht ein Bild zweimal, weil das Menüband
/// zwischen zwei Einteilungen schwankt.
#[test]
fn the_ribbon_comes_to_rest_in_every_width() {
    let mut restless = Vec::new();
    for tab in all_tabs() {
        let mut p = at(tab, 1360.0);
        for width in (760..1360).step_by(12) {
            p.size.x = width as f32;
            p.frames(vec![], 4);
            let before = p.ctx.cumulative_pass_nr();
            p.frames(vec![], 2);
            if p.ctx.cumulative_pass_nr() - before > 2 {
                restless.push(format!("{} bei {width}", tab_label(tab)));
            }
        }
    }
    assert!(restless.is_empty(), "{restless:?}");
}

/// Ohne Beschriftung müssen sich die Schaltflächen einer Gruppe am Symbol unterscheiden.
#[test]
fn small_groups_have_distinct_icons_and_folded_ones_their_own() {
    for tab in all_tabs() {
        let mut p = at(tab, 1360.0);
        let all = group_widths(&p.ctx, tab);
        for width in (760..1360).step_by(60) {
            p.size.x = width as f32;
            p.frames(vec![], 4);
            // Kästchen melden sich mit dem Zahnrad, behalten aber ihre Beschriftung
            let notes: Vec<_> = quick::icon_notes(&p.ctx).into_iter().filter(|n| n.1 != Icon::Settings).collect();
            let g = group_widths(&p.ctx, tab);
            let mut x = 0.0;
            for (g, level) in g.iter().zip(pick(&g, width as f32 - MARGIN).0) {
                let span = x..x + g.w[level as usize];
                x = span.end;
                if level != Level::Small || keeps_text(&g.name) {
                    continue;
                }
                let mut icons: Vec<_> = notes.iter().filter(|(r, _)| span.contains(&(r.center().x - MARGIN / 2.0)) && r.height() < 30.0).map(|(_, i)| *i).collect();
                let n = icons.len();
                icons.sort_by_key(|i| format!("{i:?}"));
                icons.dedup();
                assert_eq!(icons.len(), n, "{} › {}: {icons:?}", tab_label(tab), g.name);
            }
        }
        for g in all.iter().filter(|g| folds(tab, &g.name)) {
            assert!(group_icon(tab, &g.name).is_some(), "Symbol für {} › {} fehlt", tab_label(tab), g.name);
        }
    }
}

/// Aufklappen, im Menü einer Schaltfläche darin wählen, Befehl auslösen, andere Gruppe öffnen.
#[test]
fn folded_group_opens_and_closes() {
    let mut p = at(1, 400.0);
    // dort stehen dieselben Wörter noch einmal
    p.app.show_panel = false;
    assert!(!shows(&mut p, "Umrandung") && !shows(&mut p, "Aufgabe"));
    p.press("Elemente");
    assert!(shows(&mut p, "Umrandung") && shows(&mut p, "Zusammenfassung"));
    // die nächste Gruppe schließt die erste
    p.press("Inhalt");
    assert!(shows(&mut p, "Aufgabe") && !shows(&mut p, "Umrandung"));
    // zweiter Klick auf dieselbe klappt zu
    let button = p.frames(vec![], 1).1.iter().find(|t| t.1 == "Inhalt").unwrap().0;
    p.click(button.center());
    assert!(!shows(&mut p, "Aufgabe"));
    // ein Befehl wirkt und schließt
    p.app.s.sel = 1;
    p.press("Elemente");
    p.press("Umrandung");
    assert!(p.app.is_on("node.boundary") && !shows(&mut p, "Zusammenfassung"));
    // breites Fenster: alles wieder da
    p.size.x = 1360.0;
    p.frames(vec![], 4);
    assert!(shows(&mut p, "Umrandung"));
}

/// Schmaler, als das Fenster sein darf (große Darstellung): Pfeile rollen bis zum Ende und zurück.
#[test]
fn arrows_scroll_when_nothing_else_helps() {
    let mut p = at(1, 420.0);
    let right = |p: &mut Probe, t: &str| p.frames(vec![], 8).1.iter().find(|x| x.1 == t).map_or(f32::INFINITY, |x| x.0.right());
    assert!(right(&mut p, "Fußzeile") > 420.0);
    for _ in 0..3 {
        p.click(pos2(420.0 - 24.0, 90.0));
        p.frames(vec![], 8);
    }
    assert!(right(&mut p, "Fußzeile") < 420.0, "{}", right(&mut p, "Fußzeile"));
    p.press("Kopf- und");
    assert!(shows(&mut p, "Schriftkopf") || shows(&mut p, "Kopfzeile"));
}

/// Der kleine Pfeil einer Gruppe tut wie die Schaltflächen daneben: Geht das Fenster gerade nicht,
/// sagt ein Klick warum, und es öffnet sich nichts.
#[test]
fn a_launcher_arrow_rests_with_its_window() {
    let mut p = at(5, 1600.0);
    let name = p.frames(vec![], 2).1.into_iter().find(|(_, t)| t == crate::i18n::tr("Anzeigen")).unwrap().0.center();
    let arrow = (0..60)
        .map(|i| pos2(name.x + 10.0 + 4.0 * i as f32, name.y))
        .find_map(|at| p.hit(at).into_iter().find(|r| r.size() == vec2(15.0, 15.0)))
        .expect("kein Pfeil neben „Anzeigen“");
    p.app.view = View::Gantt;
    p.frames(vec![], 3);
    p.app.ribbon_tab = 5;
    p.frames(vec![], 3);
    p.click(arrow.center());
    p.frames(vec![], 3);
    assert!(!p.app.grid_tab_shown(), "nichts geöffnet");
    let why = p.app.notice.as_ref().map(|n| n.why.clone());
    assert_eq!(why, Some(format!("{}.", crate::app::gates::MAP_ONLY)));
    p.app.view = View::Map;
    p.app.notice = None;
    p.frames(vec![], 3);
    p.app.ribbon_tab = 5;
    p.frames(vec![], 3);
    p.click(arrow.center());
    p.frames(vec![], 3);
    assert!(p.app.grid_tab_shown(), "in der Mindmap öffnet der Pfeil das Raster");
}
