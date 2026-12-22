//! Export und Druck mit Auswahl: gezeichnete Ansichten, Blätter und die Seiten Exportieren/Drucken.

use super::headless::app;
use super::output::PagePick;
use super::*;
use crate::export::{Scope, Selection, View as Shown};
use crate::model::{TASK_END, TASK_START};

/// Zwei Äste mit je `n` Aufgaben.
fn plan(n: usize) -> Map {
    let mut m = Map::new("Bauplan");
    for (b, month) in [("Rohbau", 3), ("Ausbau", 4)] {
        let a = m.add_child(m.root, b);
        for i in 1..=n {
            let t = m.add_child(a, &format!("{b}-{i}"));
            let day = 1 + i % 20;
            m.nodes[t].set_attr(TASK_START, Some(&format!("2026-{month:02}-{day:02}")));
            m.nodes[t].set_attr(TASK_END, Some(&format!("2026-{month:02}-{:02}", day + 5)));
        }
    }
    m
}

fn find(a: &Mindfrei, t: &str) -> NodeId {
    a.s.map.preorder().into_iter().find(|&i| a.s.map.nodes[i].text == t).unwrap()
}

fn view(v: Shown) -> Selection {
    Selection { view: v, ..Default::default() }
}

fn svg(a: &mut Mindfrei, s: &Selection) -> String {
    let v = a.export_pages("svg", s).unwrap();
    assert_eq!(v.len(), 1);
    String::from_utf8(v[0].clone()).unwrap()
}

/// Ein Bild der App zeichnen und den sichtbaren Text einsammeln.
fn frame(a: &mut Mindfrei) {
    let ctx = a.ctx.clone().unwrap_or_default();
    for _ in 0..2 {
        let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1500.0, 950.0))), ..Default::default() };
        let mut out = ctx.run_ui(raw, |ui| a.frame_ui(ui));
        out.textures_delta.clear();
    }
}

#[test]
fn every_view_is_drawn() {
    let mut a = app(plan(3));
    for v in [Shown::Gantt, Shown::Outline, Shown::Kanban, Shown::Map] {
        let s = svg(&mut a, &view(v));
        for t in ["Rohbau-1", "Ausbau-3"] {
            assert!(s.contains(t), "{v:?}: {t} fehlt");
        }
        assert!(resvg::usvg::Tree::from_str(&s, &svg_options()).is_ok(), "{v:?}");
        for f in ["png", "pdf"] {
            assert!(!a.export_pages(f, &view(v)).unwrap()[0].is_empty());
        }
    }
    // das Diagramm ist ein anderes Bild als die Mindmap
    assert_ne!(svg(&mut a, &view(Shown::Gantt)), svg(&mut a, &view(Shown::Map)));
}

#[test]
fn long_gantt_runs_over_several_sheets_with_every_task_once() {
    let mut a = app(plan(40));
    let sheets = a.drawn(&view(Shown::Gantt), true).unwrap();
    assert!(sheets.len() > 1, "{}", sheets.len());
    // jede Aufgabe steht auf mindestens einem Blatt
    for i in 1..=40 {
        assert!(sheets.iter().any(|(s, _)| s.contains(&format!(">Rohbau-{i}<"))), "Rohbau-{i}");
    }
    // der Kopf der Zeitachse auf jedem
    assert!(sheets.iter().all(|(s, _)| s.contains(">2026<")));
}

#[test]
fn gantt_follows_branches_and_period() {
    let mut a = app(plan(3));
    // ohne die roten Ränder überfälliger Aufgaben, sie hängen vom heutigen Tag ab
    a.gantt.overdue = false;
    let mut s = view(Shown::Gantt);
    s.branches = vec![find(&a, "Rohbau")];
    let t = svg(&mut a, &s);
    assert!(t.contains("Rohbau-1") && !t.contains("Ausbau-1"));
    // der Ast behält seine Farbe: alle Balken sehen gleich aus
    let bars: std::collections::HashSet<&str> = t.lines().filter(|l| l.starts_with("<rect") && l.contains("rx=\"4.00\"")).filter_map(|l| l.split("fill=\"").nth(1)?.split('"').next()).collect();
    assert_eq!(bars.len(), 1, "{bars:?}");
    let mut s = view(Shown::Gantt);
    s.from = Some("2026-04-01".into());
    let t = svg(&mut a, &s);
    assert!(!t.contains("Rohbau-1") && t.contains("Ausbau-1"));
    s.from = Some("2030-01-01".into());
    assert!(a.export_pages("pdf", &s).is_err(), "leeres Diagramm wird gemeldet");
    assert!(app(Map::new("Leer")).export_pages("png", &view(Shown::Gantt)).is_err());
}

#[test]
fn week_label_can_be_left_out() {
    let mut a = app(plan(2));
    let mut s = view(Shown::Gantt);
    (s.from, s.to) = (Some("2026-04-06".into()), Some("2026-04-26".into()));
    let with = svg(&mut a, &s);
    assert!(with.contains(">KW 16<"));
    a.run("view.ganttWeekLabel");
    let without = svg(&mut a, &s);
    assert!(!without.contains("KW") && without.matches(">16<").count() > with.matches(">16<").count(), "nur die Zahl");
}

#[test]
fn gantt_links_and_critical_path_reach_the_paper() {
    let mut a = app(plan(2));
    let arrows = |t: &str| t.matches("<polyline").count();
    assert_eq!(arrows(&svg(&mut a, &view(Shown::Gantt))), 0);
    let (from, to) = (find(&a, "Rohbau-1"), find(&a, "Ausbau-2"));
    a.exec("task.link", json!({"from": from, "to": to}));
    let plain = svg(&mut a, &view(Shown::Gantt));
    assert_eq!(arrows(&plain), 1);
    a.gantt.critical = true;
    assert_ne!(svg(&mut a, &view(Shown::Gantt)), plain, "kritischer Pfad fehlt");
    if let Ok(dir) = std::env::var("MINDFREI_SAVE") {
        std::fs::write(format!("{dir}/links.png"), &a.export_pages("png", &view(Shown::Gantt)).unwrap()[0]).unwrap();
        let cut = Selection { from: Some("2026-03-04".into()), to: Some("2026-04-04".into()), ..view(Shown::Gantt) };
        std::fs::write(format!("{dir}/cut.png"), &a.export_pages("png", &cut).unwrap()[0]).unwrap();
    }
    // liegt der Vorgänger vor dem gewählten Zeitraum, entfällt der Pfeil
    let mut s = view(Shown::Gantt);
    s.from = Some("2026-04-01".into());
    assert_eq!(arrows(&svg(&mut a, &s)), 0);
}

#[test]
fn export_leaves_the_open_map_alone() {
    let mut a = app(plan(3));
    a.view = View::Map;
    let sel = find(&a, "Ausbau");
    a.s.sel = sel;
    let (before, undo, dirty, dark) = (crate::mm::write(&a.s.map), a.s.undo.len(), a.s.dirty, a.ui_dark());
    for v in [Shown::Gantt, Shown::Outline, Shown::Kanban] {
        let mut s = view(v);
        (s.levels, s.unfold, s.scope) = (Some(1), true, Scope::All);
        let _ = a.export_pages("pdf", &s);
    }
    assert_eq!((crate::mm::write(&a.s.map), a.s.undo.len(), a.s.dirty, a.ui_dark(), a.s.sel), (before, undo, dirty, dark, sel));
    assert!(a.view == View::Map && a.paper.is_none());
}

#[test]
fn paper_stays_light_when_the_app_is_dark() {
    let mut light = app(plan(3));
    let mut dark = app(plan(3));
    light.ui_mode = UiMode::Light;
    dark.ui_mode = UiMode::Dark;
    frame(&mut light);
    frame(&mut dark);
    assert!(dark.ui_dark() && !light.ui_dark());
    for v in [Shown::Gantt, Shown::Outline, Shown::Kanban] {
        assert_eq!(svg(&mut light, &view(v)), svg(&mut dark, &view(v)), "{v:?}");
    }
}

#[test]
fn choice_follows_the_canvas_and_the_page() {
    let mut a = app(plan(3));
    a.view = View::Gantt;
    a.export_choice.view = Some(Shown::Outline);
    // Tastenkürzel und Menüs: was gerade zu sehen ist
    assert_eq!(a.export_selection().unwrap().view, Shown::Gantt);
    // auf der Seite Exportieren gilt die Wahl dort
    a.backstage = Some(backstage::Page::Export);
    assert_eq!(a.export_selection().unwrap().view, Shown::Outline);
    a.export_choice.view = Some(Shown::Gantt);
    (a.export_choice.from, a.export_choice.to) = ("30.12.2026".into(), "1.1.2026".into());
    assert!(a.export_selection().is_err(), "Ende vor Beginn");
    a.export_choice.to = "Unsinn".into();
    assert!(a.export_selection().is_err());
    (a.export_choice.from, a.export_choice.to) = Default::default();
    a.export_choice.pages = PagePick::Some(vec![7]);
    assert!(a.export_selection().is_err(), "Seite gibt es nicht");
    a.export_choice.pages = PagePick::All;
    a.export_choice.only_selected = true;
    a.s.sel = find(&a, "Rohbau");
    let s = a.export_selection().unwrap();
    assert_eq!((s.branches, s.scope), (vec![a.s.sel], Scope::Current));
    // nach dem Schließen gilt wieder die Vorgabe
    a.backstage = None;
    frame(&mut a);
    assert!(a.export_choice == Default::default());
}

#[test]
fn commands_open_the_pages_with_a_preview() {
    let mut a = app(plan(3));
    a.view = View::Gantt;
    a.s.sel = find(&a, "Rohbau");
    a.run("file.exportPage");
    assert!(a.backstage == Some(backstage::Page::Export) && !a.export_choice.only_selected);
    frame(&mut a);
    a.run("file.exportBranch");
    assert!(a.export_choice.only_selected);
    frame(&mut a);
    a.backstage = None;
    frame(&mut a);
    a.run("file.print");
    assert!(a.backstage == Some(backstage::Page::Print));
    frame(&mut a);
    assert!(a.export_selection().unwrap().view == Shown::Gantt);
}

#[test]
fn documents_ignore_a_view_they_cannot_offer() {
    let mut a = app(plan(3));
    a.backstage = Some(backstage::Page::Export);
    a.export_choice.view = Some(Shown::Kanban);
    assert_eq!(a.selection_for("pptx").unwrap().view, Shown::Map);
    assert_eq!(a.selection_for("pdf").unwrap().view, Shown::Kanban);
    a.export_choice.view = Some(Shown::Gantt);
    assert_eq!(a.selection_for("pptx").unwrap().view, Shown::Gantt);
}

#[test]
fn powerpoint_gets_one_picture_per_page_with_tasks() {
    let mut a = app(Map::new("Ohne Aufgaben"));
    a.s.execute("page.add", serde_json::json!({"title": "Zwei"})).unwrap();
    a.s.map.pages.push(crate::model::Page { title: "Plan".into(), map: plan(2) });
    let s = Selection { view: Shown::Gantt, scope: Scope::All, ..Default::default() };
    let n = a.export_pages("png", &s).unwrap().len();
    assert_eq!((n, s.apply(&a.s.map, true).unwrap().0.page_count()), (1, 1));
    assert!(!a.export_pages("pptx", &s).unwrap()[0].is_empty());
}

#[test]
fn period_far_from_the_first_task_still_shows_the_later_ones() {
    let mut a = app(plan(2));
    // ohne die roten Ränder überfälliger Aufgaben, sie hängen vom heutigen Tag ab
    a.gantt.overdue = false;
    let late = find(&a, "Ausbau-2");
    a.s.map.nodes[late].set_attr(TASK_START, Some("2040-05-01"));
    a.s.map.nodes[late].set_attr(TASK_END, Some("2040-07-30"));
    let bars = |s: &str| s.lines().filter(|l| l.starts_with("<rect") && l.contains("rx=\"4.00\"")).count();
    let mut s = view(Shown::Gantt);
    s.from = Some("2039-01-01".into());
    let t = svg(&mut a, &s);
    assert!(t.contains(">2040<") && bars(&t) == 1);
    // ein Beginn weit davor verdrängt die Aufgaben nicht
    s.from = Some("1950-01-01".into());
    s.to = Some("2026-12-31".into());
    assert_eq!(bars(&svg(&mut a, &s)), 3);
}
