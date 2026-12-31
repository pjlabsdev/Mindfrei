//! Termine und Erinnerungen als iCalendar-Datei (RFC 5545).

use super::*;

/// Aufgaben mit Beginn oder Ende und Erinnerungen aller Seiten in einem Kalender: Outlook liest nur den ersten
/// einer Datei.
pub fn ics(maps: &[&Map], first: usize) -> String {
    let stamp = now();
    let mut out = String::new();
    for l in ["BEGIN:VCALENDAR", "VERSION:2.0", "PRODID:-//Mindfrei//DE"] {
        line(&mut out, l);
    }
    for (page, map) in (first..).zip(maps) {
        for id in map.preorder() {
            task(&mut out, map, id, page, &stamp);
        }
        for id in map.preorder() {
            reminder(&mut out, map, id, page, &stamp);
        }
    }
    line(&mut out, "END:VCALENDAR");
    out
}

fn task(out: &mut String, map: &Map, id: NodeId, page: usize, stamp: &str) {
    let n = &map.nodes[id];
    let date = |key| n.attr(key).and_then(crate::model::normalize_date);
    // nur eines von beiden: ein Termin von einem Tag
    let (start, end) = (date(crate::model::TASK_START), date(crate::model::TASK_END));
    let Some((start, end)) = start.clone().or(end.clone()).zip(end.or(start)) else { return };
    // vertauschte Angaben aus fremden Dateien: Einen Termin, der vor seinem Beginn endet, liest kein Kalender ein
    let (start, end) = if start > end { (end, start) } else { (start, end) };
    let day = |iso: &str| iso.replace('-', "");
    line(out, "BEGIN:VEVENT");
    line(out, &format!("UID:{}@mindfrei", uid(map, id, page)));
    line(out, &format!("DTSTAMP:{stamp}"));
    line(out, &format!("DTSTART;VALUE=DATE:{}", day(&start)));
    // Ganztägig: Ende ist exklusiv, deshalb einen Tag dazu
    line(out, &format!("DTEND;VALUE=DATE:{}", day(&next_day(&end))));
    line(out, &format!("SUMMARY:{}", esc(&n.text)));
    if !n.note.is_empty() {
        line(out, &format!("DESCRIPTION:{}", esc(&n.note)));
    }
    if let Some(who) = n.attr(crate::model::TASK_OWNER) {
        line(out, &format!("X-MINDFREI-OWNER:{}", esc(who)));
    }
    alarm(out, "-PT9H");
    line(out, "END:VEVENT");
}

/// Erinnerung: Termin zur Uhrzeit mit Hinweis genau dann.
fn reminder(out: &mut String, map: &Map, id: NodeId, page: usize, stamp: &str) {
    let n = &map.nodes[id];
    let Some(at) = n.prop(crate::model::P_REMIND).and_then(crate::content::parse_when) else { return };
    let at = format!("{}T{}00", at[..10].replace('-', ""), at[11..].replace(':', ""));
    line(out, "BEGIN:VEVENT");
    line(out, &format!("UID:{}-erinnerung@mindfrei", uid(map, id, page)));
    line(out, &format!("DTSTAMP:{stamp}"));
    line(out, &format!("DTSTART:{at}"));
    // ohne Ende: Der Termin dauert keine Zeit, und gleich dem Beginn darf das Ende nicht sein
    line(out, &format!("SUMMARY:{}", esc(&n.text)));
    alarm(out, "PT0M");
    line(out, "END:VEVENT");
}

fn alarm(out: &mut String, trigger: &str) {
    for l in ["BEGIN:VALARM", "ACTION:DISPLAY", &format!("TRIGGER:{trigger}"), "DESCRIPTION:Erinnerung", "END:VALARM"] {
        line(out, l);
    }
}

/// Kennung des Termins. Sie muss sich zwischen Dateien und Seiten unterscheiden, sonst überschreibt ein
/// Kalender beim Einlesen den Termin der einen mit dem der anderen; beim nächsten Export derselben
/// Datei bleibt sie gleich.
fn uid(map: &Map, id: NodeId, page: usize) -> String {
    let n = &map.nodes[id];
    let own = if n.uid.is_empty() {
        let title = &map.nodes[map.root].text;
        let h = title.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
        format!("node-{id}-{h:016x}")
    } else {
        esc(&n.uid)
    };
    if page == 0 { own } else { format!("{own}-{}", page + 1) }
}

fn esc(t: &str) -> String {
    t.replace('\\', "\\\\").replace(';', "\\;").replace(',', "\\,").replace("\r\n", "\n").replace(['\n', '\r'], "\\n")
}

/// Zeile anhängen; über 75 Byte geht sie nach einem Umbruch mit Leerzeichen weiter.
fn line(out: &mut String, text: &str) {
    let mut used = 0;
    for c in text.chars() {
        if used + c.len_utf8() > 75 {
            out.push_str("\r\n ");
            used = 1;
        }
        out.push(c);
        used += c.len_utf8();
    }
    out.push_str("\r\n");
}

/// Zeitpunkt des Exports (UTC), Pflicht in jedem Termin.
fn now() -> String {
    #[cfg(not(target_arch = "wasm32"))]
    let t = super::versions::stamp();
    // im Browser hat dieser Teil keine Uhr
    #[cfg(target_arch = "wasm32")]
    let t = String::from("2026-01-01_00-00-00");
    format!("{}Z", t.replace('-', "").replace('_', "T"))
}
