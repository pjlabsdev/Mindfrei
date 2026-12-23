//! Auswahl fertiger Blätter („1-3, 5“, nur ungerade …) und mehrere Seiten auf einem Blatt.

/// So viele Seiten dürfen auf ein Blatt.
pub const PER_SHEET: [u8; 7] = [1, 2, 4, 6, 8, 9, 16];

/// Welche Blätter des Ergebnisses ausgegeben werden (1-basiert).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum SheetPick {
    #[default]
    All,
    Odd,
    Even,
    /// Bereiche, jeweils einschließlich
    Ranges(Vec<(u32, u32)>),
}

impl SheetPick {
    /// `all`, `odd`, `even` oder Bereiche wie „1-3, 5“ und „4-“ (bis zum letzten Blatt).
    pub fn parse(s: &str) -> Option<SheetPick> {
        match s.trim() {
            "" | "all" => return Some(SheetPick::All),
            "odd" => return Some(SheetPick::Odd),
            "even" => return Some(SheetPick::Even),
            _ => {}
        }
        let num = |t: &str| t.trim().parse::<u32>().ok().filter(|&n| n > 0);
        let mut v = Vec::new();
        for part in s.split([',', ';']).map(str::trim).filter(|p| !p.is_empty()) {
            v.push(match part.split_once(['-', '–']) {
                Some((a, b)) => {
                    let (a, b) = (num(a)?, if b.trim().is_empty() { u32::MAX } else { num(b)? });
                    (a.min(b), a.max(b))
                }
                None => num(part).map(|n| (n, n))?,
            });
        }
        (!v.is_empty()).then_some(SheetPick::Ranges(v))
    }

    /// Gehört Blatt `n` (1-basiert) dazu?
    pub fn has(&self, n: u32) -> bool {
        match self {
            SheetPick::All => true,
            SheetPick::Odd => n % 2 == 1,
            SheetPick::Even => n.is_multiple_of(2),
            SheetPick::Ranges(v) => v.iter().any(|&(a, b)| (a..=b).contains(&n)),
        }
    }
}

/// Plätze für `n` Seiten der Größe `page` auf einem Blatt, das hoch oder quer liegen darf:
/// Größe des Blatts, Spalten und Zeilen, mit denen die Seiten am größten werden.
pub fn grid(page: (f32, f32), n: u8) -> ((f32, f32), u32, u32) {
    let n = u32::from(n.max(1));
    let mut best = (0.0, (page, 1, n));
    for sheet in [page, (page.1, page.0)] {
        for cols in (1..=n).filter(|c| n.is_multiple_of(*c)) {
            let rows = n / cols;
            let z = (sheet.0 / cols as f32 / page.0).min(sheet.1 / rows as f32 / page.1);
            // gleich groß: das Blatt bleibt, wie die Seiten liegen
            if z > best.0 + 1e-3 {
                best = (z, (sheet, cols, rows));
            }
        }
    }
    best.1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_like_word() {
        let on = |s: &str| (1..=8).filter(|&n| SheetPick::parse(s).unwrap().has(n)).collect::<Vec<_>>();
        assert_eq!(on("1-3, 5"), [1, 2, 3, 5]);
        assert_eq!(on("7-"), [7, 8]);
        assert_eq!(on("3–2;8"), [2, 3, 8]);
        assert_eq!(on("odd"), [1, 3, 5, 7]);
        assert_eq!(on("even"), [2, 4, 6, 8]);
        assert_eq!(on(" "), [1, 2, 3, 4, 5, 6, 7, 8]);
        for bad in ["0", "a", "1-b", "-3", ",", "1.5"] {
            assert_eq!(SheetPick::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn pages_per_sheet_turn_the_paper_when_that_helps() {
        let (up, flat) = ((210.0, 297.0), (297.0, 210.0));
        assert_eq!(grid(up, 2), (flat, 2, 1));
        assert_eq!(grid(flat, 2), (up, 1, 2));
        assert_eq!(grid(up, 4), (up, 2, 2));
        assert_eq!(grid(flat, 6), (up, 2, 3));
        assert_eq!(grid(up, 8), (flat, 4, 2));
        assert_eq!(grid(flat, 9), (flat, 3, 3));
        assert_eq!(grid(up, 16), (up, 4, 4));
        assert_eq!(grid(up, 1), (up, 1, 1));
    }
}
