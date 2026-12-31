//! Terminplan: Abhängigkeiten zwischen Aufgaben (Ende → Start), Nachrücken der Nachfolger und
//! kritischer Pfad. Gerechnet wird in Tagnummern ([`crate::more::day_number`]) und Arbeitstagen
//! (Montag bis Freitag).

use crate::engine::{always, cmd, CommandSpec, Session};
use crate::model::{date_day, Map, Node, NodeId, P_AFTER, P_BASELINE, TASK_END, TASK_START};
use crate::more::workdays;
use serde_json::{json, Value as Json};
use std::collections::{HashMap, HashSet, VecDeque};

mod rows;
pub use rows::{rows, Row};

/// `to` beginnt erst nach dem Ende von `from`, dazwischen mindestens `lag` Arbeitstage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Link {
    pub from: NodeId,
    pub to: NodeId,
    pub lag: u32,
}

/// Start und Ende einer Aufgabe als Tagnummern.
pub type Dates = (Option<i64>, Option<i64>);

/// Was sich an der Aufgabe geändert hat: bestimmt, wie sie hinter ihre Vorgänger rückt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// verschoben: die Dauer bleibt
    Move,
    /// nur der Start: das Ende bleibt, wo es geht
    Start,
    /// nur das Ende: der Start bleibt
    End,
}

const MAX_LAG: u32 = 1000;

fn is_workday(day: i64) -> bool {
    // 1970-01-01 war ein Donnerstag: Wochentag 0 = Montag
    (day + 3).rem_euclid(7) < 5
}

/// Tagnummer als JJJJ-MM-TT.
pub fn day_iso(day: i64) -> String {
    let z = day + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

pub fn dates_of(n: &Node) -> Dates {
    let d = |k| n.attr(k).and_then(date_day);
    (d(TASK_START), d(TASK_END))
}

/// Erster und letzter Tag; ein fehlendes Datum ist gleich dem anderen.
fn span((s, e): Dates) -> Option<(i64, i64)> {
    Some((s.or(e)?, e.or(s)?))
}

/// Arbeitstage nach `day` bis einschließlich `last`.
fn workdays_after(day: i64, last: i64) -> i64 {
    if last > day { workdays(day + 1, last) } else { 0 }
}

/// Ursprünglicher Plan einer Aufgabe: erster und letzter Tag.
pub fn baseline(n: &Node) -> Option<(i64, i64)> {
    let (s, e) = n.prop(P_BASELINE)?.split_once('/')?;
    let d = date_day;
    Some((d(s)?, d(e)?)).filter(|(s, e)| s <= e)
}

/// Verzug des Endes gegenüber dem ursprünglichen Plan in Arbeitstagen (negativ = früher fertig).
pub fn delay(n: &Node) -> Option<i64> {
    let (_, planned) = baseline(n)?;
    let (_, end) = span(dates_of(n))?;
    Some(workdays_after(planned, end) - workdays_after(end, planned))
}

/// Tag des `n`-ten Arbeitstags ab `day` (einschließlich) in Richtung `step`.
pub(crate) fn nth_workday(mut day: i64, n: i64, step: i64) -> i64 {
    let mut left = n;
    loop {
        if is_workday(day) {
            left -= 1;
            if left <= 0 {
                return day;
            }
        }
        day += step;
    }
}

/// Einträge der Eigenschaft: Kennung des Vorgängers, wahlweise mit `@Abstand`.
pub fn entries(n: &Node) -> Vec<(&str, u32)> {
    let Some(v) = n.prop(P_AFTER) else { return Vec::new() };
    v.split_whitespace()
        .map(|t| match t.rsplit_once('@') {
            Some((uid, lag)) if lag.parse::<u32>().is_ok() => (uid, lag.parse::<u32>().unwrap_or(0).min(MAX_LAG)),
            _ => (t, 0),
        })
        .collect()
}

fn write_entries(n: &mut Node, list: &[(String, u32)]) {
    let v: Vec<String> = list.iter().map(|(u, lag)| if *lag > 0 { format!("{u}@{lag}") } else { u.clone() }).collect();
    n.set_prop(P_AFTER, Some(&v.join(" ")));
}

/// Kennungen der Vorgänger in kopierten Punkten auf die Kopien umstellen (`alt` → `neu`).
pub(crate) fn rename_uids(n: &mut Node, new: &HashMap<String, String>) {
    if n.prop(P_AFTER).is_none() {
        return;
    }
    let list: Vec<(String, u32)> = entries(n).into_iter().map(|(u, lag)| (new.get(u).cloned().unwrap_or_else(|| u.to_string()), lag)).collect();
    write_entries(n, &list);
}

/// Kennungen aller Vorgänger, die in `n` stehen.
pub(crate) fn after_uids(n: &Node) -> Vec<String> {
    entries(n).into_iter().map(|(u, _)| u.to_string()).collect()
}

/// Alle Abhängigkeiten der Map. Verweise auf gelöschte Punkte zählen nicht.
pub fn links(map: &Map) -> Vec<Link> {
    let users: Vec<NodeId> = (0..map.nodes.len()).filter(|&i| map.nodes[i].alive && map.nodes[i].prop(P_AFTER).is_some()).collect();
    if users.is_empty() {
        return Vec::new();
    }
    let by_uid: HashMap<&str, NodeId> = map.nodes.iter().enumerate().filter(|(_, n)| n.alive && !n.uid.is_empty()).map(|(i, n)| (n.uid.as_str(), i)).collect();
    let mut out: Vec<Link> = Vec::new();
    for to in users {
        for (uid, lag) in entries(&map.nodes[to]) {
            if let Some(&from) = by_uid.get(uid) {
                if from != to && !out.iter().rev().take_while(|l| l.to == to).any(|l| l.from == from) {
                    out.push(Link { from, to, lag });
                }
            }
        }
    }
    out
}

/// Abhängigkeiten, nach einem Ende geordnet.
fn grouped(links: &[Link], key: impl Fn(&Link) -> NodeId) -> HashMap<NodeId, Vec<Link>> {
    let mut m: HashMap<NodeId, Vec<Link>> = HashMap::new();
    for l in links {
        m.entry(key(l)).or_default().push(*l);
    }
    m
}

/// Punkte in einer Reihenfolge, in der jeder Vorgänger vor seinen Nachfolgern kommt. Punkte in
/// einem Kreis (nur in fremden Dateien möglich) fehlen.
pub(crate) fn ordered(links: &[Link]) -> Vec<NodeId> {
    let mut open: HashMap<NodeId, usize> = HashMap::new();
    for l in links {
        open.entry(l.from).or_default();
        *open.entry(l.to).or_default() += 1;
    }
    let out_links = grouped(links, |l| l.from);
    let mut start: Vec<NodeId> = open.iter().filter(|(_, &n)| n == 0).map(|(&i, _)| i).collect();
    start.sort_unstable();
    let mut queue: VecDeque<NodeId> = start.into();
    let mut out = Vec::new();
    while let Some(i) = queue.pop_front() {
        out.push(i);
        for l in out_links.get(&i).into_iter().flatten() {
            if let Some(n) = open.get_mut(&l.to) {
                *n -= 1;
                if *n == 0 {
                    queue.push_back(l.to);
                }
            }
        }
    }
    out
}

/// Frühester erlaubter Start nach einem Ende, oder `None`, wenn `start` schon spät genug liegt.
fn must_start(start: i64, pred_end: i64, lag: u32) -> Option<i64> {
    let gap = (pred_end + 1..start).filter(|&d| is_workday(d)).take(lag as usize).count();
    if start > pred_end && gap >= lag as usize {
        return None;
    }
    Some(nth_workday(pred_end + 1, i64::from(lag) + 1, 1))
}

/// Aufgabe auf einen neuen Start schieben, mit gleich vielen Arbeitstagen.
fn shifted(d: Dates, start: i64) -> Dates {
    let Some((s, e)) = span(d) else { return d };
    let wd = workdays(s, e);
    let end = if wd == 0 { start + (e - s) } else { nth_workday(start, wd, 1) };
    (d.0.map(|_| start), d.1.map(|_| end))
}

/// Termine nach einer Änderung an `id` (mit den neuen Daten `dates`): `id` selbst rückt hinter seine
/// Vorgänger, alle Nachfolger rücken nach hinten, soweit nötig. Nach vorne rückt nichts, Lücken
/// bleiben also als Puffer erhalten. Liefert nur Aufgaben, deren Daten von der Map bzw. von `dates`
/// abweichen.
pub fn pushed(map: &Map, links: &[Link], id: NodeId, dates: Dates, change: Change) -> Vec<(NodeId, Dates)> {
    if links.is_empty() {
        return Vec::new();
    }
    let preds = grouped(links, |l| l.to);
    let succs = grouped(links, |l| l.from);
    let mut now: HashMap<NodeId, Dates> = HashMap::from([(id, dates)]);
    let mut out = Vec::new();
    let needed = |now: &HashMap<NodeId, Dates>, i: NodeId, d: Dates| -> Option<i64> {
        let (start, _) = span(d)?;
        preds
            .get(&i)?
            .iter()
            .filter_map(|l| {
                let (_, e) = span(now.get(&l.from).copied().unwrap_or_else(|| dates_of(&map.nodes[l.from])))?;
                must_start(start, e, l.lag)
            })
            .max()
    };
    if let Some(start) = needed(&now, id, dates).filter(|_| change != Change::End) {
        let new = match change {
            Change::Start => (dates.0.map(|_| start), dates.1.map(|e| e.max(start))),
            _ => shifted(dates, start),
        };
        now.insert(id, new);
        out.push((id, new));
    }
    // alles, was direkt oder über andere von `id` abhängt
    let mut later: HashSet<NodeId> = HashSet::new();
    let mut stack = vec![id];
    while let Some(i) = stack.pop() {
        for l in succs.get(&i).into_iter().flatten() {
            if l.to != id && later.insert(l.to) {
                stack.push(l.to);
            }
        }
    }
    for i in ordered(links).into_iter().filter(|i| later.contains(i)) {
        let d = dates_of(&map.nodes[i]);
        if let Some(start) = needed(&now, i, d) {
            let new = shifted(d, start);
            now.insert(i, new);
            out.push((i, new));
        }
    }
    out
}

/// Wendet [`pushed`] auf die Map an und liefert die geänderten Punkte.
pub(crate) fn push(map: &mut Map, id: NodeId, change: Change) -> Vec<NodeId> {
    let list = pushed(map, &links(map), id, dates_of(&map.nodes[id]), change);
    for (i, (s, e)) in &list {
        for (key, v) in [(TASK_START, s), (TASK_END, e)] {
            if let Some(v) = v {
                map.nodes[*i].set_attr(key, Some(&day_iso(*v)));
            }
        }
    }
    list.into_iter().map(|(i, _)| i).collect()
}

/// Ein zusammengeführter Punkt hat die Vorgänger und Nachfolger beider: Hinge er damit von sich selbst
/// ab, fallen diese Vorgänger weg. Danach rücken er und seine Nachfolger nach.
pub(crate) fn settle(map: &mut Map, id: NodeId) {
    let all = links(map);
    let circle: HashSet<String> = all.iter().filter(|l| l.to == id && reaches(&all, id, l.from)).map(|l| map.nodes[l.from].uid.clone()).collect();
    let own = map.nodes[id].uid.clone();
    let old = entries(&map.nodes[id]);
    let list: Vec<(String, u32)> = old.iter().filter(|(u, _)| *u != own && !circle.contains(*u)).map(|(u, l)| (u.to_string(), *l)).collect();
    if list.len() < old.len() {
        write_entries(&mut map.nodes[id], &list);
    }
    push(map, id, Change::Move);
}

/// Puffer je Aufgabe in Arbeitstagen: so weit lässt sie sich verschieben, ohne das Ende des
/// ganzen Plans zu verschieben. 0 = kritisch. `tasks` sind die Aufgaben mit ihren Daten.
pub fn slack(tasks: &[(NodeId, Dates)], links: &[Link]) -> HashMap<NodeId, i64> {
    let spans: HashMap<NodeId, (i64, i64)> = tasks.iter().filter_map(|&(i, d)| Some((i, span(d)?))).collect();
    let Some(plan_end) = spans.values().map(|s| s.1).max() else { return HashMap::new() };
    // spätestes Ende, von hinten nach vorne
    let mut latest: HashMap<NodeId, i64> = spans.keys().map(|&i| (i, plan_end)).collect();
    let succs = grouped(links, |l| l.from);
    for i in ordered(links).into_iter().rev() {
        let Some(&(_, end)) = spans.get(&i) else { continue };
        let mut lf = plan_end;
        for l in succs.get(&i).into_iter().flatten() {
            let (Some(&(s, e)), Some(&next_end)) = (spans.get(&l.to), latest.get(&l.to)) else { continue };
            let wd = workdays(s, e);
            let next_start = if wd == 0 { next_end - (e - s) } else { nth_workday(next_end, wd, -1) };
            let last = if l.lag == 0 { next_start - 1 } else { nth_workday(next_start - 1, i64::from(l.lag), -1) - 1 };
            lf = lf.min(last);
        }
        latest.insert(i, lf.max(end));
    }
    spans.into_iter().map(|(i, (_, e))| (i, workdays_after(e, latest[&i]))).collect()
}

/// Alle Aufgaben mit Datum.
pub fn tasks(map: &Map) -> Vec<(NodeId, Dates)> {
    map.preorder().into_iter().map(|i| (i, dates_of(&map.nodes[i]))).filter(|(_, d)| span(*d).is_some()).collect()
}

fn reaches(links: &[Link], from: NodeId, to: NodeId) -> bool {
    let succs = grouped(links, |l| l.from);
    let mut seen = HashSet::from([from]);
    let mut stack = vec![from];
    while let Some(i) = stack.pop() {
        if i == to {
            return true;
        }
        stack.extend(succs.get(&i).into_iter().flatten().map(|l| l.to).filter(|&n| seen.insert(n)));
    }
    false
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!("task.link", "Aufgaben verknüpfen", ["Ansicht", "Gantt"], None, "{from: id|Pfad, to: id|Pfad, lag?: Arbeitstage dazwischen} – `to` beginnt erst nach dem Ende von `from`; liegt `to` zu früh, rückt es mit seinen Nachfolgern nach. Eine vorhandene Verknüpfung bekommt den neuen Abstand", always, |s, p| {
            let (from, to) = ends(s, p)?;
            let lag = match p.get("lag") {
                None | Some(Json::Null) => 0,
                Some(v) => v.as_u64().filter(|&l| l <= u64::from(MAX_LAG)).ok_or_else(|| format!("`lag`: ganze Arbeitstage von 0 bis {MAX_LAG}"))? as u32,
            };
            for i in [from, to] {
                if span(dates_of(&s.map.nodes[i])).is_none() {
                    return Err(format!("„{}“ hat noch kein Datum", s.map.nodes[i].text));
                }
            }
            if from == to || reaches(&links(&s.map), to, from) {
                return Err("Die Aufgaben würden im Kreis voneinander abhängen".into());
            }
            let uid = s.map.ensure_uid(from);
            let mut list: Vec<(String, u32)> = entries(&s.map.nodes[to]).into_iter().filter(|(u, _)| *u != uid).map(|(u, l)| (u.to_string(), l)).collect();
            list.push((uid, lag));
            write_entries(&mut s.map.nodes[to], &list);
            let moved = push(&mut s.map, to, Change::Move);
            Ok(json!({"from": from, "to": to, "lag": lag, "moved": moved}))
        }),
        cmd!("task.unlink", "Verknüpfung lösen", ["Ansicht", "Gantt"], None, "{to: id|Pfad, from?: id|Pfad} – Abhängigkeit entfernen; ohne `from` alle Vorgänger von `to`. Die Termine bleiben", always, |s, p| {
            let to = match p.get("to") {
                None | Some(Json::Null) => s.sel,
                v => s.node_ref(v)?,
            };
            let from = match p.get("from") {
                None | Some(Json::Null) => None,
                v => Some(s.node_ref(v)?),
            };
            let uid = from.map(|f| s.map.nodes[f].uid.clone());
            let all = entries(&s.map.nodes[to]).len();
            let list: Vec<(String, u32)> = entries(&s.map.nodes[to]).into_iter().filter(|(u, _)| uid.as_deref().is_some_and(|x| x != *u)).map(|(u, l)| (u.to_string(), l)).collect();
            if list.len() == all {
                return Err("Die Aufgabe hat keinen solchen Vorgänger".into());
            }
            write_entries(&mut s.map.nodes[to], &list);
            Ok(json!({"removed": all - list.len()}))
        }),
        cmd!("task.keepPlan", "Plan festhalten", ["Ansicht", "Gantt"], None, "{} – die jetzigen Termine aller Aufgaben als ursprünglichen Plan merken, um spätere Änderungen damit zu vergleichen; ersetzt einen früher festgehaltenen Plan", always, |s, _p| {
            let list = tasks(&s.map);
            if list.is_empty() {
                return Err("Noch keine Aufgaben mit Datum".into());
            }
            clear_baseline(&mut s.map);
            for (i, d) in &list {
                if let Some((a, b)) = span(*d) {
                    s.map.nodes[*i].set_prop(P_BASELINE, Some(&format!("{}/{}", day_iso(a), day_iso(b))));
                }
            }
            Ok(json!({"tasks": list.len()}))
        }),
        cmd!("task.dropPlan", "Festgehaltenen Plan löschen", ["Ansicht", "Gantt"], None, "{} – den mit task.keepPlan gemerkten Plan löschen; die Termine bleiben", always, |s, _p| {
            Ok(json!({"tasks": clear_baseline(&mut s.map)}))
        }),
    ]
}

fn clear_baseline(map: &mut Map) -> usize {
    let mut n = 0;
    map.nodes.change(|node| node.prop(P_BASELINE).is_some(), |node| {
        node.set_prop(P_BASELINE, None);
        n += 1;
    });
    n
}

fn ends(s: &Session, p: &Json) -> crate::engine::Result<(NodeId, NodeId)> {
    let one = |k: &str| match p.get(k) {
        None | Some(Json::Null) => Err(format!("`{k}` fehlt")),
        v => s.node_ref(v),
    };
    Ok((one("from")?, one("to")?))
}

#[cfg(test)]
mod tests;
