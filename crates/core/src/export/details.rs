//! Was an einem Punkt hängt, aber auf der Map nur als Symbol zu sehen ist: Notiz, Kommentare, Link,
//! Anhänge und eigene Attribute, im Wortlaut für Papier und Dokumente.

use crate::model::{normalize_date, Node, COMMENT, TAGS, TASK_END, TASK_KEYS, TASK_PROGRESS, TASK_START};

/// Aufgabenangabe zum Lesen, wie die Beschriftungen auf Deutsch: „05.01.2026“ statt „2026-01-05“, „40 %“ statt „40“.
pub fn readable(key: &str, value: &str) -> String {
    let v = value.trim();
    match key {
        TASK_PROGRESS => format!("{} %", v.trim_end_matches('%').trim_end()),
        TASK_START | TASK_END => normalize_date(v).map_or_else(|| v.to_string(), |iso| crate::office::date(&iso)),
        _ => v.to_string(),
    }
}

/// Hat der Punkt etwas, das auf der Map nur als Symbol oder gar nicht zu sehen ist?
pub fn has_details(n: &Node) -> bool {
    !n.note.trim().is_empty() || n.link.is_some() || !rest(n, false).is_empty()
}

pub(crate) const ATTACHMENT: &str = "Anhang";
pub(crate) const CALLOUT: &str = "Callout";
pub(crate) const FORMULA: &str = "Formel";
pub(crate) const SUMMARY: &str = "Zusammenfassung";

/// Kommentare, Anhänge und eigene Attribute als (Bezeichnung, Inhalt); mit `tasks` auch Aufgabe und Tags.
pub fn rest(n: &Node, tasks: bool) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = Vec::new();
    if tasks {
        v.extend(TASK_KEYS.iter().filter_map(|k| Some((k.to_string(), n.attr(k)?.to_string()))));
        let tags = n.tags();
        if !tags.is_empty() {
            v.push((TAGS.into(), tags.join(", ")));
        }
    }
    v.extend(n.attributes.iter().filter(|(k, _)| k == COMMENT).cloned());
    v.extend(crate::more::attachments(n).into_iter().map(|(name, _)| (ATTACHMENT.to_string(), name)));
    v.extend(n.attributes.iter().filter(|(k, _)| k != COMMENT && k != TAGS && !TASK_KEYS.contains(&k.as_str())).cloned());
    v.retain(|(_, t)| !t.trim().is_empty());
    v
}

/// Beschriftungen, die auf der Map neben dem Punkt stehen, als (Bezeichnung, Text). In einem Dokument
/// ohne Zeichnung wären sie sonst verloren.
pub(crate) fn labels(n: &Node) -> impl Iterator<Item = (String, String)> + '_ {
    [(CALLOUT, &n.callout), (SUMMARY, &n.summary)].into_iter().filter_map(|(k, t)| Some((k.to_string(), t.as_deref().map(str::trim).filter(|t| !t.is_empty())?.to_string())))
}

/// Alles, was in einem Dokument unter Notiz und Link des Punkts steht, samt [`labels`].
pub(crate) fn below(n: &Node, tasks: bool) -> Vec<(String, String)> {
    labels(n).chain(rest(n, tasks)).collect()
}

/// Bezeichnung aus [`below`] in der Sprache der Oberfläche; Namen eigener Attribute bleiben, wie sie sind.
pub(crate) fn named(k: String) -> String {
    if [COMMENT, ATTACHMENT, CALLOUT, SUMMARY].contains(&k.as_str()) { crate::office::word(&k) } else { k }
}

/// [`below`] samt Formel als fertige Zeilen, für Formate ohne eigene Formeln.
/// `tasks`: Aufgabe und Tags auch, dafür ohne Kommentare, weil sie dort eigene Kommentare sind.
pub(crate) fn told(n: &Node, tasks: bool) -> Vec<String> {
    let formula = n.formula.as_deref().filter(|f| !f.trim().is_empty()).map(|f| (FORMULA.to_string(), crate::formula::to_text(f)));
    let line = |(k, v): (String, String)| {
        let v = readable(&k, &v);
        let own = k == FORMULA || k == TAGS || TASK_KEYS.contains(&k.as_str());
        format!("{}: {v}", if own { crate::office::word(&k) } else { named(k) })
    };
    below(n, tasks).into_iter().filter(|(k, _)| !tasks || k != COMMENT).chain(formula).map(line).collect()
}

/// Alles im Wortlaut, beginnend mit Notiz und Link.
pub fn details(n: &Node) -> Vec<(String, String)> {
    let mut v = Vec::new();
    if !n.note.trim().is_empty() {
        v.push(("Notiz".to_string(), n.note.clone()));
    }
    if let Some(l) = &n.link {
        v.push(("Link".to_string(), l.clone()));
    }
    let task: Vec<String> = TASK_KEYS
        .iter()
        .filter_map(|&k| Some((k, n.attr(k)?.trim())))
        .filter(|(_, t)| !t.is_empty())
        .map(|(k, t)| if k == TASK_PROGRESS { format!("{} %", t.trim_end_matches('%').trim_end()) } else { t.to_string() })
        .collect();
    if !task.is_empty() {
        v.push(("Aufgabe".to_string(), task.join(" · ")));
    }
    let tags = n.tags();
    if !tags.is_empty() {
        v.push((TAGS.to_string(), tags.join(", ")));
    }
    v.extend(rest(n, false));
    v
}
