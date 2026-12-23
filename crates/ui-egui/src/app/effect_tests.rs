//! Schaltflächen und Befehle tun das Richtige, auch in ungewohnten Lagen: große Map, nichts oder
//! eine Beziehung ausgewählt, mehrere Punkte, Bereich „Datei“ offen.

use super::buttons::{all_tabs, each, Probe};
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
        ("fremden Text einfügen", |a| a.paste_foreign("eins\nzwei".into(), false)),
    ];
    // jeder Befehl, der einen Punkt anlegt und auswählt
    let mut ids = Vec::new();
    for (_, id, ..) in chrome::COMMANDS.iter() {
        let mut p = Probe::undrawn(0);
        far_away(&mut p);
        let n = p.app.s.map.nodes.len();
        p.app.run(id);
        if p.app.s.map.nodes.len() > n && p.app.s.sel >= n {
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
            if !hit.contains(&t.rect) && still(&p) {
                out.push(format!("{name}: {} {:?}, stattdessen {hit:?}", p.name_of(&t, &texts), t.rect));
            }
        }
        out
    });
    assert!(bad.is_empty(), "{bad:#?}");
}
