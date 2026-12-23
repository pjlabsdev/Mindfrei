//! Versionen, Sicherungen, Kalender- und Aufgabenexport.

use super::*;

/// Ordner für alle Versionen (die App setzt ihren Datenordner); ohne ihn liegen sie neben der Datei.
pub static VERSIONS_BASE: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

/// Sicherungsordner einer Datei: `<Basis>/<Name>-<Prüfsumme des Pfads>/` bzw. `<Datei>.versionen/`.
pub fn versions_dir(path: &std::path::Path) -> std::path::PathBuf {
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "map.mm".into());
    match VERSIONS_BASE.get() {
        Some(base) => {
            let full = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
            let h = full.to_string_lossy().bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
            base.join(format!("{}-{h:016x}", name.replace(['/', '\\', ':'], "_")))
        }
        None => path.with_file_name(format!("{name}.versionen")),
    }
}

/// Zeitstempel JJJJ-MM-TT_hh-mm-ss (UTC).
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn stamp() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
    let days = secs.div_euclid(86400);
    let rem = secs.rem_euclid(86400);
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}_{:02}-{:02}-{:02}", rem / 3600, rem % 3600 / 60, rem % 60)
}

/// Legt eine Sicherung der gespeicherten Datei an und behält die neuesten `keep`.
#[cfg(not(target_arch = "wasm32"))]
pub fn backup(path: &std::path::Path, keep: usize) -> Result<std::path::PathBuf> {
    backup_at(path, keep, &stamp())
}

/// Sicherung mit vorgegebenem Zeitstempel. Name `<Zeit>-001.mm`, `-002` … : mehrere Sicherungen
/// in derselben Sekunde bekommen je eine eigene Datei und bleiben chronologisch sortiert.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn backup_at(path: &std::path::Path, keep: usize, stamp: &str) -> Result<std::path::PathBuf> {
    let dir = versions_dir(path);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut src = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut created = None;
    for n in 1..=9999u32 {
        let target = dir.join(format!("{stamp}-{n:03}.mm"));
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&target) {
            Ok(f) => {
                created = Some((target, f));
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("{}: {e}", target.display())),
        }
    }
    let (target, mut f) = created.ok_or_else(|| format!("{}: kein freier Name", dir.display()))?;
    if let Err(e) = std::io::copy(&mut src, &mut f).and_then(|_| f.sync_all()) {
        drop(f);
        let _ = std::fs::remove_file(&target);
        return Err(format!("{}: {e}", target.display()));
    }
    let mut list = list_versions(path);
    while list.len() > keep.max(1) {
        let old = list.remove(0);
        let _ = std::fs::remove_file(dir.join(old));
    }
    Ok(target)
}

/// Gibt es eine Sicherung, die höchstens `secs` Sekunden alt ist?
#[cfg(not(target_arch = "wasm32"))]
pub fn version_within(path: &std::path::Path, secs: u64) -> bool {
    let Some(last) = list_versions(path).pop() else { return false };
    let age = std::fs::metadata(versions_dir(path).join(last)).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
    age.is_some_and(|a| a.as_secs() < secs)
}

/// Sicherungen einer Datei, älteste zuerst.
#[cfg(not(target_arch = "wasm32"))]
pub fn list_versions(path: &std::path::Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(versions_dir(path))
        .map(|rd| {
            rd.flatten()
                .map(|e| e.file_name().to_string_lossy().to_string())
                .filter(|n| n.ends_with(".mm"))
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

/// Termine (Aufgaben mit Ende) als iCalendar-Datei.
pub fn ics(map: &Map) -> String {
    let mut out = String::from("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Mindfrei//DE\r\n");
    for id in map.preorder() {
        let n = &map.nodes[id];
        let Some(end) = n.attr(crate::model::TASK_END).and_then(crate::model::normalize_date) else {
            continue;
        };
        let start = n
            .attr(crate::model::TASK_START)
            .and_then(crate::model::normalize_date)
            .unwrap_or_else(|| end.clone());
        let d = |iso: &str| iso.replace('-', "");
        let esc = |t: &str| t.replace('\\', "\\\\").replace(';', "\\;").replace(',', "\\,").replace('\n', "\\n");
        let uid = if n.uid.is_empty() { format!("node-{id}") } else { n.uid.clone() };
        out.push_str("BEGIN:VEVENT\r\n");
        out.push_str(&format!("UID:{}@mindfrei\r\n", esc(&uid)));
        out.push_str(&format!("DTSTART;VALUE=DATE:{}\r\n", d(&start)));
        // Ganztägig: Ende ist exklusiv, deshalb einen Tag dazu
        out.push_str(&format!("DTEND;VALUE=DATE:{}\r\n", d(&next_day(&end))));
        out.push_str(&format!("SUMMARY:{}\r\n", esc(&n.text)));
        if !n.note.is_empty() {
            out.push_str(&format!("DESCRIPTION:{}\r\n", esc(&n.note)));
        }
        if let Some(who) = n.attr(crate::model::TASK_OWNER) {
            out.push_str(&format!("X-MINDFREI-OWNER:{}\r\n", esc(who)));
        }
        out.push_str("BEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:-PT9H\r\nDESCRIPTION:Erinnerung\r\nEND:VALARM\r\n");
        out.push_str("END:VEVENT\r\n");
    }
    // Erinnerungen: Termin zur Uhrzeit mit Hinweis genau dann
    for id in map.preorder() {
        let n = &map.nodes[id];
        let Some(at) = n.prop(crate::model::P_REMIND).and_then(crate::content::parse_when) else { continue };
        let esc = |t: &str| t.replace('\\', "\\\\").replace(';', "\\;").replace(',', "\\,").replace('\n', "\\n");
        let stamp = format!("{}T{}00", at[..10].replace('-', ""), at[11..].replace(':', ""));
        let uid = if n.uid.is_empty() { format!("node-{id}") } else { n.uid.clone() };
        out.push_str("BEGIN:VEVENT\r\n");
        out.push_str(&format!("UID:{}-erinnerung@mindfrei\r\n", esc(&uid)));
        out.push_str(&format!("DTSTART:{stamp}\r\nDTEND:{stamp}\r\n"));
        out.push_str(&format!("SUMMARY:{}\r\n", esc(&n.text)));
        out.push_str("BEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:PT0M\r\nDESCRIPTION:Erinnerung\r\nEND:VALARM\r\nEND:VEVENT\r\n");
    }
    out.push_str("END:VCALENDAR\r\n");
    out
}

/// Tage seit 1970-01-01 für JJJJ-MM-TT (proleptischer gregorianischer Kalender).
pub fn day_number(iso: &str) -> Option<i64> {
    let mut p = iso.split('-').filter_map(|x| x.parse::<i64>().ok());
    let (Some(y), Some(m), Some(d), None) = (p.next(), p.next(), p.next(), p.next()) else { return None };
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    Some(era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468)
}

/// Arbeitstage (Montag bis Freitag) von `a` bis `b` einschließlich; Tage wie [`day_number`].
pub fn workdays(a: i64, b: i64) -> i64 {
    let (a, b) = (a.min(b), a.max(b));
    // Arbeitstage bis vor den Tag, gezählt ab einem Montag (1970-01-01 war ein Donnerstag);
    // ohne Schleife, damit ein vertipptes Jahr die Ansicht nicht bremst
    let before = |d: i64| (d + 3).div_euclid(7) * 5 + (d + 3).rem_euclid(7).min(5);
    before(b + 1) - before(a)
}

/// Meilenstein: als solcher markiert oder Start gleich Ende (außer ausdrücklich als Aufgabe geführt).
pub fn is_milestone(n: &crate::model::Node) -> bool {
    match n.prop(P_MILESTONE) {
        Some("false") => false,
        Some(_) => true,
        None => one_day(n),
    }
}

/// Start und Ende am selben Tag
pub(crate) fn one_day(n: &crate::model::Node) -> bool {
    let s = n.attr(crate::model::TASK_START).and_then(crate::model::normalize_date);
    let e = n.attr(crate::model::TASK_END).and_then(crate::model::normalize_date);
    s.is_some() && s == e
}

/// Aufgabenliste als CSV (Semikolon, UTF-8 mit BOM für Tabellenprogramme).
pub fn tasks_csv(map: &Map) -> String {
    let q = |t: &str| format!("\"{}\"", t.replace('"', "\"\"").replace('\n', " "));
    let mut out = String::from("\u{feff}Thema;Ebene;Start;Ende;Arbeitstage;Fortschritt;Verantwortlich;Meilenstein\n");
    for id in map.preorder() {
        let n = &map.nodes[id];
        let start = n.attr(crate::model::TASK_START).and_then(crate::model::normalize_date);
        let end = n.attr(crate::model::TASK_END).and_then(crate::model::normalize_date);
        if start.is_none() && end.is_none() && n.attr(crate::model::TASK_PROGRESS).is_none() {
            continue;
        }
        let wd = match (start.as_deref().and_then(day_number), end.as_deref().and_then(day_number)) {
            (Some(a), Some(b)) => workdays(a, b).to_string(),
            _ => String::new(),
        };
        out.push_str(&format!(
            "{};{};{};{};{};{};{};{}\n",
            q(&n.text),
            map.depth(id),
            start.unwrap_or_default(),
            end.unwrap_or_default(),
            wd,
            n.attr(crate::model::TASK_PROGRESS).unwrap_or(""),
            q(n.attr(crate::model::TASK_OWNER).unwrap_or("")),
            if is_milestone(n) { "ja" } else { "" }
        ));
    }
    out
}

/// Nächster Tag zu JJJJ-MM-TT.
pub(super) fn next_day(iso: &str) -> String {
    let p: Vec<i64> = iso.split('-').filter_map(|x| x.parse().ok()).collect();
    let [y, m, d] = p[..] else {
        return iso.to_string();
    };
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let len = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][((m - 1).clamp(0, 11)) as usize];
    let (y, m, d) = if d < len {
        (y, m, d + 1)
    } else if m < 12 {
        (y, m + 1, 1)
    } else {
        (y + 1, 1, 1)
    };
    format!("{y:04}-{m:02}-{d:02}")
}
