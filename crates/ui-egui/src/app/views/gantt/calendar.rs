//! Kalenderhilfen: Datum aus Tagnummer, Kalenderwoche, Monatsnamen, heute.

use super::*;

/// Kalenderwoche nach ISO 8601 (Woche mit dem ersten Donnerstag ist KW 1) für eine Tagnummer.
pub(in crate::app::views) fn iso_week(day: i64) -> u32 {
    let weekday = (day + 3).rem_euclid(7);
    let thursday = day - weekday + 3;
    let (y, _, _) = civil(thursday);
    ((thursday - draw::day_number(y, 1, 1)) / 7 + 1) as u32
}

pub(in crate::app::views) fn civil(z: i64) -> (i32, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    ((if m <= 2 { y + 1 } else { y }) as i32, m, d)
}

/// Tage im Monat.
pub(in crate::app::views) fn month_len(y: i32, m: u32) -> u32 {
    match m {
        4 | 6 | 9 | 11 => 30,
        2 if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        2 => 28,
        _ => 31,
    }
}

pub(in crate::app::views) fn month_name(m: u32) -> &'static str {
    crate::i18n::tr(["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"][(m.max(1) - 1) as usize % 12])
}

pub(in crate::app::views) fn today_days() -> Option<i64> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64;
        // Ortszeit Mitteleuropa grob: Winter +1 h, Sommer +2 h (genügt für die Heute-Linie)
        let day = secs / 86400;
        let (_, m, _) = civil(day);
        let off = if (4..=9).contains(&m) { 7200 } else { 3600 };
        Some((secs + off) / 86400)
    }
    #[cfg(target_arch = "wasm32")]
    {
        None
    }
}
