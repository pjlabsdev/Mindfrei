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
    let ids: std::collections::HashSet<&str> = COMMANDS.iter().map(|c| c.1).collect();
    assert_eq!(ids.len(), COMMANDS.len(), "ein Befehl steht doppelt in der Liste");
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

/// Jeder Knopf im Menüband, der zu einem Befehl führt, führt zu einem bekannten.
#[test]
fn ribbon_buttons_map_to_known_commands() {
    let mut p = Probe::new();
    p.w = 3000.0;
    let mut found = 0;
    for tab in (0..ribbon::TABS.len()).chain([ribbon::PT_TAB, ribbon::TD_TAB, ribbon::TL_TAB]) {
        if tab == ribbon::TD_TAB {
            p.app.s.execute("node.table", json!({"rows": 3, "cols": 3})).unwrap();
        }
        p.app.ribbon_tab = tab;
        p.frame(vec![]);
        p.frame(vec![]);
        let notes: Vec<(egui::LayerId, Rect, String, Icon)> = p.ctx.data(|d| d.get_temp(egui::Id::unique("pj_quick_notes"))).unwrap();
        for (_, _, label, icon) in notes {
            match command_of(tab, &label, icon) {
                Some(id) => {
                    assert!(label_of(id).is_some(), "{label}: {id} ist unbekannt");
                    found += 1;
                }
                None => eprintln!("Register {tab}: {label:?} ({icon:?}) ohne Befehl"),
            }
        }
    }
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

/// Alle eigenen Zuordnungen führen zu Befehlen, die es gibt; „Kopieren“ meint im Bildformat das Bild.
#[test]
fn context_tabs_have_their_own_buttons() {
    for (_, id) in BUTTONS.iter().chain(PICTURE_BUTTONS).chain(PAGE_BUTTONS).chain(TABLE_BUTTONS) {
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
