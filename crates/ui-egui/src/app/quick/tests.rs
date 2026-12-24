use super::*;
use crate::app::chrome::COMMANDS;
use crate::app::headless::app;

struct Probe {
    app: Mindfrei,
    ctx: egui::Context,
    t: f64,
    w: f32,
}

impl Probe {
    fn new() -> Self {
        let mut m = Map::new("Mitte");
        let a = m.add_child(m.root, "A");
        let mut app = app(m);
        app.s.sel = a;
        app.mini_toolbar = false;
        app.auto_update = false;
        let ctx = app.ctx.clone().unwrap();
        let mut p = Probe { app, ctx, t: 0.0, w: 1360.0 };
        p.frame(vec![]);
        p.frame(vec![]);
        p
    }

    fn frame(&mut self, events: Vec<egui::Event>) -> Vec<(Rect, String)> {
        self.t += 0.3;
        let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(self.w, 850.0))), time: Some(self.t), events, ..Default::default() };
        let app = &mut self.app;
        let mut out = self.ctx.run_ui(raw, |ui| app.frame_ui(ui));
        out.textures_delta.clear();
        fn texts(s: &egui::Shape, out: &mut Vec<(Rect, String)>) {
            match s {
                egui::Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)),
                egui::Shape::Text(t) => out.push((Rect::from_min_size(t.pos, t.galley.size()), t.galley.job.text.clone())),
                _ => {}
            }
        }
        let mut v = Vec::new();
        out.shapes.iter().for_each(|s| texts(&s.shape, &mut v));
        v
    }

    fn click(&mut self, at: Pos2, button: egui::PointerButton) {
        self.frame(vec![egui::Event::PointerMoved(at)]);
        for pressed in [true, false] {
            self.frame(vec![egui::Event::PointerButton { pos: at, button, pressed, modifiers: Default::default() }]);
        }
        self.frame(vec![]);
        self.frame(vec![]);
    }

    fn at(&mut self, text: &str) -> Pos2 {
        let all = self.frame(vec![]);
        all.iter().rev().find(|(_, t)| t == text).unwrap_or_else(|| panic!("„{text}“ nicht zu sehen: {:?}", all.iter().map(|t| &t.1).collect::<Vec<_>>())).0.center()
    }

    fn press(&mut self, text: &str) {
        let at = self.at(text);
        self.click(at, egui::PointerButton::Primary);
    }
}

#[test]
fn catalog_is_consistent() {
    let ids: std::collections::HashSet<&str> = COMMANDS.iter().map(|c| c.1).chain(MENUS.iter().map(|m| m.1)).collect();
    assert_eq!(ids.len(), COMMANDS.len() + MENUS.len(), "ein Befehl steht doppelt in der Liste");
    let mut used: Vec<&str> = MENU.to_vec();
    for s in Source::all() {
        let c = s.commands();
        assert!(!c.is_empty(), "{s:?} ist leer");
        used.extend(c);
    }
    let bad: Vec<_> = used.into_iter().filter(|i| !ids.contains(i)).collect();
    assert!(bad.is_empty(), "unbekannt: {bad:?}");
    let default = QuickAccess::default();
    assert!(default.items.iter().all(|i| ids.contains(i.as_str())));
}

/// Unterkante des Menübands im Testfenster; darunter liegen Map und Seitenleiste
const RIBBON: f32 = 185.0;

/// Alles Anklickbare im Menüband lässt sich per Rechtsklick in die Symbolleiste aufnehmen.
#[test]
fn ribbon_buttons_map_to_known_commands() {
    let mut p = Probe::new();
    p.w = 3000.0;
    let (mut found, mut open) = (0, Vec::new());
    for tab in (0..ribbon::TABS.len()).chain([ribbon::PT_TAB, ribbon::PP_TAB, ribbon::GR_TAB, ribbon::IM_TAB, ribbon::TD_TAB, ribbon::TL_TAB, ribbon::LN_TAB, ribbon::TB_TAB, ribbon::GA_TAB]) {
        p.app.page_tools = tab == ribbon::PP_TAB;
        p.app.grid_tools = tab == ribbon::GR_TAB;
        p.app.view = if tab == ribbon::GA_TAB { View::Gantt } else { View::Map };
        p.app.sel_arrow = None;
        if tab == ribbon::LN_TAB {
            relation(&mut p);
        }
        if tab == ribbon::TB_TAB {
            p.app.s.execute("style.paper", json!({"size": "A4", "titleBlock": {"on": true}})).unwrap();
            p.app.run("view.titleBlock");
        }
        if tab == ribbon::IM_TAB {
            let sel = p.app.s.sel;
            p.app.s.map.nodes[sel].image = Some(crate::app::headless::sample_picture().into());
        }
        if tab == ribbon::TD_TAB {
            p.app.s.execute("node.table", json!({"rows": 3, "cols": 3})).unwrap();
        }
        p.app.ribbon_tab = tab;
        p.frame(vec![]);
        p.frame(vec![]);
        assert_eq!(p.app.ribbon_tab, tab, "Register {tab} ist nicht zu sehen");
        let notes: Vec<(egui::LayerId, Rect, String, Icon)> = p.ctx.data(|d| d.get_temp(egui::Id::unique("pj_quick_notes"))).unwrap();
        // auch Felder, Kästchen und Kacheln: alles Anklickbare zwischen den Registern und der Map
        let (top, bottom) = (notes.iter().map(|n| n.1.top()).fold(f32::MAX, f32::min), RIBBON);
        let hidden: Vec<Rect> = p.ctx.viewport(|v| {
            let bg = v.prev_pass.widgets.layers().filter(|(l, _)| l.order == egui::Order::Background);
            let clickable = bg.flat_map(|(_, ws)| ws).filter(|w| w.enabled && w.sense.senses_click() && w.rect.bottom() < RIBBON);
            clickable.map(|w| w.rect).filter(|r| r.top() >= top - 4.0 && r.bottom() <= bottom + 4.0 && !notes.iter().any(|n| n.1.contains(r.center()))).collect()
        });
        for r in hidden {
            let texts: Vec<String> = p.frame(vec![]).into_iter().filter(|t| r.expand(3.0).contains(t.0.center())).map(|t| t.1).collect();
            open.push(format!("Register {tab}: Feld {r:?} {texts:?}"));
        }
        // wo sich ein Knopf selbst meldet, zählt nur das
        let own: Vec<Rect> = notes.iter().filter(|n| n.2.starts_with('=')).map(|n| n.1).collect();
        for (_, _, label, icon) in notes.into_iter().filter(|n| n.1.bottom() < RIBBON && (n.2.starts_with('=') || !own.contains(&n.1))) {
            match command_of(tab, &label, icon) {
                Some(id) => {
                    if std::env::var_os("MINDFREI_VERBOSE").is_some() {
                        eprintln!("Register {tab}: {label:?} → {id}");
                    }
                    assert!(label_of(id).is_some(), "{label}: {id} ist unbekannt");
                    found += 1;
                }
                None => open.push(format!("Register {tab}: {label:?} ({icon:?})")),
            }
        }
    }
    assert!(open.is_empty(), "ohne Befehl für den Schnellzugriff:\n{}", open.join("\n"));
    assert!(found > 90, "nur {found} Knöpfe zugeordnet");
}

#[test]
fn right_click_in_the_ribbon_adds_and_removes() {
    let mut p = Probe::new();
    let at = p.at("Kopieren");
    p.click(at, egui::PointerButton::Secondary);
    p.press("Zu Symbolleiste für den Schnellzugriff hinzufügen");
    assert_eq!(p.app.quick.items.last().map(String::as_str), Some("edit.copy"));
    p.click(at, egui::PointerButton::Secondary);
    p.press("Aus Symbolleiste für den Schnellzugriff entfernen");
    assert!(!p.app.quick.has("edit.copy"));
    // rechts neben den Knöpfen: kein Befehl, aber Lage und Reduzieren
    p.click(pos2(1330.0, 120.0), egui::PointerButton::Secondary);
    p.press("Unter dem Menüband anzeigen");
    assert!(p.app.quick.below);
    // unter dem Menüband stehen Beschriftungen, ein Klick führt aus
    p.app.quick.items = vec!["node.italic".into()];
    p.press("Kursiv");
    assert!(p.app.s.map.nodes[p.app.s.sel].italic);
}

#[test]
fn more_commands_dialog_changes_the_toolbar_only_with_ok() {
    let mut p = Probe::new();
    p.app.run("quick.customize");
    p.frame(vec![]);
    let e = p.app.quick_dlg.as_mut().unwrap();
    e.left = Some("node.note");
    e.right = Some(0);
    p.press("Hinzufügen »");
    p.press("Abbrechen");
    assert!(p.app.quick_dlg.is_none() && p.app.quick == QuickAccess::default());
    p.app.run("quick.customize");
    p.app.quick_dlg.as_mut().unwrap().left = Some("node.note");
    p.press("Hinzufügen »");
    p.press("OK");
    assert_eq!(p.app.quick.items.last().map(String::as_str), Some("node.note"));
}

#[test]
fn editor_inserts_moves_and_removes() {
    let mut e = Editor::new(&QuickAccess { items: vec!["a".into(), "b".into()], ..Default::default() });
    e.left = Some(SEP);
    e.right = Some(0);
    e.add();
    assert_eq!(e.draft.items, ["a", SEP, "b"]);
    e.shift(true);
    assert_eq!((e.draft.items.clone(), e.right), (vec!["a".to_string(), "b".into(), SEP.into()], Some(2)));
    e.shift(true);
    assert_eq!(e.right, Some(2), "letzte Zeile bleibt");
    e.remove();
    assert_eq!((e.draft.items.len(), e.right), (2, Some(1)));
    e.left = Some("edit.copy");
    e.add();
    assert!(!e.can_add(), "jeder Befehl nur einmal");
}

#[test]
fn customization_file_round_trip() {
    let q = QuickAccess { items: vec!["edit.copy".into(), SEP.into(), "edit.undo".into()], below: true, ..Default::default() };
    let keys = vec![("Cmd+Shift+K".to_string(), "node.note".to_string())];
    assert_eq!(import_text(&export_text(&q, &keys)), Some((q.clone(), keys)));
    assert_eq!(import_text("{\"a\": 1}"), None);
    let newer = export_text(&q, &[]).replace("\"mindfrei_customization\": 1", "\"mindfrei_customization\": 2");
    assert_eq!(import_text(&newer), None);
    let odd = export_text(&QuickAccess { items: vec!["gibt.es.nicht".into(), "edit.copy".into(), "edit.copy".into()], ..q }, &[("Quatsch".into(), "edit.copy".into())]);
    let (q, keys) = import_text(&odd).unwrap();
    assert_eq!((q.items, keys.len()), (vec!["edit.copy".to_string()], 0));
}

#[test]
fn customization_files_end_in_mfs_and_are_told_apart_by_content() {
    use crate::app::native;
    let dir = std::env::temp_dir().join(format!("mindfrei-anpassung-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let q = QuickAccess { items: vec!["edit.copy".into()], ..Default::default() };
    native::take_requests();
    native::answer(Some(vec![dir.join("Leiste")]), false);
    Editor::new(&q).export(&[]);
    let file = dir.join("Leiste.mfs");
    let old = dir.join("Alt.json");
    std::fs::copy(&file, &old).unwrap();
    let import = |p: &std::path::Path| {
        native::answer(Some(vec![p.to_path_buf()]), false);
        let mut e = Editor::new(&QuickAccess::default());
        e.import();
        e
    };
    for p in [&file, &old] {
        assert_eq!(import(p).draft, q, "{}", p.display());
    }
    let asked = native::take_requests();
    assert_eq!((asked[0].file_name.as_str(), asked[0].filters[0].as_str()), ("Mindfrei-Anpassungen.mfs", "Mindfrei-Anpassung: mfs"));
    assert_eq!(asked[1].filters, ["Mindfrei-Anpassung: mfs,json"]);

    // gleiche Endung, andere Datei: Beide Importe sagen, wohin sie gehört, und ändern nichts
    let all = dir.join("Alles.mfs");
    let a = crate::app::headless::app(mindfrei_core::model::Map::new("Mitte"));
    std::fs::write(&all, a.settings_json().to_string()).unwrap();
    let e = import(&all);
    assert!(e.draft == QuickAccess::default() && e.msg.contains("Erweitert"), "{}", e.msg);
    let err = crate::app::settings_io::read(&file).err().unwrap();
    assert!(err.contains("Schnellzugriff"), "{err}");
    native::answer(None, false);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Alle eigenen Zuordnungen führen zu Befehlen, die es gibt; „Kopieren“ meint im Bildformat das Bild.
#[test]
fn context_tabs_have_their_own_buttons() {
    for (_, id) in BUTTONS.iter().chain(PICTURE_BUTTONS).chain(PAGE_BUTTONS).chain(GRID_BUTTONS).chain(LINE_BUTTONS).chain(TABLE_BUTTONS).chain(SHEET_BUTTONS) {
        assert!(label_of(id).is_some(), "{id} ist unbekannt");
    }
    assert_eq!(command_of(ribbon::IM_TAB, "Kopieren", Icon::Copy), Some("image.copy"));
    assert_eq!(command_of(ribbon::PP_TAB, "Automatisch", Icon::Fit), Some("paper.auto"));
}

/// „Alle Felder …“ im Register Schriftkopf lässt sich per Rechtsklick aufnehmen.
#[test]
fn title_block_fields_can_be_added() {
    let id = command_of(crate::app::ribbon::TB_TAB, "Alle Felder …", Icon::Outline);
    assert_eq!(id, Some("view.sheetFields"));
    assert!(Source::All.commands().contains(&"view.sheetFields"));
}

/// Viele Befehle: was nicht passt, kommt hinter », und die Titelleiste bleibt heil.
#[test]
fn many_commands_overflow() {
    assert_eq!(bar::fitting(&[35.0; 4], 140.0), 4);
    assert_eq!(bar::fitting(&[35.0; 5], 140.0), 3);
    assert_eq!(bar::fitting(&[35.0; 5], 10.0), 0);
    let mut p = Probe::new();
    p.app.quick.items = COMMANDS.iter().take(60).map(|c| c.1.to_string()).collect();
    for w in [500.0, 760.0, 1360.0, 2600.0] {
        for below in [false, true] {
            p.w = w;
            p.app.quick.below = below;
            p.frame(vec![]);
            p.frame(vec![]);
        }
    }
}

/// In Leiste und Liste erkennt man jeden Eintrag am Symbol: keine zwei sehen gleich aus.
#[test]
fn every_command_has_its_own_symbol() {
    let mut seen: std::collections::BTreeMap<String, Vec<&str>> = Default::default();
    for id in Source::All.commands() {
        seen.entry(format!("{:?}", look_of(id))).or_default().push(id);
    }
    let twice: Vec<_> = seen.into_iter().filter(|(k, v)| v.len() > 1 || k.contains("Icon(Command")).collect();
    assert!(twice.is_empty(), "gleiche oder fehlende Symbole:\n{}", twice.iter().map(|(k, v)| format!("{k}: {v:?}\n")).collect::<String>());
}

/// Jedes Menü zeichnet in der Symbolleiste genau einen Knopf und lässt das Menüband in Ruhe.
#[test]
fn every_menu_draws_in_the_toolbar() {
    let mut p = Probe::new();
    p.app.s.execute("node.table", json!({"rows": 2, "cols": 2})).unwrap();
    p.w = 2400.0;
    p.app.quick.below = true;
    p.app.quick.labels = true;
    p.app.quick.items.clear();
    let plain: Vec<String> = p.frame(vec![]).into_iter().map(|t| t.1).collect();
    for (_, id, _) in MENUS {
        p.app.quick.items = vec![id.to_string()];
        p.frame(vec![]);
        let with: Vec<String> = p.frame(vec![]).into_iter().map(|t| t.1).collect();
        if !matches!(*id, "menu.font" | "menu.mapFont" | "menu.fontSize") {
            assert!(with.contains(&name_of(id)), "{id} fehlt in der Leiste");
        }
        assert_eq!(with.len(), plain.len() + 1, "{id} verändert das Menüband");
    }
}

/// Ein Menü in der Leiste klappt auf, führt aus und lässt sich per Rechtsklick entfernen.
#[test]
fn menus_open_from_the_toolbar() {
    let mut p = Probe::new();
    p.app.quick.below = true;
    p.app.quick.items = vec!["menu.select".into()];
    p.app.ribbon_tab = 7;
    p.frame(vec![]);
    p.press("Auswählen");
    p.press("Alles auswählen");
    assert!(p.app.targets().len() > 1, "nichts ausgewählt");
    let at = p.at("Auswählen");
    p.click(at, egui::PointerButton::Secondary);
    p.press("Aus Symbolleiste für den Schnellzugriff entfernen");
    assert!(p.app.quick.items.is_empty());
}

/// Eine gebogene Beziehung von Mitte nach A, ausgewählt
fn relation(p: &mut Probe) {
    let m = &mut p.app.s.map;
    let to = m.nodes[m.root].children[0];
    m.arrows.push(crate::model::Arrow { from: m.root, to, label: String::new(), color: None, bend: Some([(10.0, 40.0), (-10.0, 40.0)]), look: None });
    p.app.sel_arrow = Some(p.app.s.map.arrows.len() - 1);
}

/// Alles aus dem Register Linienformat wirkt auch von der Symbolleiste auf die ausgewählte Beziehung.
#[test]
fn relation_commands_change_the_picked_line() {
    let mut p = Probe::new();
    let root = p.app.s.map.root;
    p.app.run("arrow.width.3.0");
    assert_eq!(p.app.status, "Stärke der Beziehung: 3.0: Zuerst eine Beziehung auswählen");
    assert!(!p.app.command_enabled("arrow.delete") && !p.app.command_enabled("menu.relationColor") && p.app.command_enabled("arrow.start"));
    relation(&mut p);
    let look = |p: &Probe| mindfrei_core::look::ArrowLook::of(&p.app.s.map.arrows[0]);
    for id in ["arrow.shape.elbow", "arrow.width.3.0", "arrow.dash.dot", "arrow.tip.start"] {
        assert!(!p.app.command_on(id), "{id}");
        p.app.run(id);
        assert!(p.app.command_on(id), "{id}");
    }
    assert_eq!((look(&p).width, look(&p).start, look(&p).end), (3.0, true, true));
    p.app.run("arrow.tip.end");
    assert!(!look(&p).end);
    assert!(p.app.command_enabled("arrow.resetBend"));
    p.app.run("arrow.resetBend");
    assert!(p.app.s.map.arrows[0].bend.is_none() && !p.app.command_enabled("arrow.resetBend"));
    p.app.run("arrow.reverse");
    assert_eq!(p.app.s.map.arrows[0].to, root);
    p.app.run("arrow.delete");
    assert!(p.app.s.map.arrows.is_empty() && p.app.sel_arrow.is_none());
}

/// Jedes Design hat ein Bild; ohne Farbthema bliebe es leer.
#[test]
fn every_design_is_drawn() {
    assert!(crate::theme::designs().iter().all(|d| look::design_known(d.name)), "Design ohne Farbthema");
}

/// Beschriftungen, die je nach Zusammenhang anders übersetzt sind, führen in jeder Sprache zum Menü.
#[test]
fn translated_labels_find_their_menu() {
    for (tab, label, icon, id) in [(1, "Frame", Icon::Frame, "menu.frame"), (1, "Rahmen", Icon::Frame, "menu.frame"), (2, "Orientation", Icon::Portrait, "menu.orientation"), (3, "Orientation", Icon::LayoutLogic, "menu.direction")] {
        assert_eq!(command_of(tab, label, icon), Some(id), "{label}");
    }
    assert_ne!(command_of(1, "Schrift-\nkopf", Icon::Frame), Some("menu.frame"));
    assert_ne!(command_of(3, "Rechts", Icon::LayoutLogic), Some("menu.direction"));
}
