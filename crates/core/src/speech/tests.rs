//! Reihenfolge, Ablauf und Wahl der Stimme. Es gibt nur einen Vorleser: Alles Laufende steht in einem Test.

use super::*;

fn map() -> Map {
    let mut m = Map::new("Mitte");
    let a = m.add_child(m.root, "Eins\nzwei");
    m.add_child(a, "Eins A");
    let b = m.add_child(m.root, "Zu");
    m.add_child(b, "Versteckt");
    m.nodes[b].folded = true;
    let t = m.add_child(m.root, "Preise");
    m.nodes[t].table = Some(vec![vec!["Apfel".into(), "2".into()], vec!["".into(), "Birne".into()]]);
    m.nodes[t].callout = Some("Stand Mai".into());
    m.add_child(m.root, "…");
    m
}

#[test]
fn it_reads_what_is_shown_in_order() {
    let m = map();
    let texts = |from: &[NodeId]| passages(&m, from).into_iter().map(|p| p.1).collect::<Vec<_>>();
    assert_eq!(texts(&[m.root]), ["Mitte", "Eins zwei", "Eins A", "Zu", "Preise. Apfel, 2. Birne. Stand Mai"]);
    assert_eq!(texts(&[1, 2]), ["Eins zwei", "Eins A"], "ein Unterpunkt nicht doppelt");
    let mut s = Session::new(m);
    assert_eq!(s.execute("speech.passages", json!({"id": 1})).unwrap()["count"], 2);
}

#[test]
fn it_reads_to_the_end_and_stops_on_demand() {
    let m = map();
    // der Rechner der Prüfung hat vielleicht keine Stimme: dann sagt es das
    let t = start(passages(&m, &[m.root]), "de", 0, true, || {}).unwrap();
    let end = wait(t);
    println!("Ergebnis: {end:?}");
    assert!(end == State::Quiet || matches!(&end, State::Failed(e) if e == voice::NO_VOICE), "{end:?}");
    #[cfg(target_os = "linux")]
    assert_eq!(end, State::Quiet);

    let long = vec![(7, "Ein langer Satz, der nicht zu Ende gelesen wird. ".repeat(200)); 500];
    let t = start(long.clone(), "de", 0, true, || {}).unwrap();
    assert_eq!(state(t), State::Reading(7));
    let next = start(long, "de", 0, true, || {}).unwrap();
    assert_eq!(state(t), State::Quiet, "ein neuer Auftrag löst den alten ab");
    let begun = std::time::Instant::now();
    stop();
    assert!(state(next) == State::Quiet && begun.elapsed().as_secs() < 5);
    assert!(start(Vec::new(), "de", 0, true, || {}).is_err());
}

#[test]
fn the_usual_voice_of_the_language_is_chosen() {
    let list = "Albert              en_US    # Hello!\nAnna                de_DE    # Hallo!\nDaniel              en_GB    # Hello!\nEddy (Deutsch (Deutschland)) de_DE    # Hallo!\nSamantha            en_US    # Hello!\nZuzana              cs_CZ    # Ahoj";
    let pick = |l| voice::pick(list, l);
    assert_eq!(pick("de_AT.UTF-8").as_deref(), Some("Anna"));
    assert_eq!(pick("en").as_deref(), Some("Daniel"));
    assert_eq!(pick("en-US").as_deref(), Some("Samantha"));
    assert_eq!(pick("cs").as_deref(), Some("Zuzana"));
    assert_eq!(pick("ja"), None);
    assert_eq!(voice::pick("Eddy (Deutsch (Deutschland)) de_DE    # Hallo!", "de").as_deref(), Some("Eddy (Deutsch (Deutschland))"));
}

#[test]
fn the_pace_goes_from_a_third_to_threefold() {
    assert_eq!([-10, 0, 10].map(voice::words), [58, 175, 525]);
}
