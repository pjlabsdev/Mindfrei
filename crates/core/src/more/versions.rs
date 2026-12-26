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
    let target = copy_into(path, &dir, stamp)?;
    let mut list = list_versions(path);
    while list.len() > keep.max(1) {
        let old = list.remove(0);
        let _ = std::fs::remove_file(dir.join(old));
    }
    Ok(target)
}

/// Legt `file` als weitere Version in den Ordner `dir`, ohne ältere zu löschen.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn backup_of(file: &std::path::Path, dir: &std::path::Path) -> Result<std::path::PathBuf> {
    copy_into(file, dir, &stamp())
}

#[cfg(not(target_arch = "wasm32"))]
fn copy_into(path: &std::path::Path, dir: &std::path::Path, stamp: &str) -> Result<std::path::PathBuf> {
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

/// Tage seit 1970-01-01 für JJJJ-MM-TT (proleptischer gregorianischer Kalender).
pub fn day_number(iso: &str) -> Option<i64> {
    let mut p = iso.split('-').filter_map(|x| x.parse::<i64>().ok());
    let (Some(y), Some(m), Some(d), None) = (p.next(), p.next(), p.next(), p.next()) else { return None };
    Some(day_of(y, m, d))
}

/// Tage seit 1970-01-01.
pub(crate) fn day_of(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468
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
    let s = n.attr(crate::model::TASK_START).and_then(crate::model::date_day);
    let e = n.attr(crate::model::TASK_END).and_then(crate::model::date_day);
    s.is_some() && s == e
}

/// Aufgabenliste als CSV (Semikolon, UTF-8 mit BOM für Tabellenprogramme).
pub fn tasks_csv(maps: &[&Map]) -> String {
    let q = |t: &str| format!("\"{}\"", t.replace('"', "\"\"").replace('\n', " "));
    let mut out = String::from("\u{feff}Thema;Ebene;Start;Ende;Arbeitstage;Fortschritt;Verantwortlich;Meilenstein\n");
    for (map, id) in maps.iter().flat_map(|m| m.preorder().into_iter().map(move |id| (m, id))) {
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
