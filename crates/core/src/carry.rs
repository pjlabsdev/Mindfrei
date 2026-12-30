//! Was ein fremdes Format nicht kennt, steht in der Notiz unter „Weitere Angaben:“. So geht beim Export
//! nichts verloren, jedes Programm zeigt es an, und beim Öffnen in Mindfrei kommt es wieder an seinen Platz.

use std::borrow::Cow;

use crate::export::{below, ATTACHMENT, CALLOUT, FORMULA, SUMMARY};
use crate::model::{Node, TAGS, TASK_KEYS};

const HEAD: &str = "Weitere Angaben:";
pub(crate) const TABLE: &str = "Tabelle";

/// Notiz des Punkts samt allem, was das Format nicht selbst speichert; `knows` nennt, was es selbst speichert.
pub(crate) fn note<'a>(n: &'a Node, knows: &[&str]) -> Cow<'a, str> {
    let mut all = below(n, true);
    all.extend(n.formula.iter().filter(|f| !f.trim().is_empty()).map(|f| (FORMULA.to_string(), f.clone())));
    all.extend(n.table.iter().filter(|t| !t.is_empty()).map(|t| (TABLE.to_string(), rows(t))));
    all.retain(|(k, _)| !knows.contains(&k.as_str()));
    if all.is_empty() {
        return Cow::Borrowed(&n.note);
    }
    let mut s = n.note.clone();
    if !s.is_empty() {
        s.push_str("\n\n");
    }
    s.push_str(HEAD);
    for (k, v) in all {
        // weitere Zeilen eingerückt: So bleibt klar, wozu sie gehören
        s.push_str(&format!("\n{}: {}", k.replace('\n', " "), v.replace('\n', "\n  ")));
    }
    Cow::Owned(s)
}

/// Holt die Angaben aus [`note`] bei allen Punkten aller Seiten wieder aus der Notiz.
pub(crate) fn unpack(map: &mut crate::model::Map) {
    map.nodes.iter_mut().for_each(take);
    map.pages.iter_mut().for_each(|p| unpack(&mut p.map));
}

fn take(n: &mut Node) {
    // die letzte Zeile, in der nur die Überschrift steht; in einem Kommentar oder einer Zelle zählt sie nicht
    let alone = |&(at, _): &(usize, &str)| (at == 0 || n.note[..at].ends_with('\n')) && n.note[at + HEAD.len()..].starts_with('\n');
    let Some((at, _)) = n.note.rmatch_indices(HEAD).find(alone) else { return };
    let list = n.note[at + HEAD.len() + 1..].to_string();
    let mut entries: Vec<(String, String)> = Vec::new();
    let mut lines = list.split('\n');
    for line in lines.by_ref() {
        // eine ganz leere Zeile beendet die Liste: Danach hat jemand in einem anderen Programm weitergeschrieben
        if line.is_empty() {
            break;
        }
        match (line.strip_prefix("  "), line.split_once(": ").or_else(|| Some((line.strip_suffix(':')?, "")))) {
            (None, Some((k, v))) => entries.push((k.into(), v.into())),
            (more, _) => {
                let Some((_, v)) = entries.last_mut() else { return };
                v.push('\n');
                v.push_str(more.unwrap_or(line));
            }
        }
    }
    let before = &n.note[..at];
    let mut note = before.strip_suffix("\n\n").unwrap_or(before.trim_end_matches('\n')).to_string();
    let mut keep = |line: &str| {
        if !note.is_empty() {
            note.push('\n');
        }
        note.push_str(line);
    };
    for (k, v) in entries {
        match k.as_str() {
            CALLOUT => n.callout = Some(v),
            SUMMARY => n.summary = Some(v),
            FORMULA => n.formula = Some(v),
            TABLE => n.table = Some(cells(&v)),
            // die Datei selbst ist nicht dabei, nur ihr Name
            ATTACHMENT => keep(&format!("{k}: {v}")),
            // eigene Attribute und Kommentare darf es mehrfach geben
            k if k == TAGS || TASK_KEYS.contains(&k) => n.set_attr(k, Some(&v)),
            _ => n.attributes.push((k, v)),
        }
    }
    let after = lines.collect::<Vec<_>>().join("\n");
    if !after.trim().is_empty() {
        keep(&after);
    }
    n.note = note;
}

/// Tabelle als Zeilen „a | b“; Striche, Umbrüche und Schrägstriche in den Zellen sind mit `\` geschützt.
fn rows(t: &[Vec<String>]) -> String {
    let cell = |c: &String| c.replace('\\', "\\\\").replace('|', "\\|").replace('\n', "\\n");
    t.iter().map(|r| format!("\n{}", r.iter().map(cell).collect::<Vec<_>>().join(" | "))).collect()
}

fn cells(s: &str) -> Vec<Vec<String>> {
    let row = |line: &str| {
        let mut out = vec![String::new()];
        let mut chars = line.chars();
        while let Some(c) = chars.next() {
            let cell = out.last_mut().expect("beginnt mit einer Zelle");
            match c {
                '\\' => match chars.next() {
                    Some('n') => cell.push('\n'),
                    Some(c) => cell.push(c),
                    None => cell.push('\\'),
                },
                '|' => out.push(String::new()),
                c => cell.push(c),
            }
        }
        // je ein Leerzeichen gehört zum Trennstrich, alle weiteren zum Text
        let last = out.len() - 1;
        let bare = |(i, c): (usize, &String)| {
            let c = if i > 0 { c.strip_prefix(' ').unwrap_or(c) } else { c };
            if i < last { c.strip_suffix(' ').unwrap_or(c) } else { c }.to_string()
        };
        out.iter().enumerate().map(bare).collect::<Vec<_>>()
    };
    let mut t: Vec<Vec<String>> = s.trim_start_matches('\n').split('\n').map(row).collect();
    // gleich viele Zellen in jeder Zeile, auch wenn jemand die Notiz geändert hat
    let width = t.iter().map(Vec::len).max().unwrap_or(1);
    t.iter_mut().for_each(|r| r.resize(width, String::new()));
    t
}

#[cfg(test)]
mod tests;
