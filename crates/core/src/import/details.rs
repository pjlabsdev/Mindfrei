//! Angaben unter einem Punkt, wie der eigene Export sie in Worten schreibt: „Ende: 06.02.2026“.

use crate::comments::Comment;
use crate::model::{normalize_date, Node, COMMENT, TAGS, TASK_END, TASK_OWNER, TASK_PROGRESS, TASK_START};

/// Trägt die Angabe am Punkt ein. `false`, wenn die Zeile gewöhnlicher Text ist.
pub(super) fn take(n: &mut Node, line: &str) -> bool {
    let Some((key, v)) = line.split_once(": ").map(|(k, v)| (k, v.trim())).filter(|(_, v)| !v.is_empty()) else { return false };
    match key {
        TASK_START | TASK_END => {
            let Some(day) = normalize_date(v) else { return false };
            n.set_attr(key, Some(&day));
        }
        TASK_PROGRESS => {
            let Some(p) = v.trim_end_matches('%').trim_end().parse::<u8>().ok().filter(|p| *p <= 100) else { return false };
            n.set_attr(key, Some(&p.to_string()));
        }
        TASK_OWNER | TAGS => n.set_attr(key, Some(v)),
        // ohne Namen und Tag davor ist es eine Bemerkung in der Notiz
        COMMENT if normalize_date(Comment::parse(v).date.split(' ').next().unwrap_or_default()).is_some() => n.attributes.push((COMMENT.into(), v.into())),
        _ => return false,
    }
    true
}

/// Setzt den letzten Kommentar mit einer weiteren Zeile fort. `false`, wenn der Punkt keinen hat oder die
/// Zeile selbst eine Angabe ist, etwa ein Anhang.
pub(super) fn go_on(n: &mut Node, line: &str) -> bool {
    if line.split_once(": ").is_some_and(|(k, _)| k.len() < 40 && !k.contains(['.', '!', '?'])) {
        return false;
    }
    let Some((_, v)) = n.attributes.last_mut().filter(|(k, _)| k == COMMENT) else { return false };
    v.push('\n');
    v.push_str(line);
    true
}
