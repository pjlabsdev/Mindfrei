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

#[test]
fn long_outline_text_wraps() {
    let width = |s: &str| s.split_once(" width=\"").and_then(|(_, r)| r.split_once('"')).and_then(|(w, _)| w.trim_end_matches("px").parse::<f32>().ok()).unwrap();
    let mut m = plan(2);
    let short = svg(&mut app(m.clone()), &view(Shown::Outline));
    let a = m.nodes[m.root].children[0];
    let t = m.add_child(a, &format!("{}Schlusswort", "viele Worte ".repeat(80)));
    m.nodes[t].note = "n".into();
    m.add_child(a, "danach");
    let long = svg(&mut app(m), &view(Shown::Outline));
    assert!(long.contains("Schlusswort") && long.contains("danach"));
    assert!(width(&long) > width(&short) && width(&long) < 2000.0, "{} {}", width(&short), width(&long));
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
        assert!(resvg::usvg::Tree::from_str(&s, &svg_options_for(&s)).is_ok(), "{v:?}");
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

/// Basisplan: ohne festgehaltenen Plan nennt der Schalter den Grund, danach blendet er die Linien aus
/// und wieder ein, auch auf Papier.
#[test]
fn baseline_can_be_hidden() {
    let mut a = app(plan(2));
    let bare = svg(&mut a, &view(Shown::Gantt));
    assert!(!a.gate("view.ganttBaseline").open());
    a.run("task.keepPlan");
    assert!(a.gate("view.ganttBaseline").open() && a.gantt.baseline);
    let shown = svg(&mut a, &view(Shown::Gantt));
    assert_ne!(shown, bare, "Basisplan fehlt");
    a.run("view.ganttBaseline");
    assert_eq!(svg(&mut a, &view(Shown::Gantt)), bare, "Basisplan ist noch zu sehen");
    a.run("view.ganttBaseline");
    assert_eq!(svg(&mut a, &view(Shown::Gantt)), shown);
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

/// Über CLI und MCP gibt es keine Einstellungen der Ansicht: jede Angabe unter `gantt` wirkt am Bild.
#[test]
fn gantt_look_can_be_asked_for() {
    let mut a = app(plan(2));
    let (from, to) = (find(&a, "Rohbau-1"), find(&a, "Ausbau-2"));
    a.exec("task.link", json!({"from": from, "to": to}));
    a.exec("task.keepPlan", json!({}));
    a.exec("node.task", json!({"id": to, "start": "2026-04-20", "end": "2026-05-08", "progress": 40}));
    let look = |a: &Mindfrei, p: serde_json::Value| Selection::from_params(&a.s, &json!({"view": "gantt", "gantt": p}), Scope::Current).unwrap();
    let sel = look(&a, json!({}));
    let plain = svg(&mut a, &sel);
    let before = a.gantt;
    let mut seen = vec![plain.clone()];
    for p in [json!({"critical": true}), json!({"baseline": false}), json!({"overdue": false}), json!({"scale": "days"}), json!({"scale": "weeks"}), json!({"scale": "months"}), json!({"summary": "none"}), json!({"summary": "slim"}), json!({"summary": "bold"}), json!({"summary": "bold", "summaryGrey": true}), json!({"summary": "bold", "summaryProgress": false})] {
        let sel = look(&a, p.clone());
        let t = svg(&mut a, &sel);
        assert!(!seen.contains(&t), "{p} ändert nichts");
        seen.push(t);
    }
    assert_eq!(a.gantt, before, "die Ansicht selbst bleibt, wie sie ist");
    // ausdrücklich verlangt geht vor der Einstellung der App
    a.gantt.critical = true;
    let sel = look(&a, json!({"critical": false}));
    assert_eq!(svg(&mut a, &sel), plain);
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

/// Zwei Seiten; auf der ersten hängt an einem eingeklappten Punkt alles, was nur als Symbol zu sehen ist.
fn full() -> Mindfrei {
    let mut m = plan(2);
    let t = m.preorder().into_iter().find(|&i| m.nodes[i].text == "Rohbau-1").unwrap();
    m.nodes[t].note = "Beton bestellen\nzweite Zeile".into();
    m.nodes[t].link = Some("https://beispiel.example/plan".into());
    m.nodes[t].attributes.push((crate::model::COMMENT.into(), "Kim (2026-01-02): Preis prüfen".into()));
    m.nodes[t].attributes.push((crate::model::COMMENT.into(), "Alex (2026-01-03): erledigt".into()));
    let up = m.nodes[t].parent.unwrap();
    m.nodes[up].folded = true;
    let mut b = Map::new("Zweite Seite");
    b.add_child(b.root, "Nur hier");
    m.pages.push(crate::model::Page { title: "Zwei".into(), map: b });
    app(m)
}

#[test]
fn everything_means_every_view_page_and_folded_topic() {
    let mut a = full();
    let sel = Selection::from_params(&a.s, &json!({"view": "all"}), Scope::Current).unwrap();
    assert!(sel.unfold && sel.scope == Scope::All);
    // je zwei Seiten Mindmap, Gliederung, Kanban, Brainstorming; Notizen und Gantt nur für Seite 1;
    // Folien: Übersicht und je Hauptast (3 + 2)
    let all: Vec<String> = a.export_pages("svg", &sel).unwrap().into_iter().map(|b| String::from_utf8(b).unwrap()).collect();
    assert_eq!(all.len(), 2 + 2 + 1 + 1 + 2 + 2 + 5);
    let text = all.concat();
    for t in ["Rohbau-1", "Nur hier", "Beton bestellen", "zweite Zeile", "https://beispiel.example/plan", "Preis prüfen", "erledigt"] {
        assert!(text.contains(t), "{t} fehlt");
    }
    let sheets = a.drawn(&sel, true).unwrap();
    let size = |l: bool| sheets.iter().filter_map(|s| s.1).any(|s| (s.page.0 > s.page.1) == l);
    assert!(size(true) && size(false), "hoch und quer gemischt");
    let pdf = a.export_pages("pdf", &sel).unwrap();
    assert!(pdf.len() == 1 && pdf[0].starts_with(b"%PDF"));
    // nur bestimmte Ansichten
    let two = Selection::from_params(&a.s, &json!({"view": ["map", "details"]}), Scope::Current).unwrap();
    assert_eq!(a.export_pages("svg", &two).unwrap().len(), 2);
    if let Ok(dir) = std::env::var("MINDFREI_SAVE") {
        std::fs::write(format!("{dir}/alles.pdf"), &pdf[0]).unwrap();
    }
}

#[test]
fn choosing_everything_opens_all_and_views_can_be_left_out() {
    let mut a = full();
    a.backstage = Some(backstage::Page::Export);
    a.export_choice.levels = Some(1);
    a.export_choice.pick(Shown::All);
    let s = a.export_selection().unwrap();
    assert!(s.view == Shown::All && s.scope == Scope::All && s.unfold && s.levels.is_none());
    frame(&mut a);
    a.export_choice.skip = Shown::SINGLE.into_iter().filter(|v| *v != Shown::Details).collect();
    assert_eq!(a.export_selection().unwrap().views, vec![Shown::Details]);
    frame(&mut a);
    a.export_choice.skip = Shown::SINGLE.to_vec();
    assert!(a.export_selection().is_err());
    // Dokumente enthalten dann alle Seiten
    a.export_choice.skip.clear();
    let s = a.selection_for("docx").unwrap();
    assert!(s.view == Shown::Map && s.scope == Scope::All);
    a.export_choice.pick(Shown::Map);
    assert_eq!(a.export_selection().unwrap().scope, Scope::Current);
}

#[test]
fn views_without_content_say_so() {
    let mut a = app(Map::new("Leer"));
    for v in [Shown::Gantt, Shown::Details, Shown::Kanban, Shown::Brainstorm] {
        assert!(a.export_pages("pdf", &view(v)).is_err(), "{v:?}");
    }
    assert!(!a.export_pages("pdf", &view(Shown::All)).unwrap()[0].is_empty());
}

#[test]
fn long_notes_run_over_several_sheets_without_losing_a_line() {
    let mut m = Map::new("Lang");
    let a = m.add_child(m.root, "Protokoll");
    m.nodes[a].note = (1..=200).map(|i| format!("Zeile {i}.")).collect::<Vec<_>>().join("\n");
    let mut a = app(m);
    let sheets = a.drawn(&view(Shown::Details), true).unwrap();
    assert!(sheets.len() > 2, "{}", sheets.len());
    // Ausschnitte schließen lückenlos aneinander an
    let clips: Vec<(f32, f32)> = sheets
        .iter()
        .map(|(s, _)| {
            let num = |k: &str| s.split("<clipPath").nth(1).unwrap().split(&format!(" {k}=\"")).nth(1).unwrap().split('"').next().unwrap().parse::<f32>().unwrap();
            (num("y"), num("height"))
        })
        .collect();
    for w in clips.windows(2) {
        assert!((w[0].0 + w[0].1 - w[1].0).abs() < 0.1, "{clips:?}");
    }
}

#[test]
fn own_slides_keep_their_title_and_depth() {
    let mut a = app(plan(2));
    let rohbau = find(&a, "Rohbau");
    a.s.execute("slide.add", json!({"id": rohbau})).unwrap();
    a.s.execute("slide.set", json!({"index": 0, "title": "Erster Abschnitt", "levels": 0})).unwrap();
    let before = crate::mm::write(&a.s.map);
    let s = svg(&mut a, &view(Shown::Slides));
    assert!(s.contains("Erster Abschnitt") && !s.contains("Rohbau-1"));
    assert_eq!(crate::mm::write(&a.s.map), before);
}

#[test]
fn excel_gets_its_own_sheets_for_gantt_and_kanban() {
    let sheets = |b: &[u8]| {
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(b)).unwrap();
        let mut s = String::new();
        std::io::Read::read_to_string(&mut z.by_name("xl/workbook.xml").unwrap(), &mut s).unwrap();
        s
    };
    let mut a = app(plan(2));
    a.backstage = Some(backstage::Page::Export);
    a.export_cat = backstage::ExportCat::FileType;
    a.export_doc = "xlsx";
    for (v, name) in [(Shown::Gantt, "\"Gantt\""), (Shown::Kanban, "\"Kanban\""), (Shown::Map, "\"Mindmap\"")] {
        a.export_choice.pick(v);
        frame(&mut a);
        let sel = a.selection_for("xlsx").unwrap();
        assert_eq!(sel.view, v);
        assert!(sheets(&a.export_pages("xlsx", &sel).unwrap()[0]).contains(name), "{name}");
    }
    // eine Ansicht ohne eigenes Blatt ergibt die Liste
    a.export_choice.pick(Shown::Outline);
    assert_eq!(a.selection_for("xlsx").unwrap().view, Shown::Map);

    // „Als Tabelle exportieren“ in der Gantt-Ansicht: Excel, auf Wunsch CSV
    let dir = std::env::temp_dir().join(format!("mindfrei-tabelle-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for (file, magic) in [("a.xlsx", &b"PK"[..]), ("b.csv", "\u{feff}Thema".as_bytes())] {
        native::answer(Some(vec![dir.join(file)]), true);
        a.run("file.exportTasks");
        assert!(std::fs::read(dir.join(file)).unwrap().starts_with(magic), "{file}");
    }
    native::answer(None, false);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Der Hintergrund eines Designs deckt die ganze Folie, auch wenn ihr Ausschnitt nicht bei (0, 0) liegt.
#[test]
fn design_background_covers_the_whole_slide() {
    let mut a = app(plan(2));
    a.s.execute("style.design", json!({"name": "1002"})).unwrap();
    let s = String::from_utf8(a.export_pages("svg", &view(Shown::Slides)).unwrap().swap_remove(0)).unwrap();
    let num = |s: &str, k: &str| s.split(&format!(" {k}=\"")).nth(1).unwrap().split('"').next().unwrap().parse::<f32>().unwrap();
    let (w, h) = (num(&s, "width"), num(&s, "height"));
    assert!((w / h - 16.0 / 9.0).abs() < 0.02, "{w} × {h}");
    // erstes Band des Verlaufs: ab der linken oberen Ecke und so breit wie die Folie
    let band = s.split("<rect").find(|r| !r.contains("100%") && r.contains("fill=")).unwrap();
    assert!(num(band, "x").abs() < 0.1 && num(band, "y").abs() < 0.1 && (num(band, "width") - w).abs() < 1.0, "{w}: {band}");
}

#[test]
fn choosing_a_file_type_folds_the_others_away() {
    let mut p = super::buttons::Probe::new(0);
    p.app.backstage = Some(backstage::Page::Export);
    p.app.export_cat = backstage::ExportCat::FileType;
    let find = |p: &mut super::buttons::Probe, ext: &str| p.frames(vec![], 3).1.into_iter().find(|(_, t)| t.contains(ext)).map(|(r, _)| r.center());
    let click = |p: &mut super::buttons::Probe, at: Pos2| {
        p.frame(vec![egui::Event::PointerMoved(at)]);
        for pressed in [true, false] {
            p.frame(vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }]);
        }
    };
    let at = find(&mut p, "(.xlsx)").unwrap();
    click(&mut p, at);
    assert!(p.app.export_doc == "xlsx" && p.app.export_folded);
    assert!(find(&mut p, "(.docx)").is_none() && find(&mut p, "(.opml)").is_none());
    // ein Klick auf den gewählten Typ zeigt wieder alle
    let at = find(&mut p, "(.xlsx)").unwrap();
    click(&mut p, at);
    assert!(p.app.export_doc == "xlsx" && find(&mut p, "(.docx)").is_some());
    // beim nächsten Öffnen der Seite stehen auch wieder alle da
    p.app.export_folded = true;
    p.app.backstage = None;
    p.frames(vec![], 2);
    assert!(!p.app.export_folded);
}
