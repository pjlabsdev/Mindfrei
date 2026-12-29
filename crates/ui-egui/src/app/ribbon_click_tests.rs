//! Klicks im Menüband: Format in jedem Design, offene Listen, Haupt- und Nachbarpunkt.

use super::headless::app;
use super::*;

/// Format und Eigenschaften lassen sich in jedem Design, Farbthema und Farbschema zeigen
/// (Designs ohne Regenbogen haben weniger als vier Astfarben).
#[test]
fn point_format_opens_in_every_design() {
    let mut m = Map::new("Mitte");
    let a = m.add_child(m.root, "A");
    let b = m.add_child(a, "B");
    let mut app = app(m);
    let ctx = app.ctx.clone().unwrap();
    app.show_panel = true;
    let designs: Vec<serde_json::Value> = crate::theme::designs().iter().map(|d| json!({"design": d.name})).collect();
    let themes: Vec<serde_json::Value> = app.themes.iter().map(|t| json!({"theme": t.name})).collect();
    let pals: Vec<serde_json::Value> = mindfrei_core::edraw::palettes().iter().map(|p| json!({"palette": p.name})).collect();
    let mut failed = Vec::new();
    for v in designs.iter().chain(&themes).chain(&pals) {
        if let Some(n) = v.get("design") {
            app.exec("style.design", json!({"name": n}));
        } else if let Some(n) = v.get("palette") {
            app.exec("style.palette", json!({"name": n}));
        } else {
            app.exec("style.set", v.clone());
        }
        for sel in [app.s.map.root, a, b] {
            app.s.sel = sel;
            app.deselected = None;
            app.ribbon_tab = ribbon::PT_TAB;
            let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1360.0, 800.0))), ..Default::default() };
                ctx.run_ui(input, |ui| app.frame_ui(ui)).textures_delta.clear();
            }));
            if ok.is_err() {
                failed.push(format!("{v} Punkt {sel}"));
                break;
            }
            assert_eq!(app.ribbon_tab, ribbon::PT_TAB);
        }
        if failed.len() > 3 {
            break;
        }
    }
    assert!(failed.is_empty(), "Absturz bei: {failed:?}");
}

const SCREEN: Vec2 = vec2(1360.0, 800.0);

/// Ein Bild der ganzen Oberfläche; liefert die Adressen, die dabei geöffnet werden sollten.
fn frame(app: &mut Mindfrei, mut events: Vec<egui::Event>, modifiers: Modifiers) -> Vec<String> {
    events.insert(0, egui::Event::ModifiersChanged(modifiers));
    let ctx = app.ctx.clone().unwrap();
    let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SCREEN)), events, ..Default::default() };
    let mut out = ctx.run_ui(input, |ui| app.frame_ui(ui));
    out.textures_delta.clear();
    out.platform_output
        .commands
        .iter()
        .filter_map(|c| if let egui::OutputCommand::OpenUrl(u) = c { Some(u.url.clone()) } else { None })
        .collect()
}

fn click_with(app: &mut Mindfrei, pos: Pos2, modifiers: Modifiers) -> Vec<String> {
    let button = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers };
    let mut urls = Vec::new();
    for ev in [vec![egui::Event::PointerMoved(pos)], vec![button(true)], vec![button(false)], vec![], vec![]] {
        urls.extend(frame(app, ev, modifiers));
    }
    urls
}

fn click(app: &mut Mindfrei, pos: Pos2) -> Vec<String> {
    click_with(app, pos, Modifiers::NONE)
}

/// Mitte des Textes `t` im letzten Bild (Schaltflächen im Menüband malen ihre Beschriftung selbst).
fn text_pos(app: &mut Mindfrei, t: &str) -> Option<Pos2> {
    fn find(s: &egui::Shape, t: &str) -> Option<Pos2> {
        match s {
            egui::Shape::Text(x) if x.galley.text() == t => Some(x.visual_bounding_rect().center()),
            egui::Shape::Vec(v) => v.iter().find_map(|s| find(s, t)),
            _ => None,
        }
    }
    let ctx = app.ctx.clone().unwrap();
    let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SCREEN)), ..Default::default() };
    let mut out = ctx.run_ui(input, |ui| app.frame_ui(ui));
    out.textures_delta.clear();
    out.shapes.iter().find_map(|s| find(&s.shape, t))
}

/// Das Clipart-Menü bleibt beim Wechseln der Gruppe und beim Einfügen offen.
#[test]
fn clipart_menu_stays_open() {
    let mut m = Map::new("Mitte");
    let a = m.add_child(m.root, "A");
    let mut app = app(m);
    app.s.sel = a;
    app.ribbon_tab = 1;
    for _ in 0..3 {
        frame(&mut app, vec![], Modifiers::NONE);
    }
    let b = text_pos(&mut app, "Clipart").expect("Schaltfläche");
    click(&mut app, b);
    let group = crate::media::CLIPART_GROUPS[1].0;
    let g = text_pos(&mut app, group).expect("Menü offen");
    click(&mut app, g);
    let g2 = text_pos(&mut app, group).expect("nach Klick auf eine Gruppe noch offen");
    // erstes Clipart: links unter den Gruppennamen
    let last = text_pos(&mut app, crate::media::CLIPART_GROUPS.last().unwrap().0).unwrap();
    let first = text_pos(&mut app, crate::media::CLIPART_GROUPS[0].0).unwrap();
    click(&mut app, pos2(first.x, last.y.max(g2.y) + 34.0));
    let img = app.s.map.nodes[a].image.clone().unwrap_or_default();
    assert!(crate::media::is_clipart(&img), "eingefügt: {img}");
    assert!(text_pos(&mut app, group).is_some(), "nach dem Einfügen noch offen");
    // Klick daneben schließt es
    click(&mut app, pos2(300.0, 700.0));
    assert!(text_pos(&mut app, group).is_none());
}

fn link_pos(app: &Mindfrei, id: NodeId) -> Pos2 {
    let area = app.canvas_rect.unwrap();
    let r = app.last_layout.as_ref().unwrap().get(id).unwrap().rect;
    // das Zeichen steht am rechten Ende des Punkts
    let y = area.center().y + app.pan.y + r.center().1 * app.zoom;
    let mut x = area.center().x + app.pan.x + r.right() * app.zoom;
    while x > 0.0 {
        if draw::icon_hit(pos2(x, y)).is_some_and(|(i, n)| i == id && n == draw::LINK_MARK) {
            return pos2(x - 3.0, y);
        }
        x -= 1.0;
    }
    panic!("kein Link-Zeichen am Punkt {id}");
}

#[test]
fn links_open_by_click() {
    let mut m = Map::new("Mitte");
    let a = m.add_child(m.root, "Seite im Netz");
    let b = m.add_child(m.root, "Sprung");
    let uid = m.ensure_uid(a);
    m.nodes[a].link = Some("www.pjlabs.dev".into());
    m.nodes[b].link = Some(format!("#{uid}"));
    let mut app = app(m);
    app.mini_toolbar = false;
    for _ in 0..3 {
        frame(&mut app, vec![], Modifiers::NONE);
    }
    let p = link_pos(&app, a);
    assert_eq!(click(&mut app, p), ["https://www.pjlabs.dev"], "Klick auf das Link-Zeichen");
    assert!(app.edit.is_none());
    let p = link_pos(&app, b);
    assert!(click(&mut app, p).is_empty());
    assert_eq!(app.s.sel, a, "interner Link springt zum Ziel");
    // abgeschaltet: nur Alt-Klick und der Befehl öffnen
    app.beh.link_mark_opens = false;
    app.s.sel = app.s.map.root;
    for _ in 0..40 {
        frame(&mut app, vec![], Modifiers::NONE);
    }
    let p = link_pos(&app, a);
    assert!(click(&mut app, p).is_empty());
    assert_eq!(app.s.sel, a);
    for _ in 0..40 {
        frame(&mut app, vec![], Modifiers::NONE);
    }
    let p = link_pos(&app, a);
    assert_eq!(click_with(&mut app, p, Modifiers::ALT), ["https://www.pjlabs.dev"], "Alt-Klick");
    app.s.sel = a;
    app.run("node.openLink");
    assert_eq!(frame(&mut app, vec![], Modifiers::NONE), ["https://www.pjlabs.dev"], "Befehl Link öffnen");
    // fehlende Datei: Hinweis statt nichts
    app.s.map.nodes[a].link = Some("gibt-es-nicht.pdf".into());
    app.run("node.openLink");
    assert!(app.status.contains("gibt-es-nicht.pdf"), "{}", app.status);
}

/// Hauptast, Nachbarpunkt und Unterpunkt legen an drei verschiedenen Stellen an.
#[test]
fn main_branch_sibling_and_child_differ() {
    let mut m = Map::new("Mitte");
    let a = m.add_child(m.root, "A");
    let b = m.add_child(a, "B");
    m.add_child(m.root, "C");
    let mut app = app(m);
    let mut parent = |cmd: &str| {
        app.s.sel = b;
        app.run(cmd);
        let id = app.s.sel;
        app.edit = None;
        app.s.map.nodes[id].parent
    };
    assert_eq!(parent("node.child"), Some(b));
    assert_eq!(parent("node.sibling"), Some(a));
    let root = parent("node.main");
    assert_eq!(root, Some(app.s.map.root));
    // im Fokus auf einen Ast ist der neue Hauptast trotzdem zu sehen
    app.view_root = Some(a);
    app.s.sel = b;
    app.run("node.main");
    assert_eq!(app.view_root, None);
    app.edit = None;
    // Nachbar eines freien Themas bleibt frei
    app.exec("node.addFloating", json!({"x": 300.0, "y": 100.0}));
    app.exec("node.addSibling", json!({}));
    assert_eq!(app.s.map.nodes[app.s.sel].free, Some((300.0, 170.0)));
    app.exec("node.addBefore", json!({}));
    assert_eq!(app.s.map.nodes[app.s.sel].free, Some((300.0, 100.0)));
}

/// „Zum Hauptast“ hängt den ausgewählten Punkt selbst um, statt einen neuen anzulegen.
#[test]
fn button_turns_the_selected_topic_into_a_main_branch() {
    let mut m = Map::new("Mitte");
    let a = m.add_child(m.root, "A");
    let b = m.add_child(a, "B");
    let c = m.add_child(b, "C");
    let mut app = app(m);
    app.ribbon_tab = 1;
    app.view_root = Some(a);
    app.s.sel = b;
    for _ in 0..3 {
        frame(&mut app, vec![], Modifiers::NONE);
    }
    let at = text_pos(&mut app, "Zum Hauptast").expect("Schaltfläche");
    click(&mut app, at);
    let map = &app.s.map;
    assert_eq!((map.nodes[b].parent, map.nodes[c].parent), (Some(map.root), Some(b)));
    assert_eq!(map.nodes.iter().filter(|n| n.alive).count(), 4);
    assert_eq!((app.s.sel, app.view_root), (b, None));
    assert!(app.edit.is_none());
    // jetzt Hauptast: der Knopf ist ausgegraut
    assert!(!app.s.can("node.makeMain"));
}

/// Das geltende Design steht im Register Layout, auch wenn es sonst erst in der Galerie vorkommt.
#[test]
fn current_design_is_shown_in_the_ribbon() {
    let name = crate::theme::designs()[7].name;
    let mut p = buttons::Probe::new(2);
    let shows = |p: &mut buttons::Probe| p.frames(vec![], 3).1.iter().any(|(_, t)| t == crate::i18n::tr(name));
    assert!(!shows(&mut p));
    p.app.exec("style.design", json!({"name": name}));
    assert!(shows(&mut p));
}

/// Umriss eines Themas im Bild: Rechtecke (Größe, Rundung, Füllung, Rand) und Linien an seinem Platz.
fn drawn(app: &mut Mindfrei, id: NodeId) -> String {
    let ctx = app.ctx.clone().unwrap();
    let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SCREEN)), ..Default::default() };
    let mut out = ctx.run_ui(input, |ui| app.frame_ui(ui));
    out.textures_delta.clear();
    let area = app.canvas_rect.unwrap();
    let r = app.last_layout.as_ref().unwrap().get(id).unwrap().rect;
    let at = Rect::from_min_size(area.center() + app.pan + vec2(r.x, r.y) * app.zoom, vec2(r.w, r.h) * app.zoom);
    fn look(s: &egui::Shape, at: Rect, to: &mut Vec<String>) {
        let inside = |b: Rect| at.expand(4.0).contains_rect(b);
        match s {
            egui::Shape::Rect(x) if inside(x.rect) => to.push(format!("Kasten {:?} {:?} {:?}", x.corner_radius, x.fill, x.stroke)),
            // kurzes Ende eines Astes neben dem Thema
            egui::Shape::Path(x) if x.points.len() == 2 && x.points[0].distance(x.points[1]) < at.width() / 4.0 => {}
            egui::Shape::Path(x) if inside(s.visual_bounding_rect()) => to.push(format!("Linie {} {:?}", x.points.len(), x.stroke)),
            egui::Shape::LineSegment { stroke, .. } if inside(s.visual_bounding_rect()) => to.push(format!("Linie {stroke:?}")),
            egui::Shape::Vec(v) => v.iter().for_each(|s| look(s, at, to)),
            _ => {}
        }
    }
    let mut to = Vec::new();
    out.shapes.iter().for_each(|s| look(&s.shape, at, &mut to));
    to.join("\n")
}

/// Neu › Vorlage, dann im Register Gestalten jede Form anklicken: Jedes Thema außer der Mitte sieht
/// danach anders aus, auch wenn die Vorlage nur Hauptthemen hat.
#[test]
fn every_shape_changes_every_topic_of_every_template() {
    let mut app = app(Map::new("Mitte"));
    app.mini_toolbar = false;
    for i in 1..crate::templates::TEMPLATES.len() {
        app.s.execute("file.new", json!({"template": i})).unwrap();
        // Symbole, Termine, Notizen und Tabellen haben eigene Striche; hier zählt nur die Form
        for n in app.s.map.nodes.iter_mut() {
            *n = crate::model::Node { icons: vec![], attributes: vec![], note: String::new(), table: None, callout: None, summary: None, ..n.clone() };
        }
        app.s.map.arrows.clear();
        app.ribbon_tab = 3;
        app.deselected = Some(app.s.sel);
        for _ in 0..3 {
            frame(&mut app, vec![], Modifiers::NONE);
        }
        app.run("view.fit");
        for _ in 0..3 {
            frame(&mut app, vec![], Modifiers::NONE);
        }
        // alles im Bild, und in jedem Durchgang derselbe Zoom: sonst unterschieden sich schon die Strichstärken
        app.zoom *= 0.7;
        app.pan *= 0.7;
        let zoom = app.zoom;
        let ids: Vec<NodeId> = app.s.map.preorder().into_iter().filter(|&n| n != app.s.map.root).collect();
        let mut seen: Vec<Vec<String>> = vec![ids.iter().map(|&n| drawn(&mut app, n)).collect()];
        for shape in crate::model::Shape::ALL {
            let at = text_pos(&mut app, shape.label()).unwrap_or_else(|| panic!("Schaltfläche {}", shape.label()));
            click(&mut app, at);
            assert_eq!(app.s.map.style.one_shape(), Some(shape), "Vorlage {i}");
            let now: Vec<String> = ids.iter().map(|&n| drawn(&mut app, n)).collect();
            assert_eq!(app.zoom, zoom);
            for (k, id) in ids.iter().enumerate() {
                // Hauptthemen sind anfangs gefüllte Blöcke, Unterpunkte unterstrichen
                let same = seen.iter().enumerate().skip(1).any(|(_, was)| was[k] == now[k]);
                assert_eq!(now[k].is_empty(), shape == crate::model::Shape::Plain, "Vorlage {i}, {}: Thema {id}\n{}", shape.label(), now[k]);
                assert!(!same, "Vorlage {i}, {}: Thema {id} sieht aus wie zuvor\n{}", shape.label(), now[k]);
            }
            seen.push(now);
        }
    }
}

/// Auch das zentrale Thema nimmt jede eigene Form an; ohne Kasten bleibt sein Text lesbar.
#[test]
fn the_center_takes_every_own_shape() {
    let mut app = app(Map::new("Mitte"));
    app.mini_toolbar = false;
    let root = app.s.map.root;
    let mut seen = Vec::new();
    for shape in crate::model::Shape::ALL {
        app.exec("node.shape", json!({"id": root, "shape": shape.id()}));
        for _ in 0..3 {
            frame(&mut app, vec![], Modifiers::NONE);
        }
        let now = drawn(&mut app, root);
        assert!(!seen.contains(&now), "{}: {now}", shape.label());
        seen.push(now);
    }
}

/// Mehrere Punkte: „Clipart entfernen“ lässt das Foto an einem anderen ausgewählten Punkt stehen,
/// und das Fenster „Erinnerung“ gibt nicht ungesehen allen die Zeit des ersten.
#[test]
fn menus_for_several_topics_touch_only_what_they_name() {
    let mut m = Map::new("Mitte");
    let [a, b] = ["A", "B"].map(|t| m.add_child(m.root, t));
    m.nodes[a].image = Some("clip:star".into());
    m.nodes[b].image = Some("data:image/png;base64,AAAA".into());
    let mut app = app(m);
    app.s.sel = a;
    app.multi = [b].into();
    app.ribbon_tab = 1;
    for _ in 0..3 {
        frame(&mut app, vec![], Modifiers::NONE);
    }
    let at = text_pos(&mut app, "Clipart").expect("Schaltfläche");
    click(&mut app, at);
    let at = text_pos(&mut app, "Clipart entfernen").expect("ein Clipart ist dabei");
    click(&mut app, at);
    let image = |app: &Mindfrei, i: NodeId| app.s.map.nodes[i].image.as_deref().map(String::from);
    assert_eq!(image(&app, a), None);
    assert!(image(&app, b).is_some());
    app.exec("node.remind", json!({"ids": [a], "at": "2099-05-10 14:30"}));
    app.run_content("node.remindEdit");
    assert_eq!(app.content.edit.as_deref(), Some(""));
    app.exec("node.remind", json!({"ids": [a, b], "at": "2099-05-10 14:30"}));
    app.run_content("node.remindEdit");
    assert_eq!(app.content.edit.as_deref(), Some("10.05.2099 14:30"));
}

/// Äste in verschiedenen Farben: Im Menüband ist nichts hervorgehoben.
#[test]
fn branch_color_shows_what_all_share() {
    let mut m = Map::new("Mitte");
    let [a, b] = ["A", "B"].map(|t| m.add_child(m.root, t));
    m.nodes[b].color = Some("#336699".into());
    let mut app = app(m);
    app.s.sel = b;
    assert_eq!(app.shared_branch_color().as_deref(), Some("#336699"));
    app.multi = [a].into();
    assert_eq!(app.shared_branch_color().as_deref(), Some(shared_look::MIXED));
}

/// Verschieden große Bilder: Höhe und Breite sind leer; eine Zahl macht alle gleich breit.
#[test]
fn picture_size_goes_to_every_picture() {
    let mut m = Map::new("Mitte");
    let [a, b] = ["A", "B"].map(|t| m.add_child(m.root, t));
    for i in [a, b] {
        m.nodes[i].image = Some("clip:star".into());
    }
    let mut app = app(m);
    app.s.sel = a;
    app.exec("image.scale", json!({"ids": [b], "value": 2.0}));
    app.multi = [b].into();
    app.ribbon_tab = ribbon::IM_TAB;
    for _ in 0..3 {
        frame(&mut app, vec![], Modifiers::NONE);
    }
    assert_eq!(app.ribbon_tab, ribbon::IM_TAB);
    let at = text_pos(&mut app, "Breite").expect("Feld") + vec2(60.0, 0.0);
    click(&mut app, at);
    let key = |key| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
    frame(&mut app, vec![egui::Event::Text("1,8".into())], Modifiers::NONE);
    frame(&mut app, vec![key(egui::Key::Enter)], Modifiers::NONE);
    frame(&mut app, vec![], Modifiers::NONE);
    let wide = [a, b].map(|i| draw::image_box(&app.s.map, i, &app.images).unwrap().0);
    assert!((wide[0] - wide[1]).abs() < 0.5 && (wide[0] - 1.8 / 2.54 * 72.0).abs() < 0.5, "{wide:?}");
}
