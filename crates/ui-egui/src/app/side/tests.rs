//! Die Seitenbereiche ändern ihre Breite nie von selbst: jede Seite, Sprache und Auswahl, Bild für Bild.

use super::*;
use crate::app::inspector::Page;

thread_local! {
    static OVER: std::cell::Cell<f32> = const { std::cell::Cell::new(0.0) };
}

/// Wie weit der Inhalt eines Bereichs rechts übersteht; gemerkt wird der größte Wert.
pub(super) fn note_overflow(by: f32) {
    OVER.set(OVER.get().max(by));
}

fn frame(app: &mut Mindfrei) -> Rect {
    frame_with(app, vec![])
}

fn frame_with(app: &mut Mindfrei, events: Vec<egui::Event>) -> Rect {
    let ctx = app.ctx.clone().unwrap();
    let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1360.0, 900.0))), events, ..Default::default() };
    let mut out = ctx.run_ui(input, |ui| app.frame_ui(ui));
    out.textures_delta.clear();
    app.dev.center.expect("Arbeitsfläche")
}

/// Arbeitsfläche, sobald nichts mehr gleitet
fn settled(app: &mut Mindfrei) -> Rect {
    for _ in 0..4 {
        frame(app);
    }
    frame(app)
}

/// Punkt mit allem, was das Eigenschaftsfenster zeigen kann, in der Sprache `lang`.
fn start(lang: &'static str) -> Mindfrei {
    let mut m = Map::new("Mitte");
    let a = m.add_child(m.root, "Ein Punkt mit einem ziemlich langen Text, der nirgends in eine Zeile passt");
    m.add_child(m.root, "B");
    let mut app = crate::app::headless::app(m);
    crate::i18n::set(Some(lang));
    let ctx = app.ctx.clone().unwrap();
    crate::app::inspector::open_all(&ctx);
    app.exec("arrow.add", json!({"from": app.s.map.root, "to": a}));
    app.exec("node.set", json!({"id": a, "link": "https://example.org/ein/langer/pfad/der/nicht/passt"}));
    app.exec("node.task", json!({"id": a, "start": "2026-12-01", "end": "2026-12-24", "owner": "Name", "progress": 100}));
    app.exec("node.boundary", json!({"id": a, "color": "#9ad7d3"}));
    app.exec("node.icon", json!({"id": a, "icon": "idea"}));
    let n = &mut app.s.map.nodes[a];
    n.summary = Some("Zusammenfassung".into());
    n.callout = Some("Callout".into());
    app.sel_arrow = None;
    app.show_panel = true;
    app.pane_page = Page::Content;
    app.s.sel = a;
    app
}

/// Zieht den Rand an der Stelle `x` um `by` nach rechts, wie mit der Maus.
fn drag_edge(app: &mut Mindfrei, x: f32, by: f32) -> Rect {
    let at = |x: f32| pos2(x, 600.0);
    let button = |x: f32, pressed| egui::Event::PointerButton { pos: at(x), button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    frame_with(app, vec![egui::Event::PointerMoved(at(x))]);
    frame_with(app, vec![button(x, true)]);
    for i in 1..=4 {
        frame_with(app, vec![egui::Event::PointerMoved(at(x + by * i as f32 / 4.0))]);
    }
    frame_with(app, vec![button(x + by, false)]);
    frame_with(app, vec![egui::Event::PointerMoved(pos2(400.0, 600.0))]);
    settled(app)
}

/// Jede Seite in jeder Sprache: gleich breit in jedem Bild, und nichts steht über. `narrow` zieht die
/// Leiste vorher so schmal, wie es geht.
fn every_page(pixels: f32, narrow: bool) {
    let mut bad = vec![];
    for lang in crate::i18n::languages() {
        let mut app = start(lang.code);
        app.ctx.clone().unwrap().set_pixels_per_point(pixels);
        let mut width = settled(&mut app).right();
        if narrow {
            let before = width;
            width = drag_edge(&mut app, width + 3.0, 200.0).right();
            assert!(width > before + 15.0, "am Rand gezogen wird die Leiste schmaler");
        }
        let pages = Page::ALL.into_iter().chain([Page::Content, Page::Font]);
        for (page, arrow, title_block) in pages.map(|p| (p, false, false)).chain([(Page::Content, true, false), (Page::Content, false, true)]) {
            app.pane_page = page;
            app.sel_arrow = arrow.then_some(0);
            app.tb_tools = title_block;
            OVER.set(0.0);
            for i in 0..4 {
                let now = frame(&mut app).right();
                if (now - width).abs() > 0.01 {
                    bad.push(format!("{} {page:?} {arrow} {title_block} Bild {i}: {now} statt {width}", lang.code));
                    break;
                }
            }
            if OVER.get() > 0.5 {
                bad.push(format!("{} {page:?} {arrow} {title_block}: steht {} über", lang.code, OVER.get()));
            }
        }
    }
    crate::i18n::set(Some("de"));
    assert!(bad.is_empty(), "\n{}", bad.join("\n"));
}

#[test]
fn the_pane_keeps_its_width_on_every_page() {
    every_page(2.0, false);
}

#[test]
fn a_narrow_pane_keeps_its_width_on_every_page() {
    every_page(1.0, true);
}

#[test]
fn a_long_font_name_does_not_widen_the_pane() {
    for font in ["Playfair Display", "Atkinson Hyperlegible", "Lucida Calligraphy Handwriting"] {
        let mut app = start("de");
        app.s.map.style.font = Some(font.into());
        let before = settled(&mut app);
        app.pane_page = Page::Font;
        assert_eq!(before, settled(&mut app), "{font}");
        assert!(OVER.get() <= 0.5, "{font} steht {} über", OVER.get());
    }
}

/// Auch die anderen Bereiche: Folien, Suchergebnisse, Kommentare und Hilfe, mit langen Texten.
#[test]
fn the_other_panes_keep_their_width() {
    type Open = fn(&mut Mindfrei);
    let panes: [(&str, Open); 4] = [
        ("Folien", |a| a.slides.open = true),
        ("Suche", |a| {
            a.run("find.open");
            a.search = "Punkt".into();
            a.run_search();
        }),
        ("Kommentare", |a| {
            a.exec("node.comment", json!({"id": a.s.sel, "text": "EinSehrLangesWortOhneLeerzeichenDasNirgendsUmbrechenKann".repeat(3), "author": "Ein ziemlich langer Name"}));
            a.review.comments = true;
        }),
        ("Hilfe", |a| a.manual.open = true),
    ];
    let mut bad = vec![];
    for (name, open) in panes {
        for lang in crate::i18n::languages() {
            let mut app = start(lang.code);
            app.show_panel = false;
            let empty = settled(&mut app).width();
            open(&mut app);
            let mut first = settled(&mut app);
            assert!(first.width() < empty - 100.0, "{name} ist offen");
            // so schmal wie möglich ziehen
            let left = first.left() > 100.0;
            let (edge, by) = if left { (first.left() - 3.0, -300.0) } else { (first.right() + 3.0, 300.0) };
            let wide = first.width();
            first = drag_edge(&mut app, edge, by);
            assert!(first.width() > wide + 10.0, "{name} lässt sich schmaler ziehen");
            OVER.set(0.0);
            for _ in 0..10 {
                let now = frame(&mut app);
                if now != first {
                    bad.push(format!("{name} {}: {now:?} statt {first:?}", lang.code));
                    break;
                }
            }
            if OVER.get() > 0.5 {
                bad.push(format!("{name} {}: steht {} über", lang.code, OVER.get()));
            }
        }
    }
    crate::i18n::set(Some("de"));
    assert!(bad.is_empty(), "\n{}", bad.join("\n"));
}
