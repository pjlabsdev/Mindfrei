//! Startmindmap: ein vollständiges Projekt mit Phasen, Terminen, Abhängigkeiten, Budget, Team und
//! Risiken. Die Termine liegen um den heutigen Tag, die Gantt-Ansicht zeigt also immer ein
//! laufendes Projekt. Die zweite Seite erklärt die ersten Schritte.

use super::*;
use crate::i18n::tr;
use crate::model::{Arrow, Page, P_AFTER, P_BASELINE, P_MILESTONE, TAGS, TASK_END, TASK_OWNER, TASK_PROGRESS, TASK_START};
use crate::plan::day_iso;
use std::collections::HashMap;

mod first_steps;
mod schedule;
use schedule::{Job, PHASES, TODAY};
#[cfg(test)]
mod tests;

/// Ohne Systemuhr (im Browser) gilt dieser Tag: 2027-01-04, ein Montag.
const FALLBACK_DAY: i64 = 20822;

pub(super) fn welcome_map() -> Map {
    let mut m = project(views::current_day().unwrap_or(FALLBACK_DAY));
    m.page_title = tr("Projekt").into();
    m.pages.push(Page { title: tr("Erste Schritte").into(), map: first_steps::first_steps() });
    m
}

/// Tagnummer eines Projekttags (Arbeitstage ab Montag des Projektstarts).
fn day_of(today: i64, workday: i64) -> i64 {
    // 1970-01-01 war ein Donnerstag: Wochentag 0 = Montag
    let monday = today - (today + 3).rem_euclid(7);
    let d = workday - TODAY;
    monday + d.div_euclid(5) * 7 + d.rem_euclid(5)
}

fn project(today: i64) -> Map {
    let mut m = Map::new(tr("Neuer Onlineshop"));
    let root = m.root;
    m.nodes[root].note = tr("Beispielprojekt: Ansicht › Gantt zeigt denselben Plan als Zeitplan mit Abhängigkeiten und Meilensteinen. Alles lässt sich ändern oder löschen.").into();
    frame(&mut m);
    let mut ids: HashMap<&str, NodeId> = HashMap::new();
    for (i, p) in PHASES.iter().enumerate() {
        let side = if i < 3 { Side::Right } else { Side::Left };
        let phase = main(&mut m, p.text, p.icon, side);
        for j in p.jobs {
            let id = add_job(&mut m, phase, j, today);
            ids.insert(j.key, id);
        }
    }
    for j in PHASES.iter().flat_map(|p| p.jobs) {
        let before: Vec<String> = j.after.iter().filter_map(|k| ids.get(k)).map(|&id| m.ensure_uid(id)).collect();
        if let Some(&id) = ids.get(j.key) {
            m.nodes[id].set_prop(P_AFTER, Some(&before.join(" ")));
        }
    }
    budget(&mut m);
    team(&mut m);
    risks(&mut m, &ids);
    if let Some(&id) = ids.get("start") {
        m.nodes[id].callout = Some(tr("Ziel: vor der Hauptsaison online").into());
    }
    m
}

fn main(m: &mut Map, text: &str, icon: &str, side: Side) -> NodeId {
    let id = m.add_child(m.root, tr(text));
    m.nodes[id].side = side;
    m.nodes[id].icons.push(icon.into());
    id
}

fn add_job(m: &mut Map, phase: NodeId, j: &Job, today: i64) -> NodeId {
    let id = m.add_child(phase, tr(j.text));
    let n = &mut m.nodes[id];
    let day = |d: i64| day_iso(day_of(today, d));
    n.set_attr(TASK_START, Some(&day(j.from)));
    n.set_attr(TASK_END, Some(&day(j.to)));
    n.set_attr(TASK_OWNER, Some(j.owner));
    n.set_attr(TASK_PROGRESS, Some(&format!("{}%", j.done)));
    n.set_prop(P_BASELINE, Some(&format!("{}/{}", day(j.from - j.late.0), day(j.to - j.late.1))));
    if j.milestone {
        n.set_prop(P_MILESTONE, Some("true"));
        n.icons.push("flag".into());
        n.bold = true;
    } else {
        n.icons.push(format!("{}%", j.done));
    }
    if !j.note.is_empty() {
        n.note = tr(j.note).into();
    }
    id
}

/// Ziele und Umfang.
fn frame(m: &mut Map) {
    let b = main(m, "Ziele und Umfang", "trophy", Side::Right);
    for (head, items) in [
        ("Ziele", &["5000 Bestellungen im ersten Jahr", "Ein Drittel weniger Aufwand je Bestellung", "Seiten laden in unter zwei Sekunden"][..]),
        ("Im Umfang", &["1200 Produkte in drei Sprachen", "Kundenkonto, Retouren, Gutscheine"]),
        ("Nicht im Umfang", &["Kassen in den Filialen", "Eigene App"]),
    ] {
        let h = m.add_child(b, tr(head));
        for t in items {
            m.add_child(h, tr(t));
        }
    }
}

/// Budget als Tabelle: Planung und bisherige Ausgaben in tausend Euro.
fn budget(m: &mut Map) {
    let b = main(m, "Budget", "money", Side::Left);
    let id = m.add_child(b, tr("Kosten in tausend Euro"));
    let rows = [("Planung und Design", 24, 25), ("Umsetzung", 42, 16), ("Inhalte und Recht", 14, 6), ("Test und Abnahme", 8, 0), ("Markteinführung", 12, 0)];
    let mut t = vec![vec![tr("Bereich").to_string(), tr("Geplant").into(), tr("Ausgegeben").into()]];
    t.extend(rows.iter().map(|(n, plan, spent)| vec![tr(n).to_string(), plan.to_string(), spent.to_string()]));
    let sum = |f: fn(&(&str, i32, i32)) -> i32| rows.iter().map(f).sum::<i32>().to_string();
    t.push(vec![tr("Gesamt").into(), sum(|r| r.1), sum(|r| r.2)]);
    // Zahlen rechtsbündig, Summe fett
    let last = t.len() - 1;
    let mut fmt: Vec<String> = (0..last).flat_map(|r| [format!("c {r} 1 hright"), format!("c {r} 2 hright")]).collect();
    fmt.extend([format!("c {last} 0 b1"), format!("c {last} 1 b1,hright"), format!("c {last} 2 b1,hright")]);
    m.nodes[id].table = Some(t);
    mindfrei_core::table::set_fmt(&mut m.nodes[id], mindfrei_core::table::TableFmt::decode(&fmt.join(";")));
}

fn team(m: &mut Map) {
    let b = main(m, "Team", "group", Side::Left);
    for (i, (name, role)) in [("Anna", "Projektleitung"), ("Ben", "Entwicklung"), ("Clara", "Konzept und Gestaltung"), ("David", "Technik und Betrieb"), ("Eva", "Inhalte und Marketing")].iter().enumerate() {
        let id = m.add_child(b, &format!("{name} – {}", tr(role)));
        m.nodes[id].icons.push(format!("avatar-{}", i + 1));
    }
}

/// Risiken mit Ampel und Gegenmaßnahme; das wichtigste zeigt auf die betroffene Aufgabe.
fn risks(m: &mut Map, ids: &HashMap<&str, NodeId>) {
    let b = main(m, "Risiken", "messagebox_warning", Side::Right);
    for (risk, light, action, hits) in [
        ("Zahlungsanbieter schaltet zu spät frei", "light-yellow", "Antrag sofort stellen, zweiten Anbieter bereithalten", Some("zahlung")),
        ("Produktdaten sind unvollständig", "light-red", "Fehlende Daten wöchentlich mit dem Einkauf klären", None),
        ("Ausfall in der Entwicklung", "light-green", "Wissen teilen, Vertretung ist benannt", None),
    ] {
        let id = m.add_child(b, tr(risk));
        m.nodes[id].icons.push(light.into());
        m.nodes[id].set_attr(TAGS, Some(tr("Risiko")));
        m.add_child(id, tr(action));
        if let Some(&to) = hits.and_then(|k| ids.get(k)) {
            m.arrows.push(Arrow { from: id, to, label: tr("betrifft").into(), color: None, bend: None, look: None });
        }
    }
}
