use super::*;

mod coverage;
mod keyboard;
mod named;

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
    /// nach so vielen Sekunden kommt das nächste Bild, wenn niemand etwas tut
    sleep: f32,
}

impl Bench {
    fn new(dev: DevOptions) -> Self {
        let ctx = egui::Context::default();
        let beh = Behaviour { dev, ..Default::default() };
        let app = Mindfrei::with_settings(&ctx, Settings { auto_update: false, animations: false, behaviour: beh, ..shots::settings() });
        let mut b = Bench { app, ctx, time: 0.0, texts: Vec::new(), sleep: 0.0 };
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
        self.sleep = out.viewport_output[&egui::ViewportId::ROOT].repaint_delay.as_secs_f32();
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

    fn button(at: Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }
    }

    /// Drücken und Loslassen in einem Bild, wie beim Antippen eines Trackpads.
    fn tap(&mut self, at: Pos2) {
        self.frame(vec![egui::Event::PointerMoved(at), Self::button(at, true), Self::button(at, false)]);
        self.idle(6);
    }

    fn drag(&mut self, from: Pos2, to: Pos2) {
        self.frame(vec![egui::Event::PointerMoved(from)]);
        self.frame(vec![Self::button(from, true)]);
        for t in [0.1, 0.4, 0.7, 1.0] {
            self.frame(vec![egui::Event::PointerMoved(from + (to - from) * t)]);
        }
        self.frame(vec![Self::button(to, false)]);
        self.idle(6);
    }

    fn at(&self, text: &str) -> Pos2 {
        let same = |t: &str| t.replace("-\n", "").replace('\n', " ") == text;
        self.texts.iter().find(|t| same(&t.1)).unwrap_or_else(|| panic!("„{text}“ ist nicht zu sehen: {:?}", self.texts.iter().map(|t| &t.1).collect::<Vec<_>>())).0.center()
    }

    fn click_on(&mut self, text: &str) {
        let at = self.at(text);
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

/// Erster Eintrag.
fn first(l: &[(Kind, String)]) -> &(Kind, String) {
    l.first().expect("nichts im Protokoll")
}

fn has(l: &[(Kind, String)], kind: Kind, part: &str) -> bool {
    l.iter().any(|(k, t)| *k == kind && t.contains(part))
}

/// Steht seit `after` etwas Auffälliges im Protokoll?
fn problems(after: u64) -> bool {
    devlog::entries(after).iter().any(|e| e.level <= Level::Warn && e.kind != Kind::System)
}

/// Die Nummern der Handlungen seit `after`.
fn actions(after: u64) -> std::collections::BTreeSet<Option<u64>> {
    devlog::entries(after).iter().map(|e| e.action).collect()
}

#[test]
fn a_ribbon_button_is_logged_with_its_effect() {
    let mut b = Bench::on();
    let from = devlog::last_seq();
    b.click_on("Duplizieren");
    let l = since(from);
    assert!(first(&l).0 == Kind::Click && first(&l).1.contains("„Duplizieren“") && first(&l).1.contains("Register Start"), "{l:?}");
    assert!(has(&l, Kind::Command, "edit.duplicate") && has(&l, Kind::Effect, "Schritte für Rückgängig: 0 → 1"), "{l:?}");
    assert!(has(&l, Kind::State, "Punkte: 2 · Beziehungen: 0 · Seite 1 von 1") && has(&l, Kind::State, "Punkt 1 (Ebene 1, 0 Unterpunkte)"), "{l:?}");
    // alles unter einer Nummer
    assert_eq!(actions(from).len(), 1);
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
    assert!(first(&l).1.contains("Mindmap") && !first(&l).1.contains("Mitte") && has(&l, Kind::Effect, "Auswahl: Punkt 1 → Punkt 0"), "{l:?}");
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
        assert!(first(&l).0 == Kind::Click && first(&l).1.contains("Ausgegraute Schaltfläche „Wiederholen“"), "{l:?}");
        let why: Vec<_> = l.iter().filter(|e| matches!(e.0, Kind::Blocked | Kind::Message | Kind::Error)).collect();
        assert!(why.len() == 1 && why[0].0 == Kind::Blocked && why[0].1.contains("„Wiederholen“: "), "{l:?}");
        devlog::stop();
    }
}

/// Antippen: Drücken und Loslassen kommen in demselben Bild, der Name muss trotzdem dastehen.
#[test]
fn a_tap_within_one_frame_has_its_name() {
    let mut b = Bench::on();
    let from = devlog::last_seq();
    b.tap(b.at("Duplizieren"));
    let l = since(from);
    assert!(first(&l).0 == Kind::Click && first(&l).1.starts_with("„Duplizieren“ · Register Start"), "{l:?}");
    assert!(has(&l, Kind::Command, "edit.duplicate") && actions(from).len() == 1, "{l:?}");
    // zweimal schnell hintereinander: Der erste Klick löst nichts aus und ist trotzdem nicht auffällig
    let at = b.app.dev.title.unwrap().1.center();
    let from = devlog::last_seq();
    b.frame(vec![egui::Event::PointerMoved(at), Bench::button(at, true), Bench::button(at, false)]);
    b.tap(at);
    let l = since(from);
    assert!(has(&l, Kind::Click, "Doppelklick · Titelleiste") && has(&l, Kind::Effect, "Programmfenster maximieren") && !problems(from), "{l:?}");
}

/// War Mindfrei beschäftigt, kommen zwei Klicks in einem Bild an, und egui sieht nur den letzten.
#[test]
fn a_click_that_got_lost_is_named() {
    let mut b = Bench::on();
    let (one, two) = (b.at("Duplizieren"), b.at("Ansicht"));
    let from = devlog::last_seq();
    b.frame([one, two].into_iter().flat_map(|at| [egui::Event::PointerMoved(at), Bench::button(at, true), Bench::button(at, false)]).collect());
    b.idle(6);
    let l = since(from);
    assert!(has(&l, Kind::Click, "„Duplizieren“") && has(&l, Kind::Blocked, "Ging verloren"), "{l:?}");
    assert!(has(&l, Kind::Click, "„Ansicht“") && has(&l, Kind::Effect, "Register: Start → Ansicht") && actions(from).len() == 2, "{l:?}");
}

/// Ein Eingabefeld reagiert schon auf das Drücken; sein Name ist die Beschriftung daneben.
#[test]
fn input_fields_are_named_by_their_label() {
    let mut b = Bench::on();
    b.app.backstage = Some(backstage::Page::Options);
    b.app.opt_cat = backstage::OptCat::General;
    b.idle(4);
    let label = b.texts.iter().find(|t| t.1 == "Name für Kommentare:").unwrap_or_else(|| panic!("{:?}", b.texts.iter().map(|t| &t.1).collect::<Vec<_>>())).0;
    let from = devlog::last_seq();
    b.click(pos2(label.left() + 330.0, label.center().y));
    let l = since(from);
    assert!(first(&l).1.starts_with("Eingabefeld „Name für Kommentare“ · Datei › Einstellungen › Allgemein"), "{l:?}");
    assert!(has(&l, Kind::Effect, "Eingabefeld aktiv: nein → „Name für Kommentare“") && !l.iter().any(|e| e.0 == Kind::Blocked), "{l:?}");
}

#[test]
fn dragging_a_topic_is_one_action() {
    let mut b = Bench::on();
    let c = b.app.dev.center.unwrap();
    let at = b.texts.iter().find(|t| t.1 == "Geheimer Plan" && c.contains_rect(t.0)).unwrap().0.center();
    let from = devlog::last_seq();
    b.drag(at, at + vec2(60.0, 180.0));
    let l = since(from);
    assert!(first(&l).0 == Kind::Drag && first(&l).1.starts_with("Punkt 1 · Mindmap"), "{l:?}");
    assert!(has(&l, Kind::Drag, "losgelassen bei") && has(&l, Kind::Effect, "Schritte für Rückgängig") && actions(from).len() == 1, "{l:?}");
}

/// Rad und Trackpad melden sich in jedem Bild; im Protokoll steht die ganze Bewegung in einer Zeile.
#[test]
fn scrolling_and_zooming_are_one_line_each() {
    let mut b = Bench::on();
    let at = b.app.dev.center.unwrap().center();
    b.frame(vec![egui::Event::PointerMoved(at)]);
    let from = devlog::last_seq();
    for _ in 0..5 {
        b.frame(vec![egui::Event::Zoom(1.05)]);
    }
    assert!(since(from).is_empty());
    b.idle(8);
    let l = since(from);
    assert!(l.len() == 1 && first(&l).0 == Kind::Scroll && first(&l).1.starts_with("Mindmap · Zoom: 100 % → 128 %"), "{l:?}");
    // ein Klick wartet nicht auf das Ende, und die Zeile steht vor ihm
    let wheel = egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, 90.0), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: Modifiers::NONE };
    let from = devlog::last_seq();
    b.frame(vec![wheel]);
    b.click(at);
    let l = since(from);
    assert!(first(&l).0 == Kind::Scroll && first(&l).1.starts_with("Mindmap · Ausschnitt: ") && l[1].0 == Kind::Click, "{l:?}");
}

#[test]
fn holding_a_finger_too_long_says_so() {
    let mut b = Bench::on();
    let at = b.at("Duplizieren");
    let from = devlog::last_seq();
    let finger = egui::Event::Touch { device_id: egui::TouchDeviceId(0), id: egui::TouchId(0), phase: egui::TouchPhase::Start, pos: at, force: None };
    b.frame(vec![finger, egui::Event::PointerMoved(at)]);
    b.frame(vec![Bench::button(at, true)]);
    b.idle(12);
    b.frame(vec![Bench::button(at, false)]);
    b.idle(6);
    let l = since(from);
    assert!(first(&l).1.starts_with("Lange gedrückt: „Duplizieren“") && has(&l, Kind::Blocked, "Zu lange gedrückt (1,3 s)"), "{l:?}");
}

/// Die Titelleiste führt ab dem Ziehen das System; sie ist keine Schaltfläche.
#[test]
fn the_title_bar_moves_the_window() {
    let mut b = Bench::on();
    let at = b.app.dev.title.unwrap().1.center();
    let from = devlog::last_seq();
    b.click(at);
    assert!(!problems(from));
    b.frame(vec![]);
    b.idle(4);
    let from = devlog::last_seq();
    b.drag(at, at + vec2(80.0, 40.0));
    let l = since(from);
    assert!(first(&l).0 == Kind::Drag && first(&l).1.starts_with("Titelleiste · x=") && has(&l, Kind::Effect, "Programmfenster verschieben"), "{l:?}");
}

/// Stürzt Mindfrei mitten im Klick ab, steht er trotzdem im Protokoll.
#[test]
fn the_click_before_a_crash_is_kept() {
    let mut b = Bench::on();
    let at = b.at("Duplizieren");
    let from = devlog::last_seq();
    let raw = egui::RawInput { time: Some(b.time + 0.1), events: vec![egui::Event::PointerMoved(at), Bench::button(at, true)], ..Default::default() };
    let app = &mut b.app;
    // das Bild beginnt und wird nie fertig
    let _ = b.ctx.run_ui(raw, |ui| app.dev_before(ui.ctx()));
    let trail = devlog::panicked("Index 7").unwrap();
    assert!(trail.contains("„Duplizieren“ · Register Start") && trail.contains("Absturz: Index 7"), "{trail}");
    assert!(has(&since(from), Kind::Click, "„Duplizieren“"));
}

#[test]
fn another_folder_applies_at_once() {
    let base = std::env::temp_dir().join(format!("mindfrei-ordnerwahl-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (first, second) = (base.join("eins"), base.join("zwei"));
    let mut b = Bench::new(DevOptions { on: true, dir: Some(first.clone()), ..Default::default() });
    let old = devlog::path().expect("Logdatei");
    assert_eq!(old.parent(), Some(first.as_path()));
    // auf der Seite „Entwickler“ einen anderen Ordner wählen
    b.app.opt_cat = backstage::OptCat::Developer;
    b.app.backstage = Some(backstage::Page::Options);
    b.idle(4);
    native::answer(Some(vec![second.clone()]), false);
    b.click_on("Durchsuchen …");
    native::answer(None, false);
    b.idle(2);
    assert_eq!(b.app.beh.dev.dir.as_ref(), Some(&second));
    let new = devlog::path().expect("Logdatei");
    assert_eq!(new.parent(), Some(second.as_path()));
    assert!(std::fs::read_to_string(&old).unwrap().contains("Protokoll endet"));
    assert!(std::fs::read_to_string(&new).unwrap().contains("Protokoll beginnt"));
    // zurück zum üblichen Ordner; der ist in Tests keiner
    b.click_on("Zurücksetzen");
    b.idle(2);
    assert!(b.app.beh.dev.dir.is_none() && devlog::on() && devlog::path().is_none());
    devlog::stop();
    let _ = std::fs::remove_dir_all(base);
}

/// Fehler nennen die Stelle im Quelltext, die sie meldet: in der Datei, nicht im Fenster.
#[test]
fn errors_name_their_place() {
    let mut b = Bench::on();
    let from = devlog::last_seq();
    b.app.failed("Platte voll");
    let place = format!("[{}:{}]", file!(), line!() - 1).replace('\\', "/");
    let e = devlog::entries(from);
    assert!(e.iter().any(|e| e.kind == Kind::Error && !e.text.contains(".rs") && e.line().ends_with(&place)), "{place} {:?}", e.iter().map(|e| e.line()).collect::<Vec<_>>());
}

/// Eine Handlung endet mit ihrer Dauer, und der Überblick nennt Größe der Mindmap und Speicher.
#[test]
fn an_action_tells_how_long_it_took() {
    let mut b = Bench::on();
    devlog::timed(true);
    let from = devlog::last_seq();
    for _ in 0..3000 {
        b.app.s.map.add_child(1, "Punkt");
    }
    b.key(Key::Tab, Modifiers::NONE);
    let l = since(from);
    let (_, took) = l.iter().find(|(k, t)| *k == Kind::Time && t.contains("Bilder, zusammen")).expect("keine Dauer");
    assert!(took.contains("Anordnung ") && took.contains("Oberfläche "), "{took}");
    b.app.close_devlog_times();
    let l = since(from);
    let (_, all) = l.last().unwrap();
    assert!(all.starts_with("Überblick: ") && all.contains("Punkte: 300") && all.contains("Arbeitsspeicher: "), "{all}");
    devlog::timed(false);
}
