//! Fenster ohne Bildschirm: `Sim` zeichnet sie wie eframe und reicht ihre Befehle weiter.

use super::*;
use egui::ViewportEvent;
use std::collections::BTreeMap;

pub(super) struct Sim {
    pub(super) ctx: egui::Context,
    /// Ereignisse je Fenster, die das nächste Bild sieht
    pub(super) events: BTreeMap<ViewportId, Vec<ViewportEvent>>,
    pub(super) hidden: bool,
    pub(super) exited: bool,
    /// was das letzte Bild gezeichnet hat
    shapes: Vec<egui::epaint::ClippedShape>,
}

impl Sim {
    pub(super) fn new() -> Self {
        let ctx = egui::Context::default();
        ctx.set_embed_viewports(false);
        let app = Mindfrei::with_settings(&ctx, Settings { auto_update: false, ..Default::default() });
        desk(|d| {
            d.slots.push(Slot::new(ViewportId::ROOT, app, ViewportBuilder::default(), IdTypeMap::default()));
            // die Tests laufen auf jedem System gleich
            d.stays = false;
        });
        let mut sim = Sim { ctx, events: BTreeMap::new(), hidden: false, exited: false, shapes: Vec::new() };
        sim.pass(ViewportId::ROOT);
        sim
    }

    pub(super) fn pass(&mut self, id: ViewportId) {
        let mut raw = egui::RawInput { viewport_id: id, screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1360.0, 860.0))), ..Default::default() };
        let events = self.events.remove(&id).unwrap_or_default();
        let closing = events.contains(&ViewportEvent::Close);
        raw.viewports.insert(id, egui::ViewportInfo { events, ..Default::default() });
        raw.time = Some(self.ctx.input(|i| i.time) + 0.1);
        if id == ViewportId::ROOT {
            desk(|d| d.fed_at = raw.time);
        }
        let mut out = self.ctx.run_ui(raw, |ui| {
            if id == ViewportId::ROOT {
                quit::postpone(ui.ctx());
            }
            frame(id, ui);
            if id == ViewportId::ROOT {
                host(ui.ctx());
            }
        });
        out.textures_delta.clear();
        self.shapes = std::mem::take(&mut out.shapes);
        let mut cancelled = false;
        for (to, v) in out.viewport_output {
            // eine Bitte an ein Fenster, das egui noch nicht kennt, ließe ein leeres aufgehen
            assert!(to == ViewportId::ROOT || v.builder.title.is_some(), "leeres Fenster");
            for c in v.commands {
                match c {
                    ViewportCommand::Close => self.events.entry(to).or_default().push(ViewportEvent::Close),
                    ViewportCommand::CancelClose => cancelled |= to == id,
                    ViewportCommand::Visible(v) if to == ViewportId::ROOT => self.hidden = !v,
                    _ => {}
                }
            }
        }
        self.exited |= id == ViewportId::ROOT && closing && !cancelled;
    }

    /// Das erste Fenster kommt nicht zum Zeichnen: eframe fragt nur die Logik.
    fn logic_only(&mut self) {
        let id = ViewportId::ROOT;
        let events = self.events.remove(&id).unwrap_or_default();
        let closing = events.contains(&ViewportEvent::Close);
        let time = Some(self.ctx.input(|i| i.time) + 0.1);
        let mut raw = egui::RawInput { viewport_id: id, time, ..Default::default() };
        raw.viewports.insert(id, egui::ViewportInfo { events, ..Default::default() });
        desk(|d| d.fed_at = raw.time);
        let out = self.ctx.run_logic(&raw, quit::postpone);
        let commands = out.viewport_commands.get(&id).cloned().unwrap_or_default();
        if commands.contains(&ViewportCommand::Close) {
            self.events.entry(id).or_default().push(ViewportEvent::Close);
        }
        self.exited |= closing && !commands.contains(&ViewportCommand::CancelClose);
    }

    /// Ein paar Bilder für jedes offene Fenster.
    pub(super) fn run(&mut self) {
        for _ in 0..3 {
            let mut ids: Vec<ViewportId> = desk(|d| d.slots.iter().map(|s| s.id).collect());
            if !ids.contains(&ViewportId::ROOT) {
                ids.push(ViewportId::ROOT);
            }
            for id in ids {
                // eframe zeichnet nur, was angemeldet ist
                if !self.exited && known(id) {
                    self.pass(id);
                }
            }
        }
    }

    pub(super) fn close(&mut self, id: ViewportId) {
        self.events.entry(id).or_default().push(ViewportEvent::Close);
        self.run();
    }
}

/// Nummern der offenen Fenster.
pub(super) fn open_ones() -> Vec<u64> {
    desk(|d| d.slots.iter().filter_map(|s| s.app.as_ref().map(|a| a.window)).collect())
}

pub(super) fn id_of(window: u64) -> ViewportId {
    desk(|d| d.slots.iter().find(|s| s.app.as_ref().is_some_and(|a| a.window == window)).map(|s| s.id)).expect("Fenster offen")
}

/// Zwischen zwei Bildern etwas mit der App eines Fensters tun, wie es sonst in seinem Bild geschieht.
pub(super) fn with<R>(window: u64, f: impl FnOnce(&mut Mindfrei) -> R) -> R {
    let id = id_of(window);
    let mut app = desk(|d| d.at(id).and_then(|s| s.app.take())).expect("App im Fenster");
    let r = f(&mut app);
    desk(|d| {
        if let Some(s) = d.at(id) {
            s.app = Some(app);
        }
        d.twins(&egui::Context::default(), id);
    });
    r
}

/// Erstes Fenster mit eigener Mindmap und zwei weitere.
pub(super) fn three() -> Sim {
    let mut sim = Sim::new();
    with(0, |a| a.request(Pending::Template(0)));
    sim.run();
    assert_eq!(open_ones(), [0], "das Beispiel vom Start weicht im selben Fenster");
    for _ in 0..2 {
        with(0, |a| a.request(Pending::Template(0)));
        sim.run();
    }
    assert_eq!(open_ones().len(), 3);
    sim
}

pub(super) fn dirty(window: u64) {
    with(window, |a| {
        a.exec("node.addMain", json!({"text": "neu"}));
        assert!(a.s.dirty);
    });
}

#[test]
fn closing_the_first_window_leaves_the_others() {
    let mut sim = three();
    let last = open_ones()[2];
    sim.close(ViewportId::ROOT);
    assert!(sim.hidden && !sim.exited);
    assert_eq!(open_ones().len(), 2);
    // ein zweites Schließen, das noch unterwegs war
    sim.close(ViewportId::ROOT);
    assert!(!sim.exited);
    // das versteckte erste Fenster legt auch jetzt noch neue an
    with(last, |a| a.run("window.new"));
    sim.run();
    assert_eq!(open_ones().len(), 3);
    for w in open_ones() {
        assert!(!sim.exited);
        sim.close(id_of(w));
    }
    assert!(sim.exited, "mit dem letzten Fenster endet das Programm");
    assert_eq!(open_ones().len(), 1, "seine Einstellungen werden noch gesichert");
}

#[test]
fn unsaved_changes_keep_a_window_open() {
    let mut sim = three();
    let w = open_ones()[1];
    dirty(w);
    sim.close(id_of(w));
    assert!(with(w, |a| a.confirm) && open_ones().len() == 3);
    with(w, |a| a.resolve_confirmation(Decision::Cancel));
    sim.run();
    assert_eq!(open_ones().len(), 3);
}

#[test]
fn quitting_asks_every_window_and_keeps_all_on_cancel() {
    let mut sim = three();
    let all = open_ones();
    dirty(0);
    dirty(all[2]);
    let answer = |sim: &mut Sim, w: u64, d: Decision| {
        assert!(with(w, |a| a.confirm), "Fenster {w} fragt");
        with(w, |a| {
            a.resolve_confirmation(d);
            if a.allow_close {
                sim.events.entry(id_of_app(a)).or_default().push(ViewportEvent::Close);
            }
        });
        sim.run();
    };
    let ctx = sim.ctx.clone();
    with(all[1], |a| a.quit(&ctx));
    sim.run();
    assert!(!with(all[2], |a| a.confirm), "eines nach dem anderen");
    answer(&mut sim, 0, Decision::Discard);
    assert_eq!(open_ones(), all, "erst wenn alle zustimmen, geht eines zu");
    answer(&mut sim, all[2], Decision::Cancel);
    assert_eq!(open_ones(), all);
    assert!(!sim.exited && with(0, |a| a.s.dirty && !a.allow_close), "verworfene Änderungen gelten wieder");

    with(all[1], |a| a.quit(&ctx));
    sim.run();
    answer(&mut sim, 0, Decision::Discard);
    answer(&mut sim, all[2], Decision::Discard);
    assert!(sim.exited);
}

#[test]
fn the_system_ends_the_program_only_after_asking() {
    let mut sim = three();
    let (ctx, all) = (sim.ctx.clone(), open_ones());
    assert!(system_quits(&ctx), "nichts zu speichern: Abmelden wartet nicht");

    dirty(all[1]);
    assert!(!system_quits(&ctx), "Beenden aus dem Dock, Abmelden, Ausschalten");
    assert!(with(all[1], |a| a.backup_written), "wer trotzdem ausschaltet, verliert nichts");
    sim.run();
    assert!(with(all[1], |a| a.confirm) && !system_quits(&ctx), "noch einmal verlangt: Die Frage steht noch");
    with(all[1], |a| a.resolve_confirmation(Decision::Cancel));
    sim.run();
    assert!(!sim.exited && open_ones() == all && with(all[1], |a| a.s.dirty));

    assert!(!system_quits(&ctx));
    sim.run();
    with(all[1], |a| {
        a.resolve_confirmation(Decision::Discard);
        sim.events.entry(id_of_app(a)).or_default().push(ViewportEvent::Close);
    });
    sim.run();
    assert!(sim.exited, "danach endet das Programm von selbst");
}

#[test]
fn the_system_waits_while_a_window_is_busy() {
    let sim = three();
    let app = desk(|d| d.slots[1].app.take());
    assert!(!system_quits(&sim.ctx), "etwa bei offenem Dateifenster");
    desk(|d| {
        assert!(d.quit == quit::Quit::No);
        d.slots[1].app = app;
    });
    let ctx = sim.ctx.clone();
    desk(|_| assert!(!system_quits(&ctx)));
}

fn id_of_app(a: &Mindfrei) -> ViewportId {
    if a.window == 0 {
        ViewportId::ROOT
    } else {
        viewport(a.window)
    }
}

#[test]
fn settings_reach_every_window() {
    let mut sim = three();
    let all = open_ones();
    with(all[1], |a| {
        a.minimap = !a.minimap;
        a.author = "Test".into();
        a.beh.undo_max = 77;
        a.gantt.weeks = !a.gantt.weeks;
        a.show_panel = !a.show_panel;
    });
    sim.run();
    let (map, weeks, panel) = with(all[1], |a| (a.minimap, a.gantt.weeks, a.show_panel));
    for w in [all[0], all[2]] {
        with(w, |a| {
            assert_eq!((a.minimap, a.gantt.weeks, a.author.as_str(), a.beh.undo_max), (map, weeks, "Test", 77));
            assert_ne!(a.show_panel, panel, "die Seitenleiste gehört dem Fenster");
        });
    }
}

/// Übernommen heißt vollständig: Jede gemeinsame Einstellung kommt an.
#[test]
fn every_shared_setting_is_taken() {
    let ctx = egui::Context::default();
    let mut v = serde_json::to_value(Settings::default()).unwrap();
    fn change(v: &mut serde_json::Value) {
        match v {
            serde_json::Value::Bool(b) => *b = !*b,
            serde_json::Value::Object(o) => o.values_mut().for_each(change),
            _ => {}
        }
    }
    change(&mut v);
    let mut new: Settings = serde_json::from_value(v).unwrap();
    new.behaviour = new.behaviour.checked();
    // kein Protokoll im Test
    new.behaviour.dev = Default::default();
    new.author = Some("A".into());
    new.recent = vec!["/x.mm".into()];
    new.favorites = vec!["/y.mm".into()];
    new.backup_secs = 60;
    let from = Mindfrei::build(&ctx, new);
    let mut to = Mindfrei::with_settings(&ctx, Settings::default());
    to.take_shared(from.current_settings());
    assert_eq!(to.shared_settings(), from.shared_settings());
}

#[test]
fn a_file_opens_once_and_a_broken_one_not_at_all() {
    let dir = std::env::temp_dir().join(format!("mindfrei-fenster-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (good, bad) = (dir.join("Plan.mm"), dir.join("Kaputt.mm"));
    Session::new(Map::new("Plan")).save_to(good.clone()).unwrap();
    std::fs::write(&bad, "kein XML").unwrap();
    let path = |p: &std::path::Path| Pending::OpenPath(p.to_string_lossy().into_owned());

    let mut sim = three();
    with(0, |a| {
        a.exec("node.addMain", json!({"text": "neu"}));
        a.request(path(&good));
        assert!(!a.confirm, "nichts wird ersetzt, also keine Frage");
    });
    sim.run();
    assert_eq!(open_ones().len(), 4);
    let w = open_ones()[3];
    assert_eq!(with(w, |a| a.s.path.clone()), Some(good.clone()));
    assert!(with(0, |a| a.recent.iter().any(|r| r.ends_with("Plan.mm"))));
    // noch einmal: aus einem anderen und aus dem eigenen Fenster
    for from in [0, w] {
        with(from, |a| a.request(path(&good)));
        sim.run();
        assert_eq!(open_ones().len(), 4);
    }
    with(0, |a| a.request(path(&bad)));
    sim.run();
    assert_eq!(open_ones().len(), 4);
    assert!(with(0, |a| a.notice.is_some()), "das Fenster, aus dem es kam, sagt warum");
    // ausgeschaltet: wie früher im selben Fenster, mit Rückfrage
    with(0, |a| {
        a.beh.own_window = false;
        a.request(Pending::Template(0));
        assert!(a.confirm);
    });
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn without_hiding_the_first_window_takes_over_another() {
    let mut sim = three();
    let all = open_ones();
    with(all[2], |a| a.exec("node.addMain", json!({"text": "Inhalt"})));
    let ctx = sim.ctx.clone();
    desk(|d| d.move_in(&ctx));
    sim.run();
    assert_eq!(open_ones(), [all[2], all[1]]);
    assert_eq!(id_of(all[2]), ViewportId::ROOT);
    assert!(with(all[2], |a| a.s.dirty));
}

#[test]
fn same_names_get_a_number() {
    let _sim = three();
    let n = names();
    assert_eq!((n[1].0.clone(), n[2].0.clone()), (format!("{} (2)", n[0].0), format!("{} (3)", n[0].0)));
}

/// Wie auf dem Mac: Das letzte Fenster schließt, das Programm läuft weiter.
pub(super) fn resting_sim(first_is_last: bool) -> Sim {
    let mut sim = three();
    desk(|d| d.stays = true);
    let mut all = open_ones();
    if first_is_last {
        all.reverse();
    }
    for w in all {
        assert!(!resting());
        sim.close(id_of(w));
    }
    assert!(resting() && sim.hidden && !sim.exited);
    assert_eq!(open_ones(), [0]);
    sim
}

#[test]
fn without_a_window_the_program_goes_on_and_the_next_map_shows_one() {
    for first_is_last in [true, false] {
        let mut sim = resting_sim(first_is_last);
        // Öffnen, dann abgebrochen
        sim.run();
        assert!(sim.hidden);
        with(0, |a| a.request(Pending::Template(0)));
        sim.run();
        assert!(!sim.hidden && !resting());
        assert_eq!(open_ones(), [0], "kein zweites Fenster dazu");
        desk(|d| d.slots.clear());
    }
}

#[test]
fn the_dock_brings_the_start_page_back() {
    let mut sim = resting_sim(true);
    rest::click_dock();
    let ctx = sim.ctx.clone();
    rest::wake_up(&ctx);
    sim.run();
    assert!(!sim.hidden && with(0, |a| a.backstage == Some(backstage::Page::Home)));
}

#[test]
fn quitting_without_a_window_ends_the_program() {
    let mut sim = resting_sim(false);
    let ctx = sim.ctx.clone();
    with(0, |a| a.quit(&ctx));
    sim.run();
    assert!(sim.exited);
}

#[test]
fn closing_the_map_closes_its_window_unless_it_is_the_last() {
    let mut sim = three();
    let ctx = sim.ctx.clone();
    let last = open_ones()[2];
    // im Bild aufgerufen gälte es dem eigenen Fenster, hier dem ersten
    with(0, |a| a.close_map(&ctx));
    sim.run();
    assert_eq!(open_ones().len(), 2);
    let other = open_ones()[0];
    sim.close(id_of(other));
    dirty(last);
    with(last, |a| a.close_map(&ctx));
    assert!(with(last, |a| a.confirm), "die Mindmap wird ersetzt, das Fenster bleibt");
}

/// Kommt das erste Fenster nicht zum Zeichnen, während es schließen soll, endet das Programm nicht einfach.
#[test]
fn closing_waits_until_the_window_is_drawn() {
    let mut sim = Sim::new();
    open(Start::Template(0));
    sim.run();
    assert_eq!(open_ones().len(), 2);
    let first = open_ones()[0];
    with(first, |a| a.s.dirty = true);
    sim.events.entry(ViewportId::ROOT).or_default().push(ViewportEvent::Close);
    sim.logic_only();
    sim.logic_only();
    assert!(!sim.exited);
    sim.run();
    assert!(with(first, |a| a.confirm), "erst fragen");
    with(first, |a| (a.confirm, a.s.dirty) = (false, false));
    sim.events.entry(ViewportId::ROOT).or_default().push(ViewportEvent::Close);
    sim.logic_only();
    sim.run();
    assert_eq!((sim.exited, sim.hidden, open_ones().len()), (false, true, 1));
}

/// Eine geöffnete Datei ändert die Liste der letzten Dateien in allen Fenstern, auch im neuen, das bei
/// verstecktem erstem Fenster noch nicht angemeldet ist.
#[test]
fn a_new_window_is_left_alone_until_it_is_shown() {
    let dir = std::env::temp_dir().join(format!("mindfrei-leer-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("Drei.mm");
    Session::new(Map::new("Drei")).save_to(f.clone()).unwrap();
    let mut sim = three();
    sim.close(ViewportId::ROOT);
    let w = open_ones()[0];
    dirty(w);
    with(w, |a| a.request(Pending::OpenPath(f.to_string_lossy().into_owned())));
    // das Fenster, aus dem es kam, zeichnet vor dem ersten noch einmal
    sim.pass(id_of(w));
    let new = desk(|d| d.slots.last().map(|s| s.id)).unwrap();
    let ctx = sim.ctx.clone();
    raise(&ctx, new);
    wake(&ctx, new);
    // auch nicht, um Einstellungen weiterzugeben
    with(w, |a| a.minimap = !a.minimap);
    sim.pass(id_of(w));
    sim.run();
    assert_eq!(open_ones().len(), 3);
    std::fs::remove_dir_all(dir).unwrap();
}

/// Neben einem maximierten Fenster geht wieder ein maximiertes auf, neben einem kleinen ein versetztes.
#[test]
fn a_new_window_is_as_big_as_the_current_one() {
    let next_to = |maximized: bool, fullscreen: bool| {
        let ctx = egui::Context::default();
        let mut raw = egui::RawInput::default();
        let at = Rect::from_min_size(pos2(100.0, 80.0), vec2(1000.0, 700.0));
        let info = egui::ViewportInfo { inner_rect: Some(at), outer_rect: Some(at), monitor_size: Some(vec2(1920.0, 1080.0)), maximized: Some(maximized), fullscreen: Some(fullscreen), ..Default::default() };
        raw.viewports.insert(ViewportId::ROOT, info);
        let mut builder = None;
        ctx.run_ui(raw, |ui| builder = Some(beside(ui.ctx()))).textures_delta.clear();
        builder.unwrap()
    };
    let big = next_to(true, false);
    assert_eq!((big.maximized, big.position, big.inner_size), (Some(true), None, window().inner_size));
    let small = next_to(false, false);
    assert_eq!((small.maximized, small.position, small.inner_size), (None, Some(at_step(100.0, 80.0)), Some(vec2(1000.0, 700.0))));
    // Vollbild und auf dem Mac auch der Zustand beider zugleich: ein gewöhnliches Fenster
    assert_eq!(next_to(true, true).maximized, None);
}

fn at_step(x: f32, y: f32) -> Pos2 {
    pos2(x, y) + STEP
}

/// Linie unter dem offenen Register im zuletzt gezeichneten Bild
fn tab_line(sim: &Sim) -> Rect {
    let mut lines = sim.shapes.iter().filter_map(|s| match &s.shape {
        egui::Shape::Rect(r) if r.rect.height() == 2.0 && r.rect.width() > 10.0 && r.rect.top() < 100.0 => Some(r.rect),
        _ => None,
    });
    let line = lines.next().expect("Linie unter dem Register");
    assert_eq!(lines.next(), None, "nur eine Linie");
    line
}

/// egui führt laufende Bewegungen für alle Fenster gemeinsam: Mit verschiedenen Registern blieb die
/// Linie in beiden Fenstern auf halbem Weg stehen.
#[test]
fn the_tab_line_stays_under_its_tab_in_every_window() {
    let mut sim = Sim::new();
    with(0, |a| a.request(Pending::Template(0)));
    sim.run();
    with(0, |a| a.request(Pending::Template(0)));
    sim.run();
    let ids = [id_of(0), id_of(open_ones()[1])];
    let set = |sim: &mut Sim, on: bool, rounds: usize| {
        for (i, w) in open_ones().into_iter().enumerate() {
            with(w, |a| (a.animations, a.ribbon_tab) = (on, 3 + i));
        }
        let mut lines = Vec::new();
        for _ in 0..rounds {
            lines = ids
                .iter()
                .map(|&id| {
                    sim.pass(id);
                    tab_line(sim)
                })
                .collect();
        }
        lines
    };
    let still = set(&mut sim, false, 3);
    assert_ne!(still[0], still[1]);
    assert_eq!(set(&mut sim, true, 8), still);

    // in einem Fenster allein gleitet sie weiter
    sim.pass(ids[0]);
    with(0, |a| a.ribbon_tab = 0);
    sim.pass(ids[0]);
    let away = tab_line(&sim);
    for _ in 0..4 {
        sim.pass(ids[0]);
    }
    assert!(tab_line(&sim).left() < away.left(), "unterwegs zum neuen Register");
}
