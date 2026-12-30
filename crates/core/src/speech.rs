//! Laut vorlesen: Reihenfolge der Punkte und der Ablauf im Hintergrund. Gesprochen wird mit der Stimme
//! des Systems (siehe [`voice`]), Punkt für Punkt, damit die Map zeigen kann, wo es gerade ist. Es
//! spricht immer nur einer: Ein neuer Auftrag beendet den vorigen.

use crate::engine::{always, cmd, str_param, CommandSpec, Result, Session};
use crate::model::{Map, NodeId};
use serde_json::{json, Value as Json};
use std::sync::{Mutex, MutexGuard, PoisonError};

#[cfg(not(target_arch = "wasm32"))]
mod voice;

/// Was gerade geschieht.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Quiet,
    Reading(NodeId),
    Failed(String),
}

#[derive(Default)]
struct Now {
    /// zählt die Aufträge; wer nicht mehr der letzte ist, hört auf
    ticket: u64,
    state: State,
    #[cfg(not(target_arch = "wasm32"))]
    child: Option<std::process::Child>,
}

static NOW: Mutex<Option<Now>> = Mutex::new(None);

/// Alle, die gerade darauf warten, dass das Vorlesen endet
static DONE: std::sync::Condvar = std::sync::Condvar::new();

fn lock() -> MutexGuard<'static, Option<Now>> {
    let mut g = NOW.lock().unwrap_or_else(PoisonError::into_inner);
    g.get_or_insert_default();
    g
}

fn with<T>(f: impl FnOnce(&mut Now) -> T) -> T {
    f(lock().get_or_insert_default())
}

/// Stand des Auftrags `ticket`; ist längst ein anderer dran, ist für ihn Ruhe.
pub fn state(ticket: u64) -> State {
    with(|n| if n.ticket == ticket { n.state.clone() } else { State::Quiet })
}

/// Hört sofort auf, wer auch immer gerade vorliest.
pub fn stop() {
    with(|n| {
        n.ticket += 1;
        n.state = State::Quiet;
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(mut c) = n.child.take() {
            let _ = c.kill();
            let _ = c.wait();
            voice::hush();
        }
    });
    DONE.notify_all();
}

/// Der vorgelesene Text eines Punkts: sein Text, bei Tabellen dazu die Zellen Zeile für Zeile, dann Callout und Zusammenfassung.
pub fn text_of(map: &Map, id: NodeId) -> String {
    let Some(n) = map.nodes.get(id).filter(|n| n.alive) else { return String::new() };
    let rows = n.table.iter().flatten().map(|r| r.iter().map(|c| c.trim()).filter(|c| !c.is_empty()).collect::<Vec<_>>().join(", "));
    let labels = [&n.callout, &n.summary].into_iter().flatten().map(|t| t.trim().to_string());
    let parts: Vec<String> = std::iter::once(n.text.trim().to_string()).chain(rows).chain(labels).filter(|t| !t.is_empty()).collect();
    parts.join(". ").chars().map(|c| if c.is_control() { ' ' } else { c }).collect()
}

/// Was vorgelesen wird: jeder Punkt aus `from` mit allen sichtbaren Unterpunkten, in Leserichtung.
/// Eingeklapptes bleibt still.
pub fn passages(map: &Map, from: &[NodeId]) -> Vec<(NodeId, String)> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    let mut stack: Vec<NodeId> = from.iter().rev().copied().collect();
    while let Some(id) = stack.pop() {
        let Some(n) = map.nodes.get(id).filter(|n| n.alive) else { continue };
        if !seen.insert(id) {
            continue;
        }
        let text = text_of(map, id);
        if text.chars().any(char::is_alphanumeric) {
            out.push((id, text));
        }
        if !n.folded {
            stack.extend(n.children.iter().rev().copied());
        }
    }
    out
}

/// Beginnt im Hintergrund vorzulesen und gibt den Auftrag zurück. `lang` ist ein Kürzel wie `de` oder
/// `en_GB`, `rate` das Tempo von -10 (ein Drittel) bis 10 (dreifach); `step` wird bei jedem neuen Punkt und am Ende gerufen; `mute` spricht ins Leere (Tests).
pub fn start(list: Vec<(NodeId, String)>, lang: &str, rate: i32, mute: bool, step: impl Fn() + Send + 'static) -> Result<u64> {
    if list.is_empty() {
        return Err("hier gibt es keinen Text zum Vorlesen".into());
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (lang, rate, mute, step);
        Err("im Browser geht das Vorlesen nicht".into())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        stop();
        let first = list[0].0;
        let ticket = with(|n| {
            n.ticket += 1;
            n.state = State::Reading(first);
            n.ticket
        });
        let lang = lang.to_string();
        let work = move || {
            let result = voice::open(&lang, rate.clamp(-10, 10), mute, ticket).and_then(|mut voice| {
                for (id, text) in &list {
                    if !with(|n| n.ticket == ticket && { n.state = State::Reading(*id); true }) {
                        return Ok(());
                    }
                    step();
                    voice.say(text)?;
                }
                Ok(())
            });
            with(|n| {
                if n.ticket == ticket {
                    n.state = result.err().map_or(State::Quiet, State::Failed);
                    n.child = None;
                }
            });
            DONE.notify_all();
            step();
        };
        std::thread::Builder::new().name("vorlesen".into()).spawn(work).map_err(|e| e.to_string())?;
        Ok(ticket)
    }
}

/// Wartet, bis der Auftrag fertig ist.
fn wait(ticket: u64) -> State {
    let reading = |n: &mut Option<Now>| n.as_ref().is_some_and(|n| n.ticket == ticket && matches!(n.state, State::Reading(_)));
    drop(DONE.wait_while(lock(), reading).unwrap_or_else(PoisonError::into_inner));
    state(ticket)
}

fn list(s: &Session, p: &Json) -> Result<Vec<(NodeId, String)>> {
    let from = if ["id", "path", "find"].iter().any(|k| p.get(k).is_some()) { s.target(p)? } else { s.map.root };
    Ok(passages(&s.map, &[from]))
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(query "speech.passages", "Text zum Vorlesen", ["Überprüfen", "Sprachausgabe"], None, "{id|path|find?: nur dieser Teilbaum} – Texte in der Reihenfolge, in der sie vorgelesen werden, ohne Eingeklapptes; liefert {count, passages: [{id, text}]}", always, |s, p| {
            let all = list(s, p)?;
            Ok(json!({"count": all.len(), "passages": all.iter().map(|(id, t)| json!({"id": id, "text": t})).collect::<Vec<_>>()}))
        }),
        cmd!(query "speech.read", "Laut vorlesen", ["Überprüfen", "Sprachausgabe"], None, "{id|path|find?: nur dieser Teilbaum, lang?: Sprache der Stimme (de, en_GB …), rate?: Tempo von -10 (langsam) bis 10 (schnell), 0 = normal, wait?: bool (erst antworten, wenn alles gelesen ist)} – liest die Map auf diesem Rechner mit der Stimme des Systems vor; liefert {count}", always, |s, p| {
            let all = list(s, p)?;
            let count = all.len();
            let lang = str_param(p, "lang").map_or_else(crate::spell::default_lang, str::to_string);
            let rate = p.get("rate").and_then(Json::as_i64).unwrap_or(0).clamp(-10, 10) as i32;
            let ticket = start(all, &lang, rate, cfg!(test), || {})?;
            if p.get("wait").and_then(Json::as_bool) == Some(true) {
                if let State::Failed(e) = wait(ticket) {
                    return Err(e);
                }
            }
            Ok(json!({"count": count}))
        }),
        cmd!(query "speech.stop", "Vorlesen beenden", ["Überprüfen", "Sprachausgabe"], None, "{} – hört sofort mit dem Vorlesen auf", always, |_, _| {
            stop();
            Ok(json!({}))
        }),
        cmd!(query "speech.status", "Stand des Vorlesens", ["Überprüfen", "Sprachausgabe"], None, "{} – {reading: bool, id?: gerade gelesener Punkt, error?: warum es nicht ging}", always, |_, _| {
            Ok(match with(|n| n.state.clone()) {
                State::Quiet => json!({"reading": false}),
                State::Reading(id) => json!({"reading": true, "id": id}),
                State::Failed(e) => json!({"reading": false, "error": e}),
            })
        }),
    ]
}

#[cfg(test)]
mod tests;
