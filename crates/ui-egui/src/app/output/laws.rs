//! Zufällige Mindmaps mit zufälliger Auswahl ausgegeben: Was gewählt ist, steht vollständig da, und
//! die Mindmap bleibt, wie sie war. Weitere Läufe mit OUT_SEED und OUT_COUNT.

use super::choice::{ExportChoice, PagePick, SheetChoice};
use super::*;
use crate::export::{Part, View as Shown, PER_SHEET};

fn env(k: &str, d: u64) -> u64 {
    std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d)
}

/// Text einer Zeichnung ohne Auszeichnung und Zwischenräume.
fn words(svg: &str) -> String {
    let mut out = String::new();
    let mut tag = false;
    for c in svg.chars() {
        match c {
            '<' => tag = true,
            '>' => tag = false,
            c if !tag && !c.is_whitespace() => out.push(c),
            _ => {}
        }
    }
    out.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&apos;", "'")
}

fn dated(m: &crate::model::Map, id: NodeId) -> bool {
    [crate::model::TASK_START, crate::model::TASK_END].iter().any(|k| m.nodes[id].attr(k).is_some_and(|v| !v.is_empty()))
}

/// Texte, die über `all` hinausragen.
fn outside(g: &resvg::usvg::Group, all: egui::Rect, out: &mut Vec<String>) {
    for n in g.children() {
        match n {
            resvg::usvg::Node::Group(g) => outside(g, all, out),
            resvg::usvg::Node::Text(t) => {
                let b = t.abs_bounding_box();
                let r = egui::Rect::from_min_max(pos2(b.left(), b.top()), pos2(b.right(), b.bottom()));
                if !all.contains_rect(r) {
                    out.push(format!("{} {r:?}", t.chunks().iter().map(|c| c.text()).collect::<String>()));
                }
            }
            _ => {}
        }
    }
}

/// Sehr lange Texte, Namen und Links und viele Tags an einigen Punkten.
fn stretch(m: &mut crate::model::Map, seed: u64) {
    let long = "Dreidimensionale Werkstattzeichnung mit allen Angaben zum Liefertermin ".repeat(1 + seed as usize % 3);
    for (i, n) in m.nodes.iter_mut().enumerate().filter(|(i, _)| (i + seed as usize) % 3 == 0) {
        n.text = format!("{} {i} {long}", n.text);
        n.link.get_or_insert_with(|| format!("https://example.org/{}", "pfad/".repeat(40)));
        n.attributes.retain(|(k, _)| k != crate::model::TAGS);
        n.attributes.push((crate::model::TAGS.into(), (0..30).map(|i| format!("marke{i}")).collect::<Vec<_>>().join(", ")));
        n.attributes.iter_mut().filter(|(k, _)| k == crate::model::TASK_OWNER).for_each(|(_, v)| *v = long.clone());
        n.callout = n.callout.take().map(|_| long.clone());
        n.summary = n.summary.take().or((i % 2 == 0).then(String::new)).map(|_| long.clone());
        n.boundary = n.boundary.take().or((i % 2 == 1).then(String::new)).map(|_| long.clone());
        match i % 5 {
            0 => n.formula = Some(format!("\\frac{{{}}}{{2}}", "a+b+".repeat(30))),
            1 => n.table = Some(vec![vec![long.clone(), "x".into(), long.clone()], vec![long.clone()]]),
            2 => n.icons = crate::model::icons().take(14).map(String::from).collect(),
            _ => {}
        }
    }
    for a in &mut m.arrows {
        a.label = long.clone();
    }
}

/// Ist der Punkt nicht in einem zugeklappten Ast?
fn shown(m: &crate::model::Map, id: NodeId) -> bool {
    std::iter::successors(m.nodes[id].parent, |&i| m.nodes[i].parent).all(|i| !m.nodes[i].folded)
}

fn run(seed: u64) -> Vec<String> {
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut next = |n: usize| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x >> 11) as usize % n
    };
    let other = |id: &str| crate::app::smoke::SKIP.contains(&id) || ["file.", "window.", "app.", "help."].iter().any(|p| id.starts_with(p));
    let ids: Vec<&str> = chrome::COMMANDS.iter().map(|(_, id)| *id).filter(|id| !other(id)).collect();
    let mut p = surfaces::start(|_| {});
    let kind = next(crate::templates::TEMPLATES.len());
    p.app.s = Session::new(crate::templates::template(kind));
    if next(3) == 0 {
        let extra = crate::templates::template(next(crate::templates::TEMPLATES.len()));
        p.app.exec("page.add", json!({"title": "Zweite"}));
        let old = std::mem::replace(&mut p.app.s.map, extra);
        (p.app.s.map.pages, p.app.s.map.page_index, p.app.s.map.page_title) = (old.pages, old.page_index, old.page_title);
    }
    let papers = ["A3", "A4", "A5"];
    let setup = crate::page::PageSetup {
        paper: papers[next(3)].into(),
        canvas: next(2) == 0,
        fit_one: next(3) == 0,
        fit_width: next(4) == 0,
        scale_pct: [100.0, 50.0, 25.0, 150.0][next(4)],
        margin_mm: [0.0, 10.0, 25.0][next(3)],
        header: [String::new(), "Xqz{seite}".into(), String::new()],
        ..Default::default()
    };
    p.app.exec("style.set", json!({"page": setup.encode()}));
    p.frames(vec![], 2);
    let mut said = vec![crate::templates::TEMPLATES[kind].name];
    for _ in 0..next(25) {
        let id = ids[next(ids.len())];
        let all = p.app.s.map.preorder();
        p.app.s.sel = all[next(all.len())];
        p.app.run(id);
        p.frames(vec![], 1);
        said.push(id);
    }
    p.app.commit_edit();
    if seed % 4 == 3 {
        stretch(&mut p.app.s.map, seed);
        p.app.s.checkpoint("lang");
        p.frames(vec![], 2);
        said.push("lange Texte");
    }
    let mut bad = Vec::new();
    for _ in 0..4 {
        let any = |next: &mut dyn FnMut(usize) -> usize| next(3) == 0;
        let mut c = ExportChoice { view: Some(Shown::ALL[next(Shown::ALL.len())].0), ..Default::default() };
        c.only_selected = any(&mut next);
        c.pages = [PagePick::Current, PagePick::All, PagePick::Some(vec![next(3)])][next(3)].clone();
        c.levels = any(&mut next).then(|| next(4));
        c.unfold = any(&mut next);
        c.omit = Part::ALL.iter().filter(|_| next(6) == 0).map(|q| q.0).collect();
        c.no_markup = any(&mut next);
        c.own_setup = any(&mut next);
        c.per_sheet = PER_SHEET[if any(&mut next) { next(PER_SHEET.len()) } else { 0 }];
        c.on_sheet = any(&mut next);
        p.app.backstage = Some(backstage::Page::Export);
        p.app.export_choice = c.clone();
        let state = |a: &Mindfrei| (a.s.map.clone(), a.s.revision(), a.s.dirty, a.s.sel, a.multi.clone(), a.s.undo.labels().count(), a.view);
        let before = state(&p.app);
        let mut say = |t: String| bad.push(format!("{seed}: {t}\n    {c:?}\n    nach {said:?}"));
        let count = |p: &mut buttons::Probe, sheets: SheetChoice, per: u8| {
            p.app.export_choice = ExportChoice { sheets, per_sheet: per, ..c.clone() };
            let sel = p.app.export_selection()?;
            p.app.drawn(&sel, true).map(|v| v.into_iter().flat_map(sheets::cuts).count())
        };
        let whole = count(&mut p, SheetChoice::All, 1);
        if let Ok(n) = whole {
            p.app.export_choice = ExportChoice { sheets: SheetChoice::All, per_sheet: 1, ..c.clone() };
            let sheets = p.app.export_selection().and_then(|sel| p.app.drawn(&sel, true)).unwrap_or_default();
            let heads: usize = sheets.iter().map(|(svg, _)| words(svg).matches("Xqz").count()).sum();
            let titled = p.app.s.map.style.page.as_ref().is_some_and(|t| t.contains("Xqz"));
            if !c.own_setup && heads != if titled { n } else { 0 } {
                say(format!("{n} Blätter, aber {heads} Kopfzeilen"));
            }
            for (svg, sh) in &sheets {
                let (Some(sh), Ok(tree)) = (sh, render::svg_tree(svg)) else { continue };
                let all = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(sh.page.0 * sh.cols as f32, sh.page.1 * sh.rows as f32)).expand(2.0);
                let mut out = Vec::new();
                outside(tree.root(), all, &mut out);
                if !out.is_empty() {
                    say(format!("Text neben dem Papier {all:?} {:?}: {out:?}", c.view));
                }
            }
            let (odd, even, set) = (count(&mut p, SheetChoice::Odd, 1), count(&mut p, SheetChoice::Even, 1), count(&mut p, SheetChoice::All, c.per_sheet));
            if odd != Ok(n.div_ceil(2)) || even.clone().unwrap_or(0) != n / 2 {
                say(format!("{n} Blätter, ungerade {odd:?}, gerade {even:?}"));
            }
            if set != Ok(n.div_ceil(usize::from(c.per_sheet.max(1)))) {
                say(format!("{n} Blätter, je {} auf einem: {set:?}", c.per_sheet));
            }
        }
        p.app.export_choice = c.clone();
        if let Ok(sel) = p.app.export_selection() {
            match p.app.drawn(&sel, false) {
                Ok(v) => {
                    let text: String = v.iter().map(|d| words(&d.0)).collect();
                    for d in &v {
                        if let Some(i) = ["NaN", "\"inf", "-inf\"", "-inf "].iter().find_map(|t| d.0.find(t)) {
                            say(format!("keine Zahl in der Zeichnung: {:?}", d.0.get(i.saturating_sub(60)..i + 20)));
                        }
                    }
                    if whole.is_err() {
                        say(format!("Bild geht, Blatt nicht: {whole:?}"));
                    }
                    // in der Gantt-Ansicht enden sehr lange Namen mit „…“
                    let cut = sel.view == Shown::Gantt && seed % 4 == 3;
                    if !cut && matches!(sel.view, Shown::Map | Shown::Outline | Shown::Gantt) {
                        if let Ok((m, scope)) = sel.apply(&p.app.s.map, false) {
                            for j in m.page_range(scope == export::Scope::All) {
                                let Some(page) = m.page(j) else { continue };
                                for id in page.preorder().into_iter().filter(|&i| shown(page, i) && (sel.view != Shown::Gantt || dated(page, i))) {
                                    let t: String = page.nodes[id].text.split_whitespace().collect();
                                    if !text.contains(&t) {
                                        say(format!("Seite {j}: „{t}“ fehlt"));
                                    }
                                }
                            }
                        }
                    }
                }
                Err(e) => {
                    if whole.is_ok() {
                        say(format!("Blatt geht, Bild nicht: {e}"));
                    }
                }
            }
        }
        let after = state(&p.app);
        if after != before {
            let (x, y) = (format!("{:#?}", before.0), format!("{:#?}", after.0));
            let diff: Vec<String> = x.lines().zip(y.lines()).filter(|(a, b)| a != b).take(6).map(|(a, b)| format!("{} -> {}", a.trim(), b.trim())).collect();
            say(format!("Mindmap verändert: {diff:?} {:?}", (after.0 == before.0, after.1 == before.1, (after.2, before.2), (after.3, before.3), after.4 == before.4, (after.5, before.5))));
        }
    }
    bad
}

/// Das Wasserzeichen gehört zur Folie, nicht zu den Blättern der Arbeitsfläche: einmal je Folie, ganz darauf.
#[test]
fn a_watermark_sits_on_its_slide() {
    let mut p = surfaces::start(|_| {});
    p.app.exec("style.set", json!({"page": crate::page::PageSetup { canvas: true, paper: "A5".into(), ..Default::default() }.encode()}));
    p.app.exec("style.set", json!({"watermark": "Entwurf"}));
    p.app.backstage = Some(backstage::Page::Export);
    p.app.export_choice.view = Some(Shown::Slides);
    let sel = p.app.export_selection().unwrap();
    let sheets = p.app.drawn(&sel, true).unwrap();
    assert!(sheets.len() > 1);
    for (svg, sh) in &sheets {
        assert_eq!(words(svg).matches("Entwurf").count(), 1);
        let mut out = Vec::new();
        outside(render::svg_tree(svg).unwrap().root(), egui::Rect::from_min_size(egui::Pos2::ZERO, sh.unwrap().page.into()), &mut out);
        assert!(out.is_empty(), "{out:?}");
    }
}

/// Ohne Blatt auf der Arbeitsfläche steht das Wasserzeichen trotzdem ganz auf dem Papier.
#[test]
fn a_watermark_stays_on_the_paper_without_a_sheet_on_screen() {
    let mut p = surfaces::start(|_| {});
    // etwa quadratische Map auf Querformat ohne Rand: nach ihren Maßen ragte es oben und unten hinaus
    for i in 0..14 {
        p.app.exec("node.addChild", json!({"id": 0, "text": format!("T{i}")}));
    }
    p.app.exec("style.set", json!({"watermark": "Muster"}));
    let setup = crate::page::PageSetup { paper: "A4".into(), orientation: crate::page::Orientation::Landscape, fit_one: true, margin_mm: 0.0, ..Default::default() };
    p.app.exec("style.set", json!({"page": setup.encode()}));
    p.app.backstage = Some(backstage::Page::Export);
    let sel = p.app.export_selection().unwrap();
    for (svg, sh) in &p.app.drawn(&sel, true).unwrap() {
        assert!(words(svg).contains("Muster"));
        let mut out = Vec::new();
        outside(render::svg_tree(svg).unwrap().root(), egui::Rect::from_min_size(egui::Pos2::ZERO, sh.unwrap().page.into()), &mut out);
        assert!(out.is_empty(), "{out:?}");
    }
}

/// Eine sehr lange Kopfzeile, allein oder neben anderen Teilen, bleibt auf dem Blatt.
#[test]
fn a_long_header_stays_on_the_sheet() {
    let long = "Dreidimensionale Werkstattzeichnung mit allen Angaben zum Liefertermin ".repeat(3);
    for parts in [["", &long, ""], [&long, "", "Seite {page}"], [&long, &long, &long]] {
        let mut p = surfaces::start(|_| {});
        let header = parts.map(String::from);
        let setup = crate::page::PageSetup { paper: "A4".into(), footer: header.clone(), header, ..Default::default() };
        p.app.exec("style.set", json!({"page": setup.encode()}));
        p.app.backstage = Some(backstage::Page::Export);
        let sel = p.app.export_selection().unwrap();
        for (svg, sh) in &p.app.drawn(&sel, true).unwrap() {
            assert!(words(svg).contains("Dreidimensionale"));
            let mut out = Vec::new();
            outside(render::svg_tree(svg).unwrap().root(), egui::Rect::from_min_size(egui::Pos2::ZERO, sh.unwrap().page.into()), &mut out);
            assert!(out.is_empty(), "{parts:?}: {out:?}");
        }
    }
}

#[test]
fn whatever_is_chosen_comes_out_whole() {
    let first = env("OUT_SEED", 1);
    let list: Vec<u64> = (first..first + env("OUT_COUNT", 12)).collect();
    let bad: std::sync::Mutex<Vec<String>> = Default::default();
    shots::each(&list, |&seed| {
        let r = std::panic::catch_unwind(|| run(seed)).unwrap_or_else(|_| vec![format!("{seed}: Absturz")]);
        bad.lock().unwrap().extend(r);
    });
    let bad = bad.into_inner().unwrap();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Am Blattwechsel mitten im Text steht jede Zeile nur auf ihrem Blatt, sonst fände man sie im PDF doppelt.
#[test]
fn a_line_is_on_one_sheet_only() {
    let mut p = surfaces::start(|_| {});
    p.app.s.map.nodes[0].note = (0..200).map(|i| format!("Zeile{i}.")).collect::<Vec<_>>().join("\n");
    p.app.s.checkpoint("lang");
    p.app.backstage = Some(backstage::Page::Export);
    p.app.export_choice.view = Some(Shown::Details);
    let sel = p.app.export_selection().unwrap();
    let sheets = p.app.drawn(&sel, true).unwrap();
    assert!(sheets.len() > 2, "{}", sheets.len());
    let text: String = sheets.iter().map(|s| words(&s.0)).collect();
    for i in 0..200 {
        assert_eq!(text.matches(&format!("Zeile{i}.")).count(), 1, "{i}");
    }
}
