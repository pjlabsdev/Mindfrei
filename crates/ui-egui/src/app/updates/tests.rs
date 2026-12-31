//! Wann von selbst gesucht wird. Ins Netz geht hier nichts: Die Antwort setzt der Test.

use super::super::behaviour::{During, Often};
use super::super::settings::Settings;
use super::*;

fn app(set: impl FnOnce(&mut Settings)) -> Mindfrei {
    let mut s = Settings::default();
    set(&mut s);
    Mindfrei::with_settings(&egui::Context::default(), s)
}

fn release() -> crate::update::Release {
    crate::update::Release { version: "99.0.0".into(), tag: "v99.0.0".into(), notes: String::new(), page: String::new(), assets: Vec::new() }
}

impl Mindfrei {
    pub(in crate::app) fn answer_update(&mut self, new: bool) {
        assert!(matches!(self.updates.get(), UpdState::Checking), "es wird nicht gesucht: {:?}", self.updates.get());
        Updates::set(&self.updates.state, if new { UpdState::Available(Box::new(release())) } else { UpdState::UpToDate });
    }

    /// Fenster mit einer neuen Version und diesem Text dazu.
    pub(in crate::app) fn offer_update(&mut self, notes: &str) {
        let page = "https://github.com/pjlabsdev/Mindfrei/releases/tag/v99.0.0".into();
        Updates::set(&self.updates.state, UpdState::Available(Box::new(crate::update::Release { notes: notes.into(), page, ..release() })));
        (self.updates.show, self.updates.quiet) = (true, false);
    }

    /// Eine veröffentlichte Version, deren Paket noch fehlt.
    pub(in crate::app) fn announce_update(&mut self) {
        Updates::set(&self.updates.state, UpdState::Soon(Box::new(crate::update::Release { page: "https://github.com/pjlabsdev/Mindfrei/releases".into(), ..release() })));
        (self.updates.show, self.updates.quiet) = (true, false);
    }

    pub(in crate::app) fn looks_for_updates(&self) -> bool {
        matches!(self.updates.get(), UpdState::Checking)
    }
}

const DAY: u64 = 86_400;

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs()
}

#[test]
fn every_start_looks_for_updates_once() {
    let ctx = egui::Context::default();
    let mut a = app(|_| {});
    a.auto_update_tick(&ctx);
    a.answer_update(false);
    a.note_answer();
    a.auto_update_tick(&ctx);
    assert!(!a.looks_for_updates(), "nur einmal je Start");
    // gleich danach neu gestartet, mit den gespeicherten Einstellungen
    let mut again = Mindfrei::with_settings(&ctx, a.current_settings());
    assert!(again.last_update_check > 0);
    again.auto_update_tick(&ctx);
    assert!(again.looks_for_updates());
    let mut off = app(|s| s.auto_update = false);
    off.auto_update_tick(&ctx);
    assert!(!off.looks_for_updates());
    // Einschalten gilt ab dem nächsten Start
    off.auto_update = true;
    off.auto_update_tick(&ctx);
    assert!(!off.looks_for_updates());
}

#[test]
fn often_limits_start_close_and_quit() {
    for (often, soon, later) in [(Often::Day, DAY / 2, DAY - 3600), (Often::Week, 6 * DAY, 7 * DAY), (Often::Month, 29 * DAY, 30 * DAY)] {
        let at = |ago: u64| {
            app(|s| {
                (s.behaviour.updates.often, s.behaviour.updates.on_quit) = (often, true);
                s.last_update_check = now() - ago;
            })
        };
        for when in [When::Start, When::Quit] {
            assert!(!at(soon).wants_look(when) && at(later).wants_look(when));
        }
        assert!(!at(later).wants_look(When::Close), "nicht eingeschaltet");
    }
    // eine falsch gehende Uhr sperrt die Suche nicht für immer
    assert!(app(|s| (s.behaviour.updates.often, s.last_update_check) = (Often::Month, now() + 900 * DAY)).wants_look(When::Start));
}

/// Direkt nach der Veröffentlichung fehlt das Paket noch: still gesucht meldet sich nichts, das Beenden
/// wartet nicht, und die nächste Gelegenheit sieht gleich wieder nach.
#[test]
fn a_version_without_its_package_is_not_offered() {
    let mut a = app(|_| {});
    let ctx = egui::Context::default();
    a.updates.look(true, When::Start, || {});
    Updates::set(&a.updates.state, UpdState::Soon(Box::new(release())));
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| a.update_window(ui.ctx()));
    out.textures_delta.clear();
    assert!(!a.updates.show);
    assert_eq!(a.last_update_check, 0);
    assert!(!a.updates.busy());
    a.updates.look_before_quitting(false, || {});
    Updates::set(&a.updates.state, UpdState::Soon(Box::new(release())));
    assert!(a.done_before_quitting());
}

#[test]
fn an_error_does_not_count_as_a_look() {
    let mut a = app(|_| {});
    a.updates.look(true, When::Start, || {});
    Updates::set(&a.updates.state, UpdState::Failed("kein Netz".into()));
    a.note_answer();
    assert_eq!(a.last_update_check, 0);
}

#[test]
fn while_working_it_looks_again_after_the_interval() {
    let with = |during, ago: u64| {
        app(|s| {
            s.behaviour.updates.during = during;
            s.last_update_check = now() - ago;
        })
    };
    assert_eq!(with(During::Never, 0).until_next_look(), None);
    let wait = with(During::FourHours, 3600).until_next_look().unwrap();
    assert!((3 * 3600 - 5..=3 * 3600).contains(&wait), "{wait}");
    // überfällig: kurz nach dem Start, nicht mitten hinein
    assert!((1..=60).contains(&with(During::Hour, DAY).until_next_look().unwrap()));
    // ein vergeblicher Versuch wird nicht in jedem Bild wiederholt
    let mut a = with(During::Hour, DAY);
    a.updates.look(true, When::During, || {});
    assert_eq!(a.until_next_look(), None, "läuft schon");
    Updates::set(&a.updates.state, UpdState::Failed("kein Netz".into()));
    assert!(a.until_next_look().unwrap() > 3500);
}

#[test]
fn a_find_waits_until_nobody_writes_and_is_told_once() {
    let ctx = egui::Context::default();
    let mut a = app(|_| {});
    a.start_edit(0, false, None);
    a.updates.look(true, When::During, || {});
    a.report(&ctx, "99.0.0");
    assert!(!a.updates.show && a.updates.quiet);
    a.commit_edit();
    a.report(&ctx, "99.0.0");
    assert!(a.updates.show);
    a.updates.close();
    a.updates.look(true, When::Close, || {});
    a.report(&ctx, "99.0.0");
    assert!(!a.updates.show, "schon weggeklickt");
    a.report(&ctx, "99.0.1");
    a.updates.look(true, When::Close, || {});
    a.report(&ctx, "99.0.1");
    assert!(a.updates.show, "eine noch neuere");
}

/// Im Fenster steht der ganze Text ab dem Anfang, ohne die Zeichen des Markdowns.
#[test]
fn the_window_shows_formatted_notes_from_the_top() {
    let mut p = super::super::buttons::Probe::new(0);
    p.app.offer_update(NOTES);
    let (_, texts) = p.frames(vec![], 4);
    let has = |t: &str| texts.iter().any(|(_, x)| x == t);
    assert!(has("Highlights") && has("Font") && has("#252"), "{texts:?}");
    assert!(!texts.iter().any(|(_, t)| t.contains("**") || t.contains("## ")), "{texts:?}");
    // das Rechteck beginnt am Zeilenanfang, der Link steht an seinem Ende
    let at = texts.iter().find(|(_, t)| t == "#252").unwrap().0.right_center() - egui::vec2(8.0, 0.0);
    p.click(at);
    assert!(p.outside.iter().any(|o| o.contains("/pull/252")), "{:?}", p.outside);
}

/// Text wie in einem echten Release.
pub(in crate::app) const NOTES: &str = include_str!("notes/sample.md");
