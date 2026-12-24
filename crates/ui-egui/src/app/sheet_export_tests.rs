//! Seite einrichten beim Exportieren und Drucken: Rahmen, Schriftkopf, Skalierung, Auswahl der Blätter.

use super::headless::app;
use super::output::{PagePick, SheetChoice};
use super::*;
use crate::export::{Selection, SheetPick, View as Shown};
use crate::model::{TASK_END, TASK_START};
use crate::page::PageSetup;

/// Ein Ast mit `n` Aufgaben nacheinander.
fn plan(n: usize) -> Mindfrei {
    let mut m = Map::new("Bauplan");
    let a = m.add_child(m.root, "Rohbau");
    for i in 1..=n {
        let t = m.add_child(a, &format!("Schritt {i}"));
        m.nodes[t].set_attr(TASK_START, Some(&format!("2026-{:02}-01", 1 + i % 12)));
        m.nodes[t].set_attr(TASK_END, Some(&format!("2026-{:02}-20", 1 + i % 12)));
    }
    app(m)
}

fn view(v: Shown) -> Selection {
    Selection { view: v, ..Default::default() }
}

fn setup(a: &mut Mindfrei, f: impl FnOnce(&mut PageSetup)) {
    let mut ps = a.page_setup();
    f(&mut ps);
    a.exec("style.set", json!({"page": ps.encode()}));
}

fn save(name: &str, data: &[u8]) {
    if let Ok(dir) = std::env::var("MINDFREI_SAVE") {
        std::fs::write(format!("{dir}/{name}"), data).unwrap();
    }
}

#[test]
fn every_view_gets_frame_title_block_and_paper() {
    let mut a = plan(6);
    a.backstage = Some(backstage::Page::Export);
    setup(&mut a, |ps| ps.paper = "A3".into());
    a.apply_sheet("iso7200");
    // die Arbeitsfläche der Mindmap bleibt dabei unbegrenzt
    assert!(!a.page_setup().canvas && a.page_setup().title_block.visible());
    for v in [Shown::Gantt, Shown::Outline, Shown::Kanban, Shown::Map] {
        let sheets = a.drawn(&view(v), true).unwrap();
        let (svg, sh) = &sheets[0];
        let long = sh.unwrap().page.0.max(sh.unwrap().page.1) / crate::page::MM_TO_PT;
        assert!((long - 420.0).abs() < 0.5, "{v:?}: {long}");
        assert!(svg.contains("Bauplan") && svg.contains("A3 "), "{v:?}: Schriftkopf mit Titel und Format");
    }
    save("gantt.pdf", &a.export_pages("pdf", &view(Shown::Gantt)).unwrap()[0]);
}

#[test]
fn title_block_names_the_scale_of_a_view() {
    let mut a = plan(4);
    setup(&mut a, |ps| {
        ps.scale_pct = 50.0;
        ps.title_block.on = true;
        ps.title_block.fields = vec![("Maßstab".into(), "{maßstab}".into())];
    });
    assert!(a.drawn(&view(Shown::Gantt), true).unwrap()[0].0.contains(">1:2<"));
}

#[test]
fn a_long_gantt_fits_on_one_page() {
    let mut a = plan(80);
    assert!(a.drawn(&view(Shown::Gantt), true).unwrap().len() > 1);
    setup(&mut a, |ps| ps.fit_one = true);
    let one = a.drawn(&view(Shown::Gantt), true).unwrap();
    assert_eq!(one.len(), 1);
    assert!(one[0].0.contains(">Schritt 1<") && one[0].0.contains(">Schritt 80<"));
    save("eine-seite.pdf", &a.export_pages("pdf", &view(Shown::Gantt)).unwrap()[0]);
}

#[test]
fn chosen_sheets_and_several_pages_per_sheet() {
    let mut a = plan(80);
    // auf der Arbeitsfläche käme die große Map mit dem Schriftkopf auf ein einziges Blatt
    a.backstage = Some(backstage::Page::Export);
    a.apply_sheet("iso7200");
    let all = a.drawn(&view(Shown::Gantt), true).unwrap();
    assert!(all.len() >= 3, "{}", all.len());
    let mut s = view(Shown::Gantt);
    s.sheets = SheetPick::parse("2-3").unwrap();
    let two = a.drawn(&s, true).unwrap();
    assert_eq!((two.len(), &two[0].0), (2, &all[1].0));
    s.sheets = SheetPick::parse("99").unwrap();
    assert!(a.drawn(&s, true).is_err());
    s.sheets = SheetPick::All;
    s.per_sheet = 4;
    let four = a.drawn(&s, true).unwrap();
    assert_eq!(four.len(), all.len().div_ceil(4));
    // jede Aufgabe steht noch darauf, und kein Ausschnitt heißt doppelt
    for i in 1..=40 {
        assert!(four.iter().any(|f| f.0.contains(&format!(">Schritt {i}<"))), "{i}");
    }
    for (svg, _) in &four {
        let ids: Vec<&str> = svg.split("<clipPath id=\"").skip(1).filter_map(|t| t.split('"').next()).collect();
        let unique: std::collections::HashSet<_> = ids.iter().collect();
        assert_eq!(unique.len(), ids.len(), "{ids:?}");
    }
    save("vier.png", &render_png(&four[0].0).unwrap());
    assert!(a.export_pages("pdf", &s).unwrap()[0].starts_with(b"%PDF"));
}

#[test]
fn a_map_over_several_sheets_is_cut_into_them() {
    let mut a = plan(60);
    a.exec("style.paper", json!({"paper": "A5", "orientation": "landscape", "scale": 100}));
    let (_, sh) = a.svg_paged().unwrap();
    assert!(sh.count() > 1);
    let mut s = view(Shown::Map);
    s.on_sheet = true;
    // Bilder: eine Datei je Blatt
    assert_eq!(a.export_pages("svg", &s).unwrap().len(), sh.count() as usize);
    s.sheets = SheetPick::Odd;
    assert_eq!(a.export_pages("svg", &s).unwrap().len(), sh.count().div_ceil(2) as usize);
    (s.sheets, s.per_sheet) = (SheetPick::All, 2);
    save("map-zwei.png", &a.export_pages("png", &s).unwrap()[0]);
}

/// Ein weit weggezogenes Thema: Die Map reicht über sehr viele Blätter, jedes mit Schriftkopf.
fn spread(far_away: f32) -> Mindfrei {
    let mut a = plan(20);
    let far = a.s.map.add_child(a.s.map.root, "Weit weg");
    a.s.map.nodes[far].free = Some((far_away, far_away));
    a.apply_sheet("iso7200");
    a.exec("style.paper", json!({"paper": "A4", "scale": 100, "fitOne": false}));
    a
}

#[test]
fn many_sheets_share_one_drawing() {
    let mut a = spread(30_000.0);
    let (svg, sh) = a.svg_paged().unwrap();
    assert!(sh.count() > 1_000, "{sh:?}");
    let all: Vec<output::Cut> = output::cuts((svg.clone(), Some(sh))).collect();
    assert_eq!(all.len(), sh.count() as usize);
    assert!(all.iter().all(|c| c.shares(&all[0]) && c.size() == Some(sh.page)));
    // ausgeschnitten wird erst auf Verlangen, zeilenweise
    let second_row = all[sh.cols as usize].svg();
    assert!(second_row.contains(&format!("viewBox=\"0.00 {:.2} ", sh.page.1)) && second_row.len() > svg.len());
}

#[test]
fn too_many_sheets_are_refused_with_the_reason() {
    // unbrauchbar viele: gar nicht erst zeichnen
    let mut s = view(Shown::Map);
    let mut a = spread(90_000.0);
    let why = a.drawn(&s, true).unwrap_err();
    assert!(why.contains("Die Mindmap reicht über") && why.contains("Auf eine Seite einpassen"), "{why}");
    // ein PDF hält die Zeichnung nur einmal, je Blatt eine Kopie wäre zu viel
    let mut a = spread(40_000.0);
    assert!(a.drawn(&s, true).unwrap()[0].1.unwrap().count() > 1_000);
    s.per_sheet = 2;
    let why = a.drawn(&s, true).unwrap_err();
    assert!(why.contains("zu viele auf einmal") && why.contains("Auf eine Seite einpassen"), "{why}");
    (s.per_sheet, s.on_sheet) = (1, true);
    assert_eq!(a.export_pages("png", &s).unwrap_err(), why);
    // wie geraten: einpassen oder wenige auswählen
    s.sheets = SheetPick::parse("1-2").unwrap();
    assert_eq!(a.drawn(&s, true).unwrap().len(), 2);
    s.sheets = SheetPick::All;
    setup(&mut a, |ps| ps.fit_one = true);
    assert_eq!(a.export_pages("svg", &s).unwrap().len(), 1);
}

#[test]
fn a_map_fits_the_page_width() {
    let mut a = plan(60);
    setup(&mut a, |ps| (ps.fit_width, ps.orientation) = (true, crate::page::Orientation::Landscape));
    let (_, sh) = a.svg_paged().unwrap();
    assert!(sh.cols == 1 && sh.rows > 1, "{sh:?}");
    let again = PageSetup::decode(&a.page_setup().encode());
    assert!(again.fit_width && !again.fit_one);
    a.exec("style.paper", json!({"fitOne": true}));
    assert!(a.page_setup().fit_one && !a.page_setup().fit_width);
}

#[test]
fn pictures_show_the_whole_sheet_on_request() {
    let mut a = plan(3);
    a.apply_sheet("iso7200");
    let mut s = view(Shown::Gantt);
    let plain = image::load_from_memory(&a.export_pages("png", &s).unwrap()[0]).unwrap();
    s.on_sheet = true;
    let png = a.export_pages("png", &s).unwrap();
    let sheet = image::load_from_memory(&png[0]).unwrap();
    // A4 quer in 300 dpi
    assert!((sheet.width() as i32 - 3508).abs() < 3 && (sheet.height() as i32 - 2480).abs() < 3, "{} × {}", sheet.width(), sheet.height());
    assert_ne!((plain.width(), plain.height()), (sheet.width(), sheet.height()));
    save("blatt.png", &png[0]);
}

#[test]
fn all_pages_share_the_setup_shown() {
    let mut a = plan(3);
    a.exec("page.add", json!({"title": "Zwei", "copy": true}));
    a.exec("style.paper", json!({"paper": "A3"}));
    a.backstage = Some(backstage::Page::Export);
    a.export_choice.view = Some(Shown::Gantt);
    a.export_choice.pages = PagePick::All;
    let long = |a: &mut Mindfrei| {
        let sel = a.export_selection().unwrap();
        a.drawn(&sel, true).unwrap().iter().filter_map(|d| d.1).map(|s| (s.page.0.max(s.page.1) / crate::page::MM_TO_PT).round() as i32).collect::<Vec<_>>()
    };
    assert_eq!(long(&mut a), [420, 420]);
    a.export_choice.own_setup = true;
    assert_eq!(long(&mut a), [297, 420]);
}

#[test]
fn wrong_sheet_numbers_are_reported() {
    let mut a = plan(3);
    a.backstage = Some(backstage::Page::Print);
    a.export_choice.sheets = SheetChoice::Own;
    assert_eq!(a.export_selection().unwrap().sheets, SheetPick::All);
    a.export_choice.sheet_list = "eins".into();
    assert!(a.export_selection().is_err());
    a.export_choice.sheet_list = "1-2".into();
    assert!(a.export_selection().unwrap().sheets.has(2));
}

/// Bilder der Seiten Exportieren und Drucken zum Ansehen; prüft nebenbei Zoom und Anpassen.
#[test]
fn preview_zooms_and_fits_the_window() {
    let mut p = buttons::Probe::new(0);
    p.size = vec2(1500.0, 950.0);
    p.app.s.map = plan(30).s.map;
    p.app.s.sel = p.app.s.map.root;
    p.app.view = View::Gantt;
    p.app.backstage = Some(backstage::Page::Export);
    p.app.apply_sheet("iso7200");
    let shown = |p: &mut buttons::Probe| p.frames(vec![], 4).1.iter().filter_map(|(_, t)| t.strip_suffix(" %")?.parse::<i32>().ok()).next_back().expect("Zoom");
    let fit = shown(&mut p);
    // die Leiste unter dem Blatt besteht aus Symbolen: nach dem Hinweis suchen
    let at = |p: &mut buttons::Probe, tip: &str| {
        // im Datei-Bereich liegt die Arbeitsfläche nicht darunter
        p.app.canvas_rect = None;
        let low: Vec<_> = p.targets().into_iter().filter(|t| t.rect.top() > 850.0 && t.rect.left() > 750.0).collect();
        low.iter().find(|t| p.name_of(t, &[]) == tip).unwrap_or_else(|| panic!("{tip}: {low:?}")).rect.center()
    };
    let plus = at(&mut p, "Vergrößern");
    p.click(plus);
    let more = shown(&mut p);
    assert!(more > fit, "{fit} {more}");
    // ganz groß: das Bild bleibt in den Grenzen der Grafikkarte (sonst Absturz)
    for _ in 0..12 {
        p.click(plus);
    }
    assert_eq!(shown(&mut p), 500);
    let whole = at(&mut p, "An das Fenster anpassen");
    p.click(whole);
    assert_eq!(shown(&mut p), fit);
}
