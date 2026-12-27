//! Suche nach Updates beim Schließen und Beenden.

use super::tests::*;
use super::*;

fn choose(on_close: bool, on_quit: bool) {
    others(|a| (a.beh.updates.on_close, a.beh.updates.on_quit) = (on_close, on_quit));
}

fn quit(sim: &mut Sim, window: u64) {
    let ctx = sim.ctx.clone();
    with(window, |a| a.quit(&ctx));
    refresh(&ctx);
    sim.run();
}

fn looking() -> Vec<u64> {
    open_ones().into_iter().filter(|w| with(*w, |a| a.looks_for_updates())).collect()
}

#[test]
fn quitting_waits_for_the_answer() {
    let mut sim = three();
    choose(false, true);
    let w = open_ones()[1];
    quit(&mut sim, w);
    assert!(!sim.exited && open_ones().len() == 3);
    let [w] = looking()[..] else { panic!("genau ein Fenster sucht") };
    assert!(with(w, |a| a.updates.show && a.modal_open()));
    with(w, |a| a.answer_update(false));
    sim.run();
    assert!(sim.exited);
}

#[test]
fn a_new_version_is_offered_before_quitting() {
    let mut sim = three();
    choose(false, true);
    quit(&mut sim, 0);
    let w = looking()[0];
    with(w, |a| a.answer_update(true));
    sim.run();
    assert!(!sim.exited && with(w, |a| a.updates.show && a.last_update_check > 0));
    // „Beenden“ in diesem Fenster
    with(w, |a| a.updates.stop_waiting());
    sim.run();
    assert!(sim.exited);
}

#[test]
fn closing_again_does_not_wait() {
    let mut sim = Sim::new();
    choose(false, true);
    sim.close(ViewportId::ROOT);
    assert!(!sim.exited && looking() == [0]);
    sim.close(ViewportId::ROOT);
    assert!(sim.exited);
}

#[test]
fn nothing_is_asked_when_quitting_is_cancelled_or_switched_off() {
    let mut sim = three();
    choose(false, true);
    dirty(0);
    quit(&mut sim, 0);
    assert!(looking().is_empty(), "erst die Änderungen");
    with(0, |a| a.resolve_confirmation(Decision::Cancel));
    sim.run();
    assert!(!sim.exited && looking().is_empty());
    with(0, |a| a.s.dirty = false);
    choose(false, false);
    quit(&mut sim, 0);
    assert!(sim.exited);
}

#[test]
fn a_closed_window_lets_another_one_look() {
    let mut sim = three();
    choose(true, false);
    let w = open_ones()[1];
    sim.close(id_of(w));
    let [other] = looking()[..] else { panic!("genau ein Fenster sucht") };
    assert!(!with(other, |a| a.updates.show), "still");
    with(other, |a| a.answer_update(false));
    sim.run();
    assert!(!sim.exited && open_ones().len() == 2);
    // das letzte Fenster beendet das Programm, vorher wird gesucht
    sim.close(id_of(open_ones()[1]));
    let w = looking()[0];
    with(w, |a| a.answer_update(false));
    sim.run();
    sim.close(id_of(w));
    assert!(!sim.exited && looking() == [w]);
    with(w, |a| a.answer_update(false));
    sim.run();
    assert!(sim.exited);
}

/// Mac ohne Fenster: Es bleibt versteckt, solange es nichts Neues gibt.
#[test]
fn without_a_window_only_a_new_version_shows_one() {
    for new in [false, true] {
        let mut sim = resting_sim(true);
        choose(false, true);
        quit(&mut sim, 0);
        assert!(!sim.exited && sim.hidden && looking() == [0]);
        with(0, |a| a.answer_update(new));
        sim.run();
        assert_eq!((sim.exited, sim.hidden), (!new, !new));
        desk(|d| (d.slots.clear(), d.quit = quit::Quit::No, d.rest = rest::Rest::No));
        set_front(ViewportId::ROOT);
    }
}

#[test]
fn closing_the_last_window_on_a_mac_looks_quietly() {
    let mut sim = Sim::new();
    desk(|d| d.stays = true);
    choose(true, false);
    sim.close(ViewportId::ROOT);
    assert!(resting() && sim.hidden && looking() == [0]);
    with(0, |a| a.answer_update(true));
    sim.run();
    assert!(!sim.exited && !sim.hidden && with(0, |a| a.updates.show));
}
