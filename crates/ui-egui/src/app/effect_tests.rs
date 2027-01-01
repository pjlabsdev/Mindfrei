//! Schaltflächen und Befehle tun das Richtige, auch in ungewohnten Lagen: große Map, nichts oder
//! eine Beziehung ausgewählt, mehrere Punkte, Bereich „Datei“ offen.

use super::buttons::{all_tabs, each, topmost, Probe};
use super::*;

fn key(key: Key) -> egui::Event {
    egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }
}

/// Lage eines Punkts auf dem Bildschirm; `None`, wenn er gerade nicht gezeichnet wird.
fn on_screen(p: &Probe, id: NodeId) -> Option<Rect> {
    let r = &p.app.last_layout.as_ref()?.get(id)?.rect;
    let o = p.app.canvas_rect?.center() + p.app.pan;
    Some(Rect::from_min_size(o + vec2(r.x, r.y) * p.app.zoom, vec2(r.w, r.h) * p.app.zoom))
}

fn choose(p: &mut Probe, ids: &[NodeId]) {
    p.app.s.sel = ids[0];
    p.app.multi = ids[1..].iter().copied().collect();
    p.app.deselected = None;
    p.app.sel_arrow = None;
    p.app.notice = None;
}

/// Map mit 200 Punkten, ausgewählt ist einer weit außerhalb des Bildes. Kopiert ist ein Punkt.
fn far_away(p: &mut Probe) {
    let mut m = Map::new("Mitte");
    let main: Vec<_> = (0..40).map(|i| m.add_child(m.root, &format!("Ast {i}"))).collect();
    for &b in &main {
        (0..4).for_each(|i| {
            m.add_child(b, &format!("Unterpunkt {i}"));
        });
    }
    let last = m.nodes[main[39]].children[3];
    p.app.s = Session::new(m);
    p.app.s.execute("edit.copy", json!({"id": last})).unwrap();
    p.app.s.sel = last;
    (p.app.zoom, p.app.pan) = (1.0, Vec2::ZERO);
}

/// Aus einer großen Map ist nur ein Ausschnitt zu sehen: Die Ansicht kommt zum neuen Punkt mit.
#[test]
fn a_new_topic_comes_into_view() {
    type Act = fn(&mut Mindfrei);
    let mut acts: Vec<(&str, Act)> = vec![
        ("eigenes einfügen", |a| a.paste_text(None)),
        ("fremden Text einfügen", |a| a.paste_foreign("eins\nzwei".into(), "outline", true)),
    ];
    // jeder Befehl, der einen Punkt anlegt und auswählt
    let mut ids = Vec::new();
    for (_, id, ..) in chrome::COMMANDS.iter() {
        let mut p = Probe::undrawn(0);
        far_away(&mut p);
        let n = p.app.s.map.nodes.len();
        p.app.run(id);
        // „Neue Aufgabe“ wechselt in die Gantt-Ansicht, dort rollt die Zeile ins Bild
        if p.app.s.map.nodes.len() > n && p.app.s.sel >= n && p.app.view == View::Map {
            ids.push(*id);
        }
    }
    native::take_requests();
    assert!(["node.child", "node.sibling", "node.before", "node.main", "node.floating", "edit.duplicate"].iter().all(|i| ids.contains(i)), "{ids:?}");
    acts.extend(ids.iter().map(|&id| (id, (|_| ()) as Act)));
    let mut bad = Vec::new();
    for (name, act) in acts {
        let mut p = Probe::new(0);
        far_away(&mut p);
        p.still();
        let area = p.app.canvas_rect.unwrap();
        assert!(!on_screen(&p, p.app.s.sel).is_some_and(|r| area.intersects(r)), "{name}: die Map ist zu klein für den Versuch");
        let n = p.app.s.map.nodes.len();
        if ids.contains(&name) { p.app.run(name) } else { act(&mut p.app) }
        p.still();
        assert!(p.app.s.sel >= n, "{name}: der neue Punkt ist ausgewählt");
        if !on_screen(&p, p.app.s.sel).is_some_and(|r| area.contains_rect(r)) {
            bad.push(name);
        }
    }
    assert!(bad.is_empty(), "nicht im Bild: {bad:?}");
}

/// Ausgewählt ist die Beziehung: Tasten und Befehle treffen sie, nie den Punkt dahinter.
#[test]
fn a_chosen_relation_protects_the_topics() {
    for by_key in [true, false] {
        let mut p = Probe::new(0);
        p.app.pick_arrow(0);
        p.frames(vec![], 3);
        let map = p.app.s.map.clone();
        p.frames(vec![egui::Event::Text("x".into())], 3);
        assert!(p.app.edit.is_none() && p.app.s.map == map, "Tippen ändert keinen Punkt");
        if by_key {
            p.frames(vec![key(Key::Delete)], 3);
        } else {
            p.app.run("node.delete");
        }
        assert!(p.app.s.map.arrows.is_empty(), "die Beziehung ist weg");
        assert_eq!(p.app.s.map.preorder(), map.preorder(), "alle Punkte sind noch da");
        assert_eq!(p.app.s.undo.len(), 1);
        p.app.run("edit.undo");
        assert_eq!(p.app.s.map.arrows, map.arrows);
    }
}

/// Mehrere Punkte auf einmal: ein Klick, ein Schritt im Verlauf.
#[test]
fn several_topics_are_one_step() {
    // Format übertragen
    let mut p = Probe::new(0);
    p.app.s.execute("node.font", json!({"id": 5, "bold": true})).unwrap();
    choose(&mut p, &[5]);
    p.app.run("format.copy");
    let steps = p.app.s.undo.len();
    choose(&mut p, &[3, 4, 6]);
    p.app.run("format.paste");
    assert_eq!([3, 4, 6].map(|i: NodeId| p.app.s.map.nodes[i].bold), [true; 3]);
    assert_eq!(p.app.s.undo.len(), steps + 1);
    // Folien
    choose(&mut p, &[3, 4]);
    p.app.run("slide.add");
    assert_eq!(mindfrei_core::slides::slides(&p.app.s.map).len(), 2);
    assert_eq!(p.app.s.undo.len(), steps + 2);
    // Bilder
    let picture = headless::sample_picture();
    let steps = vec![("node.image", json!({"id": 3, "file": picture})), ("node.image", json!({"id": 4, "file": picture}))];
    assert!(p.app.exec_steps("Bilder", steps).is_some());
    choose(&mut p, &[3, 4]);
    let steps = p.app.s.undo.len();
    p.app.run("image.shadow");
    assert!(p.app.is_on("image.shadow"));
    choose(&mut p, &[4]);
    assert!(p.app.is_on("image.shadow"), "auch das zweite Bild hat einen Schatten");
    choose(&mut p, &[3, 4]);
    p.app.run("image.remove");
    assert!([3, 4].iter().all(|&i: &NodeId| p.app.s.map.nodes[i].image.is_none()));
    assert_eq!(p.app.s.undo.len(), steps + 2);
}

/// Nach einem Klick ins Leere wirken Befehle für die ganze Map; ausgewählt wird dabei nichts.
#[test]
fn commands_for_the_map_select_nothing() {
    for id in ["view.collapseAll", "font.allBigger", "style.numbering", "layout.tree", "paper.A4", "view.fit", "page.add"] {
        let mut p = Probe::new(0);
        p.app.deselect();
        let map = p.app.s.map.clone();
        p.app.run(id);
        p.frames(vec![], 3);
        assert!(p.app.s.map != map || id == "view.fit", "{id}: {:?}", p.app.notice);
        assert!(p.app.nothing_selected(), "{id}");
    }
}

/// „2 Punkte geändert“ steht nur da, wenn sich etwas geändert hat.
#[test]
fn nothing_changed_is_never_called_changed() {
    let mut p = Probe::new(0);
    choose(&mut p, &[3, 4]);
    p.app.run("node.bold");
    assert_eq!(p.app.status, "2 Punkte geändert");
    p.app.status = String::new();
    let steps = p.app.s.undo.len();
    p.app.exec_sel("node.font", json!({"bold": true}));
    assert_eq!((p.app.status.as_str(), p.app.s.undo.len()), ("", steps));
}

/// Der Verlauf ist voll: Ob ein Befehl etwas geändert hat, merkt die App trotzdem.
#[test]
fn a_full_history_still_counts_changes() {
    let mut p = Probe::new(0);
    while p.app.s.undo.len() < mindfrei_core::engine::MAX_UNDO {
        p.app.s.execute("node.font", json!({"id": 3, "italic": p.app.s.undo.len().is_multiple_of(2)})).unwrap();
    }
    choose(&mut p, &[4]);
    p.app.deselect();
    p.app.exec("node.font", json!({"id": p.app.s.sel, "underline": true}));
    assert_eq!(p.app.s.undo.len(), mindfrei_core::engine::MAX_UNDO);
    assert!(!p.app.nothing_selected(), "der geänderte Punkt ist wieder ausgewählt");
    p.app.pick_arrow(0);
    p.app.run("node.delete");
    assert!(p.app.s.map.arrows.is_empty() && p.app.sel_arrow.is_none());
}

/// Gantt › Heute: Liegt der ganze Plan vor oder nach heute, sagt ein Hinweis das, statt nichts zu tun.
#[test]
fn today_outside_the_plan_is_told() {
    for (year, why) in [(1990, "Der ganze Plan liegt vor dem heutigen Tag."), (2190, "Der ganze Plan liegt nach dem heutigen Tag.")] {
        let mut p = Probe::new(0);
        for n in &mut p.app.s.map.nodes {
            for key in ["Start", "Ende"] {
                if n.attr(key).is_some() {
                    n.set_attr(key, Some(&format!("{year}-0{}-01", if key == "Start" { 1 } else { 2 })));
                }
            }
        }
        p.app.view = View::Gantt;
        p.frames(vec![], 3);
        p.app.run("view.ganttGoToday");
        p.frames(vec![], 2);
        assert_eq!(p.app.notice.as_ref().map(|n| n.why.as_str()), Some(why));
    }
}

/// Neue Seitenränder zeigen das Blatt, sonst sähe man sie erst beim Drucken.
#[test]
fn new_margins_show_the_sheet() {
    let mut p = Probe::new(0);
    p.app.run("page.margins.wide");
    let ps = p.app.s.map.style.page.as_deref().map(crate::page::PageSetup::decode).unwrap();
    assert!(ps.canvas, "{ps:?}");
}

/// Die Eingabetaste auf einer ausgegrauten Hauptschaltfläche sagt, was noch fehlt.
#[test]
fn enter_on_a_grey_main_button_says_why() {
    let mut p = Probe::new(0);
    p.app.run("file.protect");
    p.frames(vec![], 3);
    p.app.notice = None;
    p.frames(vec![key(Key::Enter)], 3);
    assert!(p.app.password_dlg.is_some());
    assert_eq!(p.app.notice.as_ref().map(|n| n.why.as_str()), Some("Zuerst ein Kennwort eingeben."));
}

/// Aus Titelleiste und Mac-Menü läuft jeder Befehl auch, während der Bereich „Datei“ offen ist.
/// Ändert er die Map oder öffnet er ein Fenster, macht der Bereich Platz; dahinter sähe man nichts.
#[test]
fn nothing_happens_behind_the_file_area() {
    let mut bad = Vec::new();
    for (_, id, ..) in chrome::COMMANDS.iter() {
        let mut p = Probe::undrawn(0);
        p.app.backstage = Some(backstage::Page::Info);
        let (map, view) = (p.app.s.map.clone(), p.app.view);
        p.app.run(id);
        let hidden = p.app.s.map != map || p.app.view != view || p.app.modal_open() || p.app.palette.is_some() || p.app.present.is_some() || p.app.edit.is_some();
        if hidden && p.app.backstage.is_some() {
            bad.push(*id);
        }
    }
    native::take_requests();
    assert!(bad.is_empty(), "wirkt unsichtbar: {bad:?}");
}

/// Fenster, die ein Klick im Bereich „Datei“ öffnet, sind auch zu sehen.
#[test]
fn windows_from_the_file_area_are_seen() {
    let file = std::env::temp_dir().join(format!("mindfrei-fenster-{}.mm", std::process::id()));
    let page = |page| {
        let mut p = Probe::new(0);
        p.app.s.save_over(file.clone()).unwrap();
        // hoch genug, dass nichts von der Seite unter dem Rand liegt
        p.size.y = 1600.0;
        p.app.backstage = Some(page);
        p.frames(vec![], 4);
        p
    };
    let mut p = page(backstage::Page::Info);
    p.press("Versionen …");
    assert!(p.shows("Noch keine Versionen."), "{:?}", p.app.backstage);
    let mut p = page(backstage::Page::Export);
    p.press("Dateityp ändern");
    p.press("Stapelexport …");
    assert!(p.shows("Dateien wählen …"));
    // Befehlssuche in der Titelleiste
    let mut p = page(backstage::Page::Home);
    p.frames(vec![egui::Event::Key { key: Key::Q, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::ALT }], 3);
    assert!(p.app.palette.is_some() && p.app.backstage.is_none());
    let _ = std::fs::remove_file(file);
}

/// Befehlssuche nur mit Tasten: Pfeile wandern durch Liste und Text, Eingabe führt aus.
#[test]
fn the_command_search_works_with_arrows() {
    let press = |p: &mut Probe, key, modifiers| _ = p.frames(vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }], 3);
    let mut p = Probe::new(0);
    press(&mut p, Key::Q, Modifiers::ALT);
    p.frames(vec![egui::Event::Text("ansicht".into())], 3);
    for key in [Key::ArrowDown, Key::ArrowDown, Key::ArrowUp, Key::ArrowLeft, Key::ArrowRight] {
        press(&mut p, key, Modifiers::NONE);
        assert_eq!(p.app.palette.as_deref(), Some("ansicht"), "{key:?} schließt die Suche");
    }
    let sel = p.ctx.data(|d| d.get_temp::<usize>(egui::Id::unique("pj_palette_sel")));
    assert_eq!(sel, Some(1));
    press(&mut p, Key::Enter, Modifiers::NONE);
    assert!(p.app.palette.is_none());
}

/// Nichts liegt über einer Schaltfläche, kein Rollbalken und kein Nachbar: Ein Klick auf ihre
/// Mitte trifft sie.
#[test]
fn nothing_covers_a_button() {
    let mut jobs: Vec<(String, Box<dyn Fn() -> Probe + Sync>)> = Vec::new();
    jobs.extend(all_tabs().map(|t| (format!("Register {}", ribbon::tab_label(t)), Box::new(move || Probe::new(t)) as Box<dyn Fn() -> Probe + Sync>)));
    jobs.extend(surfaces::SURFACES.iter().map(|&(n, f)| (n.to_string(), Box::new(move || surfaces::start(f)) as Box<dyn Fn() -> Probe + Sync>)));
    let bad = each(&jobs, |(name, start)| {
        let mut p = start();
        p.still();
        let (_, texts) = p.frames(vec![], 1);
        let mut out = Vec::new();
        for t in p.targets().into_iter().filter(|t| p.on_top(t)).collect::<Vec<_>>() {
            let hit = p.hit(t.rect.center());
            // ein Untermenü, das beim Darüberfahren aufging, darf sie verdecken
            let still = |p: &Probe| p.on_top(&t) && p.targets().iter().any(|n| n.rect == t.rect && n.layer == t.layer);
            // auf langsamen Rechnern ist ein Bild manchmal noch nicht zur Ruhe gekommen: zweiter Blick
            let hit = if hit.contains(&t.rect) {
                hit
            } else {
                p.still();
                p.hit(t.rect.center())
            };
            if !hit.contains(&t.rect) && still(&p) {
                out.push(format!("{name}: {} {:?}, stattdessen {hit:?}", p.name_of(&t, &texts), t.rect));
            }
        }
        out
    });
    assert!(bad.is_empty(), "{bad:#?}");
}

/// Im Menüband steht in keiner Sprache und bei keiner Breite des Fensters ein Text über dem anderen.
#[test]
fn texts_in_the_ribbon_never_overlap() {
    let jobs: Vec<(usize, &str)> = all_tabs().flat_map(|t| crate::i18n::languages().iter().map(move |l| (t, l.code))).collect();
    let bad = each(&jobs, |&(tab, lang)| {
        let mut p = Probe::new(tab);
        crate::i18n::set(Some(lang));
        let mut out = Vec::new();
        for width in [p.size.x, 1366.0, 1024.0, 760.0] {
            p.size.x = width;
            let (_, texts) = p.frames(vec![], 5);
            let texts: Vec<_> = texts.iter().filter(|(r, s)| (76.0..186.0).contains(&r.top()) && !s.trim().is_empty()).collect();
            for (i, (a, s)) in texts.iter().enumerate() {
                for (b, t) in &texts[i + 1..] {
                    let both = a.intersect(*b);
                    if both.width() > 2.0 && both.height() > 4.0 {
                        out.push(format!("{lang} {width} {}: {s:?} {a:?} und {t:?} {b:?}", ribbon::tab_label(tab)));
                    }
                }
            }
        }
        out
    });
    assert!(bad.is_empty(), "{bad:#?}");
}

/// Ein Menü ist so breit wie sein längster Eintrag, und alle Zeilen sind gleich breit.
#[test]
fn a_menu_grows_with_its_longest_entry() {
    let mut p = Probe::new(ribbon::TB_TAB);
    crate::i18n::set(Some("fr"));
    p.press("Chaque feuille");
    let (_, texts) = p.frames(vec![], 1);
    let rows = ["Sur chaque feuille", "Seulement sur la première feuille", "Seulement sur la dernière feuille"].map(|name| {
        let (text, _) = texts.iter().rev().find(|t| t.1 == name).unwrap_or_else(|| panic!("„{name}“ fehlt"));
        let row = topmost(&p.targets(), text.center()).unwrap_or_else(|| panic!("keine Zeile für „{name}“")).rect;
        assert!(text.right() + 8.0 < row.right(), "„{name}“: Text bis {}, Zeile {row:?}", text.right());
        row
    });
    assert!(rows.iter().all(|r| r.x_range() == rows[0].x_range()), "{rows:?}");
}

/// Steht in der gewählten Version dasselbe wie in der Map, sagt das ein Hinweis; das Fenster bleibt
/// für eine andere offen.
#[test]
fn restoring_the_same_version_says_so() {
    let mut p = Probe::new(1);
    let dir = std::env::temp_dir().join(format!("mindfrei-gleiche-version-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    p.app.s.save_over(dir.join("Plan.mm")).unwrap();
    p.app.s.execute("file.backup", json!({})).unwrap();
    p.app.run("file.versions");
    let steps = p.app.s.undo.len();
    p.press("Wiederherstellen");
    assert!(p.shows("Die Map ist schon auf diesem Stand."));
    assert_eq!(p.app.s.undo.len(), steps, "kein leerer Schritt");
    assert!(p.shows("Wiederherstellen"));
    p.app.exec("node.edit", json!({"id": 1, "newText": "ganz neu"})).unwrap();
    p.press("Wiederherstellen");
    assert_ne!(p.app.s.map.nodes[1].text, "ganz neu");
    assert!(!p.shows("Wiederherstellen"));
    let _ = std::fs::remove_dir_all(dir);
}

/// Rückgängig und Wiederholen führen wie in Word an die Stelle, an der sich etwas ändert.
#[test]
fn undo_leads_to_the_change() {
    for (cmd, back, again) in [
        ("node.bold", "Unterpunkt 3", "Unterpunkt 3"),
        ("node.case.upper", "Unterpunkt 3", "UNTERPUNKT 3"),
        ("node.delete", "Unterpunkt 3", "Ast 39"),
        ("node.outdent", "Unterpunkt 3", "Unterpunkt 3"),
        ("node.up", "Unterpunkt 3", "Ast 39"),
        ("edit.duplicate", "Unterpunkt 3", "Unterpunkt 3"),
    ] {
        for view in [View::Map, View::Outline] {
            let mut p = Probe::new(0);
            far_away(&mut p);
            p.app.view = view;
            p.still();
            let main = p.app.s.map.nodes[p.app.s.sel].parent.unwrap();
            p.app.run(cmd);
            p.still();
            for (step, want) in [("edit.undo", back), ("edit.redo", again)] {
                p.app.pick_topic(p.app.s.map.root);
                p.app.multi.clear();
                (p.app.zoom, p.app.pan) = (1.0, Vec2::ZERO);
                p.still();
                p.app.run(step);
                p.still();
                let sel = p.app.s.sel;
                let n = &p.app.s.map.nodes[sel];
                assert_eq!(n.text, want, "{cmd} {step}");
                assert!(sel == main || n.parent == Some(main) || cmd == "node.outdent", "{cmd} {step}: der richtige Ast");
                assert_eq!(p.app.targets().len(), 1);
                if view == View::Map {
                    assert!(p.app.canvas_rect.unwrap().contains_rect(on_screen(&p, sel).unwrap()), "{cmd} {step}: im Bild");
                }
            }
        }
    }
}

/// Wer an der geänderten Stelle steht, behält seine Auswahl; mehrere Punkte kommen gemeinsam zurück.
#[test]
fn undo_keeps_or_restores_the_selection() {
    let mut p = Probe::undrawn(0);
    far_away(&mut p);
    let all = p.app.s.map.nodes[p.app.s.map.root].children.clone();
    choose(&mut p, &[all[2], all[4]]);
    p.app.run("node.italic");
    p.app.run("edit.undo");
    assert_eq!(p.app.targets(), [all[2], all[4]]);
    choose(&mut p, &[all[4], all[2]]);
    p.app.run("node.delete");
    choose(&mut p, &[all[9]]);
    p.app.run("edit.undo");
    let mut got = p.app.targets();
    got.sort();
    assert_eq!(got, [all[2], all[4]], "die Äste, nicht ihre Unterpunkte");
    // was die ganze Map betrifft, lässt die Auswahl stehen
    choose(&mut p, &[all[9]]);
    for id in ["design.Modern", "view.collapseAll"] {
        p.app.run(id);
        p.app.run("edit.undo");
    }
    assert_eq!(p.app.targets(), [all[9]]);
}

/// Nach dem Rückgängigmachen ist wie in Word wieder ausgewählt, was vorher ausgewählt war: der Punkt
/// statt des Themas darüber, die Beziehung, die Zellen. Das gilt auch nach Wiederholen und noch einmal zurück.
#[test]
fn undo_picks_what_was_picked_before() {
    let pick = |p: &Probe| {
        let mut all = p.app.targets();
        all.sort();
        (all, p.app.picked_arrow(), p.app.cell_cursor().map(|c| (c.id, c.anchor, c.head)))
    };
    for cmd in ["node.sibling", "node.child", "node.before", "node.sticky", "node.floating", "edit.duplicate", "node.delete", "view.collapseAll", "arrow.delete", "arrow.reverse", "table.deleteCols", "table.colLeft", "table.mergeCells", "table.deleteTable"] {
        let mut p = Probe::new(0);
        far_away(&mut p);
        let (at, main) = (p.app.s.sel, p.app.s.map.nodes[p.app.s.map.root].children[3]);
        p.app.s.execute("arrow.add", json!({"from": at, "to": main})).unwrap();
        if cmd.starts_with("table.") {
            p.app.s.execute("node.table", json!({"id": at, "cells": [["a", "1", "x"], ["b", "2", "y"], ["c", "3", "z"]]})).unwrap();
            p.app.select_cells(at, (1, 0), (1, 1));
        } else if cmd.starts_with("arrow.") {
            p.app.pick_arrow(0);
        } else {
            let next = p.app.s.map.nodes[p.app.s.map.nodes[at].parent.unwrap()].children[1];
            let ids = [at, next];
            choose(&mut p, if cmd == "node.delete" { &ids } else { &ids[..1] });
        }
        p.still();
        let (was, steps) = (pick(&p), p.app.s.undo.len());
        p.app.run(cmd);
        p.still();
        p.app.commit_edit();
        for round in 1..=2 {
            let n = p.app.s.undo.len() - steps;
            assert!(n > 0, "{cmd}");
            (0..n).for_each(|_| p.app.run("edit.undo"));
            p.still();
            assert_eq!(pick(&p), was, "{cmd}, zum {round}. Mal zurück");
            (0..n).for_each(|_| p.app.run("edit.redo"));
            p.still();
        }
    }
    // ein Thema auf der leeren Fläche: danach ist wieder nichts ausgewählt
    let mut p = Probe::new(0);
    p.app.deselect();
    p.still();
    p.app.run("node.floating");
    p.still();
    p.app.commit_edit();
    while !p.app.s.undo.is_empty() {
        p.app.run("edit.undo");
    }
    p.still();
    assert!(p.app.nothing_selected());
    // was anderswo geschah (etwa über MCP), zeigt die Ansicht weiter dort
    let mut p = Probe::new(0);
    far_away(&mut p);
    let main = p.app.s.map.nodes[p.app.s.map.root].children[3];
    p.still();
    p.app.exec("node.set", json!({"id": main, "background": "#ffcc00"}));
    p.app.run("edit.undo");
    assert_eq!(p.app.targets(), [main]);
}

/// Andere Anordnung, andere Abstände, losgelöst: Der ausgewählte Punkt bleibt auch in einer großen Map im
/// Bild, und wenn es geht, an seiner Stelle und so groß wie zuvor.
#[test]
fn the_chosen_topic_stays_in_view() {
    let mut bad = Vec::new();
    for id in ["style.spacing.0.7", "style.spacing.1.4", "layout.org", "layout.kind.radial", "direction.left", "paper.none", "node.detach", "layout.balance"] {
        for (branch, leaf) in [(39, 3), (0, 0), (20, 1)] {
            let mut p = Probe::new(0);
            far_away(&mut p);
            let m = &p.app.s.map;
            let at = m.nodes[m.nodes[m.root].children[branch]].children[leaf];
            p.still();
            p.app.go_to(at);
            p.still();
            let (was, zoom) = (on_screen(&p, at).unwrap(), p.app.zoom);
            assert!(p.app.canvas_rect.unwrap().contains_rect(was), "{id}: vorher im Bild");
            p.app.run(id);
            p.still();
            let now = on_screen(&p, at).unwrap();
            let held = !id.starts_with("style.spacing") || now.center().distance(was.center()) < 2.0 && p.app.zoom == zoom;
            if !p.app.canvas_rect.unwrap().contains_rect(now) || !held {
                bad.push((id, branch, was, now));
            }
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}

/// Ein Bereich öffnet sich neben der Tafel: Die ausgewählte Karte am Rand rückt mit ins Bild.
#[test]
fn the_chosen_card_stays_in_view_beside_a_pane() {
    for (view, pane) in [("view.brainstorm", "view.filter"), ("view.brainstorm", "view.slides"), ("view.kanban", "view.slides")] {
        let mut p = Probe::new(0);
        far_away(&mut p);
        let m = &p.app.s.map;
        let at = m.nodes[m.nodes[m.root].children[30]].children[1];
        p.app.run(view);
        p.still();
        p.app.go_to(at);
        p.still();
        assert!(p.app.board.held, "{view}: vorher im Bild");
        p.app.run(pane);
        p.still();
        assert!(p.app.board.held, "{view} neben {pane}");
    }
}

/// Wer die Ansicht wechselt, sieht dort den ausgewählten Punkt und nicht den Anfang.
#[test]
fn another_view_opens_at_the_chosen_topic() {
    for view in ["view.gantt", "view.kanban", "view.brainstorm"] {
        for from in ["view.map", "view.outline"] {
            let mut p = Probe::new(0);
            far_away(&mut p);
            let m = &mut p.app.s.map;
            for i in m.preorder() {
                m.nodes[i].set_attr("Start", Some("2026-01-05"));
                m.nodes[i].set_attr("Ende", Some("2026-01-09"));
            }
            let at = m.nodes[m.nodes[m.root].children[25]].children[1];
            m.nodes[at].text = "Quarzuhr".into();
            p.app.run(from);
            p.still();
            p.app.go_to(at);
            p.still();
            p.app.run(view);
            p.still();
            let seen = match view {
                // links neben dem Plan stehen die Namen
                "view.gantt" => p.frames(vec![], 1).1.iter().any(|(r, t)| t == "Quarzuhr" && r.left() < 300.0 && r.top() > 150.0 && r.bottom() < p.size.y),
                _ => p.app.board.held,
            };
            assert!(seen, "{from}, dann {view}");
        }
    }
}

/// Weggeblättert und zurück: In jeder Ansicht ist derselbe Punkt ausgewählt wie vorher.
#[test]
fn a_page_keeps_its_chosen_topic_in_every_view() {
    for view in ["view.map", "view.outline", "view.gantt", "view.kanban", "view.brainstorm"] {
        let mut p = Probe::new(0);
        p.app.exec("page.add", json!({"copy": true}));
        p.app.exec("page.switch", json!({"index": 0}));
        p.app.run(view);
        p.still();
        // im Gantt-Plan steht nur, was einen Termin hat
        p.app.go_to(5);
        p.still();
        for id in ["page.next", "page.prev"] {
            p.app.run(id);
            p.still();
        }
        assert_eq!((p.app.s.map.page_index, p.app.s.sel), (0, 5), "{view}");
        assert!(p.app.center_on.is_none(), "{view}: der Punkt ist zu sehen");
    }
}

/// Führt ein Befehl vom Schriftkopf zu einem Punkt oder in eine Tabelle, schließen sich die Werkzeuge des
/// Schriftkopfs wie nach einem Klick dorthin. Was an der Auswahl nichts ändert, lässt sie offen.
#[test]
fn a_command_leads_out_of_the_title_block() {
    use crate::app::ribbon::{TB_TAB, TD_TAB};
    let open = || {
        let mut p = Probe::new(0);
        p.app.go_to(3);
        p.still();
        p.app.open_title_block(None);
        p.still();
        assert!(p.app.tb_tools && p.app.ribbon_tab == TB_TAB);
        p
    };
    for id in ["node.child", "node.sibling", "node.edit", "edit.duplicate", "node.home", "table.quick.list"] {
        let mut p = open();
        p.app.run(id);
        p.still();
        assert!(!p.app.tb_tools && p.app.ribbon_tab != TB_TAB, "{id}");
        if id == "table.quick.list" {
            assert!(p.app.ribbon_tab == TD_TAB && p.app.cell_cursor().is_some(), "{id}: Tabellenwerkzeuge");
        }
    }
    for id in ["view.zoomIn", "node.bold", "page.add", "edit.undo"] {
        let mut p = open();
        p.app.run(id);
        p.still();
        assert!(p.app.tb_tools, "{id}");
    }
}

/// Rechtsklick auf einen von mehreren markierten Punkten: Alle bleiben markiert, und was nur einen Punkt
/// betrifft (Notiz, Kommentar, Link), gilt dem angeklickten.
#[test]
fn a_right_click_keeps_the_marks_and_means_the_clicked_topic() {
    for view in ["view.map", "view.outline", "view.gantt", "view.kanban", "view.brainstorm"] {
        let mut p = Probe::new(0);
        for i in [3, 4] {
            p.app.s.map.nodes[i].set_attr("Start", Some("2026-01-05"));
            p.app.s.map.nodes[i].set_attr("Ende", Some("2026-01-15"));
        }
        p.app.run(view);
        choose(&mut p, &[3, 4, 5]);
        p.still();
        crate::app::surfaces::right_click(&mut p, "A2");
        assert!(egui::Popup::is_any_open(&p.ctx), "{view}: Menü");
        assert_eq!((p.app.s.sel, p.app.targets()), (4, vec![4, 3, 5]), "{view}");
        // auf einem anderen Punkt gilt nur er
        p.frames(vec![key(Key::Escape)], 4);
        crate::app::surfaces::right_click(&mut p, "Ast B");
        assert_eq!(p.app.targets(), [2], "{view}");
    }
}

/// Ist nichts oder nur eine Beziehung ausgewählt, ändert keine Taste einen Punkt. Jede Taste mit jeder
/// Zusatztaste; was zum Auf- und Zuklappen der ganzen Map gehört, darf wirken.
#[test]
fn no_key_changes_a_topic_when_none_is_chosen() {
    let cmd = Modifiers { ctrl: !cfg!(target_os = "macos"), ..Modifiers::COMMAND };
    let plain = |m: &Map| m.nodes.iter().map(|n| crate::model::Node { folded: false, ..n.clone() }).collect::<Vec<_>>();
    let all = [Modifiers::NONE, Modifiers::SHIFT, Modifiers::ALT, cmd, cmd | Modifiers::SHIFT, cmd | Modifiers::ALT, Modifiers::SHIFT | Modifiers::ALT, cmd | Modifiers::SHIFT | Modifiers::ALT];
    let jobs: Vec<(Modifiers, bool)> = all.into_iter().flat_map(|m| [(m, false), (m, true)]).collect();
    let bad = each(&jobs, |&(modifiers, relation)| {
        let mut bad = Vec::new();
        let mut kept: Option<Probe> = None;
        // F13 bis F35 hat kaum eine Tastatur
        for &k in Key::ALL.iter().filter(|k| !matches!(k.name().strip_prefix('F').and_then(|n| n.parse().ok()), Some(13..=35))) {
            let mut p = kept.take().unwrap_or_else(|| {
                let mut p = Probe::undrawn(0);
                p.frames(vec![], 3);
                p.app.deselect();
                if relation {
                    p.app.pick_arrow(0);
                }
                p.frames(vec![], 2);
                p
            });
            let (before, steps, status) = (plain(&p.app.s.map), p.app.s.undo.len(), p.app.status.clone());
            p.frames(vec![egui::Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers }], 2);
            p.frames(vec![egui::Event::Key { key: k, physical_key: None, pressed: false, repeat: false, modifiers }], 1);
            native::take_requests();
            // eine neue Mindmap ist ein anderes Dokument
            if p.app.s.undo.len() > steps && plain(&p.app.s.map) != before {
                bad.push(format!("{modifiers:?} {k:?}, Beziehung {relation}: {:?}", p.app.s.undo.last().map(|u| &u.0)));
            }
            let same = p.app.s.undo.len() == steps && p.app.status == status && p.app.no_topic() && p.app.picked_arrow().is_some() == relation && p.app.view == View::Map;
            if same && !p.app.modal_open() && p.app.backstage.is_none() && p.app.notice.is_none() && !egui::Popup::is_any_open(&p.ctx) {
                kept = Some(p);
            }
        }
        bad
    });
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Verschwindet ein Kontext-Register, liegt wieder das Register vorn, aus dem man kam.
#[test]
fn a_context_tab_leads_back_to_the_tab_before() {
    for from in [0, 1, ribbon::DATA_TAB] {
        for (name, open, close) in [
            ("Papierformat", (|p: &mut Probe| p.app.open_page_tools()) as fn(&mut Probe), (|p: &mut Probe| p.app.close_page_tools()) as fn(&mut Probe)),
            ("Raster", |p| p.app.open_grid_tools(), |p| p.app.close_grid_tools()),
            ("Schriftkopf", |p| p.app.open_title_block(None), |p| p.app.close_title_block()),
            ("Gantt", |p| p.app.run("view.gantt"), |p| p.app.run("view.map")),
            ("Format", |p| p.app.ribbon_tab = ribbon::PT_TAB, |p| p.app.deselect()),
        ] {
            let mut p = Probe::undrawn(0);
            p.app.ribbon_tab = from;
            p.frames(vec![], 3);
            open(&mut p);
            p.frames(vec![], 3);
            assert!(p.app.ribbon_tab >= ribbon::TABS.len(), "{name} geht auf");
            close(&mut p);
            p.frames(vec![], 3);
            assert_eq!(p.app.ribbon_tab, from, "{name}");
        }
    }
}
