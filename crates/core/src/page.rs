//! Seiteneinrichtung für PDF-Export und Drucken: DIN A0–A5, B0–B5, US-Formate und frei wählbar.

/// Papierformat (Breite × Höhe in mm, hochkant).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paper {
    pub id: &'static str,
    pub label: &'static str,
    pub w: f32,
    pub h: f32,
}

pub const PAPERS: &[Paper] = &[
    Paper { id: "A0", label: "DIN A0 (841 × 1189 mm)", w: 841.0, h: 1189.0 },
    Paper { id: "A1", label: "DIN A1 (594 × 841 mm)", w: 594.0, h: 841.0 },
    Paper { id: "A2", label: "DIN A2 (420 × 594 mm)", w: 420.0, h: 594.0 },
    Paper { id: "A3", label: "DIN A3 (297 × 420 mm)", w: 297.0, h: 420.0 },
    Paper { id: "A4", label: "DIN A4 (210 × 297 mm)", w: 210.0, h: 297.0 },
    Paper { id: "A5", label: "DIN A5 (148 × 210 mm)", w: 148.0, h: 210.0 },
    Paper { id: "B0", label: "DIN B0 (1000 × 1414 mm)", w: 1000.0, h: 1414.0 },
    Paper { id: "B1", label: "DIN B1 (707 × 1000 mm)", w: 707.0, h: 1000.0 },
    Paper { id: "B2", label: "DIN B2 (500 × 707 mm)", w: 500.0, h: 707.0 },
    Paper { id: "B3", label: "DIN B3 (353 × 500 mm)", w: 353.0, h: 500.0 },
    Paper { id: "B4", label: "DIN B4 (250 × 353 mm)", w: 250.0, h: 353.0 },
    Paper { id: "B5", label: "DIN B5 (176 × 250 mm)", w: 176.0, h: 250.0 },
    Paper { id: "Letter", label: "US Letter (8,5 × 11 in)", w: 215.9, h: 279.4 },
    Paper { id: "Legal", label: "US Legal (8,5 × 14 in)", w: 215.9, h: 355.6 },
    Paper { id: "Tabloid", label: "US Tabloid / Ledger (11 × 17 in)", w: 279.4, h: 431.8 },
    Paper { id: "Executive", label: "US Executive (7,25 × 10,5 in)", w: 184.2, h: 266.7 },
    Paper { id: "ANSI-C", label: "ANSI C (17 × 22 in)", w: 431.8, h: 558.8 },
    Paper { id: "ANSI-D", label: "ANSI D (22 × 34 in)", w: 558.8, h: 863.6 },
    Paper { id: "ANSI-E", label: "ANSI E (34 × 44 in)", w: 863.6, h: 1117.6 },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Orientation {
    /// passend zur Form der Map
    Auto,
    Portrait,
    Landscape,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PageSetup {
    /// Papier-ID aus [`PAPERS`] oder "custom"
    pub paper: String,
    /// freie Größe in mm (nur bei "custom")
    pub custom: (f32, f32),
    pub orientation: Orientation,
    pub margin_mm: f32,
    /// Hintergrundfarbe des Themas mitdrucken (sonst weiß)
    pub background: bool,
    /// Arbeitsfläche zeigt das Blatt in diesem Format (sonst unbegrenzt)
    pub canvas: bool,
    /// Map auf ein Blatt verkleinern statt im Maßstab auf mehrere Seiten
    pub fit_one: bool,
    /// Druckmaßstab in Prozent (100 = Schrift so groß wie eingestellt, in pt)
    pub scale_pct: f32,
    /// Kopfzeile links, Mitte, rechts; Platzhalter siehe [`PageSetup::header_text`]
    pub header: [String; 3],
}

/// Platzhalter der Kopfzeile, wie sie in der Oberfläche angeboten werden.
pub const HEADER_FIELDS: &[(&str, &str)] = &[("{titel}", "Titel der Map"), ("{datum}", "heutiges Datum"), ("{seite}", "Seitenzahl"), ("{seiten}", "Anzahl Seiten"), ("{datei}", "Dateiname")];

/// Schreibt Trennzeichen der Seiteneinrichtung um (`|`, `;`, `=`, `%`).
fn esc(s: &str) -> String {
    s.replace('%', "%25").replace('|', "%7C").replace(';', "%3B").replace('=', "%3D").replace('\n', " ")
}

fn unesc(s: &str) -> String {
    s.replace("%7C", "|").replace("%3B", ";").replace("%3D", "=").replace("%25", "%")
}

/// Seitenaufteilung: Blätter in Originalgröße (1 Punkt der Arbeitsfläche = 1 pt auf Papier) oder
/// ein auf die Seite eingepasstes Blatt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sheets {
    /// Größe eines Blatts in pt
    pub page: (f32, f32),
    pub cols: u32,
    pub rows: u32,
    /// Druckmaßstab: pt pro Punkt der Arbeitsfläche
    pub scale: f32,
    /// linke obere Ecke aller Blätter in Weltkoordinaten
    pub origin: (f32, f32),
}

impl Sheets {
    /// Größe aller Blätter zusammen in Weltkoordinaten
    pub fn world_size(&self) -> (f32, f32) {
        (self.cols as f32 * self.page.0 / self.scale, self.rows as f32 * self.page.1 / self.scale)
    }
    pub fn count(&self) -> u32 {
        self.cols * self.rows
    }
}

impl Default for PageSetup {
    fn default() -> Self {
        PageSetup { paper: "A4".into(), custom: (500.0, 300.0), orientation: Orientation::Auto, margin_mm: 10.0, background: true, canvas: false, fit_one: false, scale_pct: 100.0, header: Default::default() }
    }
}

pub const MM_TO_PT: f32 = 72.0 / 25.4;

impl PageSetup {
    pub fn paper_mm(&self) -> (f32, f32) {
        if self.paper == "custom" {
            return (self.custom.0.clamp(20.0, 5000.0), self.custom.1.clamp(20.0, 5000.0));
        }
        PAPERS.iter().find(|p| p.id.eq_ignore_ascii_case(&self.paper)).map(|p| (p.w, p.h)).unwrap_or((210.0, 297.0))
    }

    /// Seitengröße in Punkt (1/72 Zoll), ausgerichtet nach Einstellung bzw. Form der Map.
    pub fn page_pt(&self, content_w: f32, content_h: f32) -> (f32, f32) {
        let (w, h) = self.paper_mm();
        let (short, long) = (w.min(h), w.max(h));
        let landscape = match self.orientation {
            Orientation::Landscape => true,
            Orientation::Portrait => false,
            Orientation::Auto => content_w >= content_h,
        };
        let (pw, ph) = if self.paper == "custom" { (w, h) } else if landscape { (long, short) } else { (short, long) };
        (pw * MM_TO_PT, ph * MM_TO_PT)
    }

    /// Blatt in Punkt und Maßstab, mit dem eine Map der Größe `content_w × content_h` (Punkte der
    /// Arbeitsfläche) innerhalb der Ränder eingepasst wird – für Druck, PDF und Seitenansicht gleich.
    pub fn fit(&self, content_w: f32, content_h: f32) -> (f32, f32, f32) {
        let (pw, ph) = self.page_pt(content_w, content_h);
        let m = self.margin_mm * MM_TO_PT;
        let z = ((pw - 2.0 * m) / content_w.max(1.0)).min((ph - 2.0 * m) / content_h.max(1.0)).clamp(0.01, 3.0);
        (pw, ph, z)
    }

    /// Blätter für eine Map mit den Weltgrenzen `(x, y, w, h)`. Mit Blatt auf der Arbeitsfläche
    /// bleibt die Map in Originalgröße (Schrift in pt wie eingestellt) und belegt so viele Seiten
    /// wie nötig; „Automatisch“ wählt die Ausrichtung mit den wenigsten Seiten. Ohne Blatt
    /// (unbegrenzt) oder mit „Auf ein Blatt verkleinern“ wird auf eine Seite eingepasst.
    pub fn sheets(&self, content: (f32, f32, f32, f32)) -> Sheets {
        let (x, y, w, h) = content;
        let (w, h) = (w.max(1.0), h.max(1.0));
        let (cx, cy) = (x + w / 2.0, y + h / 2.0);
        let make = |page: (f32, f32), cols: u32, rows: u32, scale: f32| {
            let (ww, wh) = (cols as f32 * page.0 / scale, rows as f32 * page.1 / scale);
            Sheets { page, cols, rows, scale, origin: (cx - ww / 2.0, cy - wh / 2.0) }
        };
        if self.fit_one || !self.canvas {
            let (pw, ph, z) = self.fit(w, h);
            return make((pw, ph), 1, 1, z);
        }
        let z = self.scale();
        let m = self.margin_mm * MM_TO_PT;
        let tiles = |(pw, ph): (f32, f32)| {
            let n = |len: f32, p: f32| (((len * z + 2.0 * m) / p).ceil() as u32).clamp(1, 400);
            (n(w, pw), n(h, ph))
        };
        let pick = |landscape: bool| {
            let mut o = self.clone();
            o.orientation = if landscape { Orientation::Landscape } else { Orientation::Portrait };
            o.page_pt(w, h)
        };
        let page = match self.orientation {
            Orientation::Auto if self.paper != "custom" => {
                let (a, b) = (pick(w >= h), pick(w < h));
                let (ta, tb) = (tiles(a), tiles(b));
                if tb.0 * tb.1 < ta.0 * ta.1 { b } else { a }
            }
            _ => self.page_pt(w, h),
        };
        let (cols, rows) = tiles(page);
        make(page, cols, rows, z)
    }

    /// Maßstab als Faktor (pt auf Papier je Punkt der Arbeitsfläche)
    pub fn scale(&self) -> f32 {
        (self.scale_pct / 100.0).clamp(0.1, 4.0)
    }

    pub fn has_header(&self) -> bool {
        self.header.iter().any(|h| !h.trim().is_empty())
    }

    /// Kopfzeile mit eingesetzten Platzhaltern: {titel}, {datum}, {seite}, {seiten}, {datei}.
    pub fn header_text(&self, part: usize, title: &str, file: &str, date: &str, page: u32, pages: u32) -> String {
        self.header.get(part).map_or_else(String::new, |h| {
            h.replace("{titel}", title).replace("{datum}", date).replace("{seite}", &page.to_string()).replace("{seiten}", &pages.to_string()).replace("{datei}", file)
        })
    }

    /// Kurzer Name für Menüband und Statuszeile, z. B. „A4 quer“ oder „Unbegrenzt“.
    pub fn short_label(&self, content_w: f32, content_h: f32) -> String {
        if !self.canvas {
            return "Unbegrenzt".into();
        }
        self.short_label_for(self.sheets((0.0, 0.0, content_w, content_h)).page)
    }

    /// Kurzer Name für ein Blatt der Größe `page` (pt), z. B. „A4 quer“.
    pub fn short_label_for(&self, page: (f32, f32)) -> String {
        if !self.canvas {
            return "Unbegrenzt".into();
        }
        let (pw, ph) = page;
        let name = if self.paper == "custom" {
            format!("{:.0} × {:.0} mm", self.custom.0, self.custom.1)
        } else {
            PAPERS.iter().find(|p| p.id.eq_ignore_ascii_case(&self.paper)).map_or_else(|| self.paper.clone(), |p| p.id.to_string())
        };
        if self.paper == "custom" {
            name
        } else {
            format!("{name} {}", if pw > ph { "quer" } else { "hoch" })
        }
    }

    pub fn encode(&self) -> String {
        let o = match self.orientation {
            Orientation::Auto => "auto",
            Orientation::Portrait => "portrait",
            Orientation::Landscape => "landscape",
        };
        format!(
            "{}|{}x{}|{o}|{}|{}|{}|{}|{}|{}|{}|{}",
            self.paper, self.custom.0, self.custom.1, self.margin_mm, self.background, self.canvas, self.fit_one, self.scale_pct, esc(&self.header[0]), esc(&self.header[1]), esc(&self.header[2])
        )
    }

    pub fn decode(s: &str) -> Self {
        let mut p = PageSetup::default();
        let parts: Vec<&str> = s.split('|').collect();
        if let Some(v) = parts.first().filter(|v| !v.is_empty()) {
            p.paper = v.to_string();
        }
        if let Some((a, b)) = parts.get(1).and_then(|v| v.split_once('x')) {
            let num = |v: &str, d: f32| v.parse::<f32>().ok().filter(|x| x.is_finite()).map_or(d, |x| x.clamp(20.0, 5000.0));
            p.custom = (num(a, p.custom.0), num(b, p.custom.1));
        }
        p.orientation = match parts.get(2).copied() {
            Some("portrait") => Orientation::Portrait,
            Some("landscape") => Orientation::Landscape,
            _ => Orientation::Auto,
        };
        if let Some(m) = parts.get(3).and_then(|v| v.parse::<f32>().ok()).filter(|m| m.is_finite()) {
            p.margin_mm = m.clamp(0.0, 40.0);
        }
        if let Some(b) = parts.get(4) {
            p.background = *b != "false";
        }
        p.canvas = parts.get(5).is_some_and(|c| *c == "true");
        p.fit_one = parts.get(6).is_some_and(|c| *c == "true");
        if let Some(z) = parts.get(7).and_then(|v| v.parse::<f32>().ok()).filter(|z| z.is_finite()) {
            p.scale_pct = z.clamp(10.0, 400.0);
        }
        for i in 0..3 {
            if let Some(h) = parts.get(8 + i) {
                p.header[i] = unesc(h);
            }
        }
        p
    }

    pub fn label(&self) -> String {
        if self.paper == "custom" {
            format!("Frei ({:.0} × {:.0} mm)", self.custom.0, self.custom.1)
        } else {
            PAPERS.iter().find(|p| p.id == self.paper).map(|p| p.label.to_string()).unwrap_or_else(|| self.paper.clone())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a4_landscape_and_roundtrip() {
        let mut p = PageSetup::default();
        let (w, h) = p.page_pt(300.0, 100.0);
        assert!(w > h && (w - 297.0 * MM_TO_PT).abs() < 0.1);
        p.paper = "custom".into();
        p.custom = (420.0, 200.0);
        p.orientation = Orientation::Portrait;
        assert_eq!(PageSetup::decode(&p.encode()), p);
        p.canvas = true;
        assert_eq!(PageSetup::decode(&p.encode()), p);
        // ältere Dateien ohne Feld: Arbeitsfläche unbegrenzt
        assert!(!PageSetup::decode("A3|500x300|auto|10|true").canvas);
    }

    #[test]
    fn fit_and_labels() {
        let mut p = PageSetup { canvas: true, ..Default::default() };
        let (pw, ph, z) = p.fit(1000.0, 400.0);
        assert!(pw > ph);
        assert!((1000.0 * z - (pw - 2.0 * 10.0 * MM_TO_PT)).abs() < 0.5);
        assert_eq!(p.short_label(1000.0, 400.0), "A4 quer");
        p.orientation = Orientation::Portrait;
        assert_eq!(p.short_label(1000.0, 400.0), "A4 hoch");
        p.canvas = false;
        assert_eq!(p.short_label(1.0, 1.0), "Unbegrenzt");
    }

    /// Originalgröße: Schrift bleibt gleich groß, A3 bietet mehr Platz als A4, große Maps
    /// gehen auf mehrere Seiten.
    #[test]
    fn sheets_keep_real_size() {
        let a4 = PageSetup { canvas: true, ..Default::default() };
        let s = a4.sheets((0.0, 0.0, 300.0, 200.0));
        assert_eq!((s.cols, s.rows, s.scale), (1, 1, 1.0));
        assert!(s.page.0 > s.page.1, "breite Map: quer");
        let big = (0.0, 0.0, 1100.0, 500.0);
        let s4 = a4.sheets(big);
        assert_eq!(s4.scale, 1.0);
        assert!(s4.count() >= 2);
        let a3 = PageSetup { paper: "A3".into(), canvas: true, ..Default::default() };
        let s3 = a3.sheets(big);
        assert!(s3.count() < s4.count());
        let (ww, wh) = s3.world_size();
        assert!(ww >= 1100.0 && wh >= 500.0);
        assert!((s3.origin.0 + ww / 2.0 - 550.0).abs() < 0.01);
        // verkleinern: eine Seite
        let fit = PageSetup { fit_one: true, ..a4.clone() };
        let sf = fit.sheets(big);
        assert_eq!(sf.count(), 1);
        assert!(sf.scale < 1.0);
        assert_eq!(PageSetup::decode(&fit.encode()), fit);
        // Maßstab 50 %: halb so viel Papier
        let half = PageSetup { scale_pct: 50.0, ..a4.clone() };
        let sh = half.sheets(big);
        assert_eq!((sh.count(), sh.scale), (1, 0.5));
    }

    #[test]
    fn header_roundtrip_and_fields() {
        let p = PageSetup { header: ["{titel}".into(), "A|B; c=d 50%".into(), "Seite {seite} von {seiten}".into()], scale_pct: 75.0, ..Default::default() };
        let q = PageSetup::decode(&p.encode());
        assert_eq!(q, p);
        assert!(!p.encode().contains(';') && !p.encode().contains('='));
        assert_eq!(q.header_text(2, "Plan", "plan.mm", "2026-12-16", 2, 3), "Seite 2 von 3");
        assert_eq!(q.header_text(0, "Plan", "plan.mm", "", 1, 1), "Plan");
    }
}
