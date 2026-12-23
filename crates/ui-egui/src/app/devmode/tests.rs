use super::*;

thread_local! {
    static DIR: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// In Tests nur ein Ordner, den der Test selbst angelegt hat.
pub(super) fn folder() -> Option<PathBuf> {
    DIR.with(|d| d.borrow().clone())
}

struct Bench {
    app: Mindfrei,
    ctx: egui::Context,
    time: f64,
    texts: Vec<(Rect, String)>,
}

impl Bench {
    fn new(dev: DevOptions) -> Self {
        let ctx = egui::Context::default();
        let beh = Behaviour { dev, ..Default::default() };
        let app = Mindfrei::with_settings(&ctx, Settings { auto_update: false, animations: false, behaviour: beh, ..shots::settings() });
        let mut b = Bench { app, ctx, time: 0.0, texts: Vec::new() };
        b.app.s = Session::new({
            let mut m = Map::new("Mitte");
            m.add_child(m.root, "Geheimer Plan");
            m
        });
        b.app.s.sel = 1;
        b.idle(4);
        b
    }

    fn on() -> Self {
        Self::new(DevOptions { on: true, ..Default::default() })
    }

    fn frame(&mut self, events: Vec<egui::Event>) {
        self.time += 0.1;
        let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1500.0, 900.0))), time: Some(self.time), events, ..Default::default() };
        let app = &mut self.app;
        let mut out = self.ctx.run_ui(raw, |ui| app.watched_frame(ui));
        out.textures_delta.clear();
        self.texts.clear();
        for s in &out.shapes {
            collect(&s.shape, &mut self.texts);
        }
    }

    fn idle(&mut self, n: usize) {
        for _ in 0..n {
            self.frame(vec![]);
        }
    }

    fn click(&mut self, at: Pos2) {
        self.frame(vec![egui::Event::PointerMoved(at)]);
        for pressed in [true, false] {
            self.frame(vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }]);
        }
        self.idle(6);
    }

    fn click_on(&mut self, text: &str) {
        let at = self.texts.iter().find(|t| t.1.replace("-\n", "").replace('\n', " ") == text).unwrap_or_else(|| panic!("„{text}“ ist nicht zu sehen: {:?}", self.texts.iter().map(|t| &t.1).collect::<Vec<_>>())).0.center();
        self.click(at);
    }

    fn key(&mut self, key: Key, modifiers: Modifiers) {
        self.frame(vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }]);
        self.idle(6);
    }
}

fn collect(s: &egui::Shape, out: &mut Vec<(Rect, String)>) {
    match s {
        egui::Shape::Vec(v) => v.iter().for_each(|s| collect(s, out)),
        egui::Shape::Text(t) => out.push((Rect::from_min_size(t.pos, t.galley.size()), t.galley.text().to_string())),
        _ => {}
    }
}

/// Art und Text der Zeilen seit `after`, zur Kontrolle auch ausgegeben (`--nocapture`).
fn since(after: u64) -> Vec<(Kind, String)> {
    let e = devlog::entries(after);
    e.iter().for_each(|e| println!("{}", e.line()));
    e.iter().map(|e| (e.kind, e.text.clone())).collect()
}

fn has(l: &[(Kind, String)], kind: Kind, part: &str) -> bool {
    l.iter().any(|(k, t)| *k == kind && t.contains(part))
}

#[test]
fn a_ribbon_button_is_logged_with_its_effect() {
    let mut b = Bench::on();
    let from = devlog::last_seq();
    b.click_on("Duplizieren");
    let l = since(from);
    assert!(l[0].0 == Kind::Click && l[0].1.contains("„Duplizieren“") && l[0].1.contains("Register Start"), "{l:?}");
    assert!(has(&l, Kind::Command, "edit.duplicate") && has(&l, Kind::Effect, "Schritte für Rückgängig: 0 → 1"), "{l:?}");
    assert!(has(&l, Kind::State, "2 Punkte · 0 Beziehungen · Seite 1 von 1") && has(&l, Kind::State, "Punkt 1 (Ebene 1, 0 Unterpunkte)"), "{l:?}");
    // alles unter einer Nummer
    let actions: std::collections::BTreeSet<_> = devlog::entries(from).iter().map(|e| e.action).collect();
    assert_eq!(actions.len(), 1);
    // eine Ansicht ohne Befehl des Kerns: Die Wirkung kommt aus dem Vergleich
    let from = devlog::last_seq();
    b.click_on("Ansicht");
    let l = since(from);
    assert!(has(&l, Kind::Effect, "Register: Start → Ansicht"), "{l:?}");
    // Menü auf, Eintrag gewählt
    b.click_on("Start");
    let from = devlog::last_seq();
    b.click_on("Auswählen");
    let l = since(from);
    assert!(has(&l, Kind::Effect, "Menü offen: nein → ja"), "{l:?}");
}

#[test]
fn map_texts_only_on_request() {
    for content in [false, true] {
        let mut b = Bench::new(DevOptions { on: true, content, ..Default::default() });
        b.click_on("Geheimer Plan");
        b.app.exec("node.edit", json!({"id": 1, "newText": "Geheimer Plan B"}));
        b.idle(2);
        let l = since(0);
        assert_eq!(l.iter().any(|e| e.1.contains("Geheimer Plan")), content, "{l:?}");
        devlog::stop();
    }
}

#[test]
fn shortcuts_are_logged_but_typing_is_not() {
    let mut b = Bench::on();
    let from = devlog::last_seq();
    b.key(Key::B, Modifiers::COMMAND);
    let l = since(from);
    assert!(l[0].0 == Kind::Key && l[0].1.ends_with('B') && has(&l, Kind::Command, "node.font"), "{l:?}");
    let from = devlog::last_seq();
    b.frame(vec![egui::Event::Key { key: Key::X, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }, egui::Event::Text("x".into())]);
    b.idle(6);
    assert!(!since(from).iter().any(|e| e.0 == Kind::Key));
}

#[test]
fn errors_in_windows_and_the_status_bar_are_logged_once() {
    let mut b = Bench::on();
    let from = devlog::last_seq();
    b.app.dialog_error = Some("Platte voll".into());
    b.app.status = "Hinweis".into();
    b.idle(5);
    let l = since(from);
    assert_eq!(l.iter().filter(|e| e.0 == Kind::Error && e.1.contains("Platte voll")).count(), 1, "{l:?}");
    assert!(has(&l, Kind::Message, "Hinweis"));
}

#[test]
fn switching_on_and_off_from_the_settings() {
    let d = std::env::temp_dir().join(format!("mindfrei-entwickler-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    DIR.with(|x| *x.borrow_mut() = Some(d.clone()));
    let mut b = Bench::new(Default::default());
    b.click_on("Ansicht");
    assert!(!devlog::on() && !d.exists(), "ausgeschaltet entsteht nichts");
    b.app.backstage = Some(backstage::Page::Options);
    b.app.opt_cat = backstage::OptCat::Developer;
    b.idle(3);
    b.click_on("Entwicklermodus einschalten");
    assert!(devlog::on() && b.app.beh.dev.on);
    let file = devlog::path().unwrap();
    b.click_on("Protokoll anzeigen");
    assert!(b.app.dev.win.open);
    b.app.dev.win.open = false;
    b.idle(3);
    b.click_on("Entwicklermodus einschalten");
    assert!(!devlog::on());
    let text = std::fs::read_to_string(&file).unwrap();
    println!("{text}");
    assert!(text.contains("„Protokoll anzeigen“ · Datei › Einstellungen › Entwickler") && text.trim_end().ends_with("Protokoll endet"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

/// Das Fenster zeigt die Zeilen, und Klicks darin stehen nicht selbst im Protokoll.
#[test]
fn the_window_shows_filters_and_stays_out() {
    let mut b = Bench::on();
    b.app.run("dev.log");
    devlog::error("Beispielfehler");
    b.idle(4);
    assert!(b.texts.iter().any(|t| t.1.contains("Beispielfehler")), "{:?}", b.texts);
    let from = devlog::last_seq();
    b.click_on("Alle Einträge");
    b.click_on("Nur Fehler und nicht Ausgelöstes");
    let l = since(from);
    assert!(l.iter().all(|e| e.0 != Kind::Click), "{l:?}");
    assert!(b.texts.iter().any(|t| t.1.contains("Beispielfehler")) && !b.texts.iter().any(|t| t.1.contains("Protokoll beginnt")));
}

/// Kopfzeile und Punkttext in der Ansicht: Der Text gehört dem Benutzer, der Ort steht trotzdem da.
#[test]
fn clicks_on_the_map_say_what_was_selected() {
    let mut b = Bench::on();
    let c = b.app.dev.center.unwrap();
    let at = b.texts.iter().find(|t| t.1 == "Mitte" && c.contains_rect(t.0)).unwrap().0.center();
    let from = devlog::last_seq();
    b.click(at);
    let l = since(from);
    assert!(l[0].1.contains("Mindmap") && !l[0].1.contains("Mitte") && has(&l, Kind::Effect, "Auswahl: Punkt 1 → Punkt 0"), "{l:?}");
}

/// Ein Klick auf eine Zeile zeigt nur noch die Handlung, zu der sie gehört.
#[test]
fn a_line_filters_its_action() {
    let mut b = Bench::on();
    b.click_on("Duplizieren");
    b.click_on("Ansicht");
    b.app.run("dev.log");
    b.idle(4);
    let shows = |b: &Bench, part: &str| b.texts.iter().any(|t| t.1.contains(part));
    assert!(shows(&b, "edit.duplicate") && shows(&b, "„Ansicht“"));
    let at = b.texts.iter().find(|t| t.1.contains("edit.duplicate")).unwrap().0.center();
    b.click(at);
    assert!(shows(&b, "„Duplizieren“") && !shows(&b, "„Ansicht“"));
}

/// Eine graue Schaltfläche steht mit Namen und Grund im Protokoll, auch ohne eingeblendete Hinweise.
#[test]
fn a_grey_button_is_logged_with_its_reason() {
    for hints in [true, false] {
        let mut b = Bench::on();
        b.app.beh.hints = hints;
        b.idle(2);
        let from = devlog::last_seq();
        let at = b.texts.iter().find(|t| t.1 == "Wieder-").unwrap().0.center();
        b.click(at);
        let l = since(from);
        assert!(l[0].0 == Kind::Click && l[0].1.contains("Ausgegraute Schaltfläche „Wiederholen“"), "{l:?}");
        let why: Vec<_> = l.iter().filter(|e| matches!(e.0, Kind::Blocked | Kind::Message | Kind::Error)).collect();
        assert!(why.len() == 1 && why[0].0 == Kind::Blocked && why[0].1.contains("„Wiederholen“: "), "{l:?}");
        devlog::stop();
    }
}
