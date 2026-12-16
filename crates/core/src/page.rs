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
    /// Kopfzeile links, Mitte, rechts; Platzhalter siehe [`PageVars::fill`]
    pub header: [String; 3],
    /// Schriftkopf (Schriftfeld) in einer Ecke des Blatts
    pub title_block: TitleBlock,
}

/// Ecke des Blatts, in der der Schriftkopf steht.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corner {
    BottomRight,
    BottomLeft,
    TopRight,
    TopLeft,
}

impl Corner {
    pub const ALL: [(Corner, &'static str, &'static str); 4] =
        [(Corner::BottomRight, "br", "Unten rechts"), (Corner::BottomLeft, "bl", "Unten links"), (Corner::TopRight, "tr", "Oben rechts"), (Corner::TopLeft, "tl", "Oben links")];
    pub fn id(self) -> &'static str {
        Corner::ALL.iter().find(|c| c.0 == self).map_or("br", |c| c.1)
    }
    pub fn parse(s: &str) -> Option<Corner> {
        Corner::ALL.iter().find(|c| c.1 == s).map(|c| c.0)
    }
    pub fn bottom(self) -> bool {
        matches!(self, Corner::BottomRight | Corner::BottomLeft)
    }
    pub fn right(self) -> bool {
        matches!(self, Corner::BottomRight | Corner::TopRight)
    }
}

/// Auf welchen Blättern der Schriftkopf steht.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TbPages {
    All,
    First,
    Last,
}

impl TbPages {
    pub const ALL: [(TbPages, &'static str, &'static str); 3] = [(TbPages::All, "all", "Auf jedem Blatt"), (TbPages::First, "first", "Nur auf dem ersten Blatt"), (TbPages::Last, "last", "Nur auf dem letzten Blatt")];
    pub fn id(self) -> &'static str {
        TbPages::ALL.iter().find(|c| c.0 == self).map_or("all", |c| c.1)
    }
    pub fn parse(s: &str) -> Option<TbPages> {
        TbPages::ALL.iter().find(|c| c.1 == s).map(|c| c.0)
    }
}

/// Schriftkopf wie in technischen Zeichnungen: Kasten mit Feldern (Bezeichnung und Inhalt),
/// das erste Feld groß über die ganze Breite.
#[derive(Clone, Debug, PartialEq)]
pub struct TitleBlock {
    pub on: bool,
    pub corner: Corner,
    pub pages: TbPages,
    /// Bezeichnung und Inhalt; der Inhalt darf Platzhalter enthalten (siehe [`PageVars::fill`])
    pub fields: Vec<(String, String)>,
}

impl Default for TitleBlock {
    fn default() -> Self {
        TitleBlock { on: false, corner: Corner::BottomRight, pages: TbPages::All, fields: Vec::new() }
    }
}

/// Felder eines neuen Schriftkopfs. Die Bezeichnungen sind deutsche Texte der Oberfläche und
/// werden beim Zeichnen übersetzt.
pub const TITLE_BLOCK_DEFAULT: &[(&str, &str)] = &[
    ("Titel", "{titel}"),
    ("Projekt", ""),
    ("Organisation", ""),
    ("Erstellt von", ""),
    ("Geprüft von", ""),
    ("Datum", "{datum}"),
    ("Version", "1.0"),
    ("Maßstab", "{maßstab}"),
    ("Format", "{format}"),
    ("Blatt", "{seite} / {seiten}"),
];

/// Vorlage für einen Schriftkopf: Kennung, Name in der Oberfläche, Felder.
pub struct TbPreset {
    pub id: &'static str,
    pub name: &'static str,
    pub tip: &'static str,
    pub fields: &'static [(&'static str, &'static str)],
}

/// Vorlagen der Galerie im Menüband (erste = Standard).
pub const TITLE_BLOCK_PRESETS: &[TbPreset] = &[
    TbPreset { id: "standard", name: "Standard", tip: "Titel, Projekt, Organisation, Ersteller, Prüfer, Datum, Version, Maßstab, Format, Blatt", fields: TITLE_BLOCK_DEFAULT },
    TbPreset {
        id: "compact",
        name: "Kompakt",
        tip: "Titel, Ersteller, Datum und Blatt in einer Zeile",
        fields: &[("Titel", "{titel}"), ("Erstellt von", ""), ("Datum", "{datum}"), ("Blatt", "{seite} / {seiten}")],
    },
    TbPreset {
        id: "technical",
        name: "Technisch",
        tip: "Wie bei technischen Zeichnungen: Zeichnungsnummer, Gezeichnet, Geprüft, Freigegeben, Revision",
        fields: &[
            ("Titel", "{titel}"),
            ("Zeichnungsnummer", ""),
            ("Projekt", ""),
            ("Organisation", ""),
            ("Gezeichnet", ""),
            ("Geprüft", ""),
            ("Freigegeben", ""),
            ("Datum", "{datum}"),
            ("Revision", "A"),
            ("Maßstab", "{maßstab}"),
            ("Format", "{format}"),
            ("Blatt", "{seite} / {seiten}"),
        ],
    },
    TbPreset {
        id: "project",
        name: "Projekt",
        tip: "Für Projektpläne: Kunde, Projektleitung, Status, Version",
        fields: &[("Titel", "{titel}"), ("Projekt", ""), ("Kunde", ""), ("Projektleitung", ""), ("Status", ""), ("Version", "1.0"), ("Datum", "{datum}"), ("Blatt", "{seite} / {seiten}")],
    },
    TbPreset { id: "minimal", name: "Nur Titel", tip: "Nur Titel und Datum", fields: &[("Titel", "{titel}"), ("Datum", "{datum}")] },
];

impl TbPreset {
    pub fn find(id: &str) -> Option<&'static TbPreset> {
        TITLE_BLOCK_PRESETS.iter().find(|p| p.id.eq_ignore_ascii_case(id))
    }
    pub fn fields_owned(&self) -> Vec<(String, String)> {
        self.fields.iter().map(|(l, v)| (l.to_string(), v.to_string())).collect()
    }
    /// Entsprechen die Bezeichnungen der Felder dieser Vorlage?
    pub fn matches(&self, fields: &[(String, String)]) -> bool {
        fields.len() == self.fields.len() && fields.iter().zip(self.fields).all(|(a, b)| a.0 == b.0)
    }
}

/// Höchstzahl der Felder eines Schriftkopfs
pub const TITLE_BLOCK_MAX: usize = 16;

/// Ein Feld des Schriftkopfs, Maße in pt relativ zur linken oberen Ecke des Blatts.
#[derive(Clone, Debug, PartialEq)]
pub struct TbCell {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// Index in [`TitleBlock::fields`]
    pub field: usize,
    /// Titelfeld: größere Schrift
    pub big: bool,
}

/// Schriftgrößen des Schriftkopfs in pt: Bezeichnung, Inhalt, Titel
pub const TB_LABEL_PT: f32 = 5.5;
pub const TB_VALUE_PT: f32 = 8.5;
pub const TB_TITLE_PT: f32 = 13.0;
const TB_ROW_MM: f32 = 9.0;
const TB_TITLE_MM: f32 = 14.0;
const TB_GAP_MM: f32 = 4.0;

impl TitleBlock {
    pub fn visible(&self) -> bool {
        self.on && !self.fields.is_empty()
    }

    /// Steht der Schriftkopf auf Blatt `n` (1-basiert) von `pages`?
    pub fn on_page(&self, n: u32, pages: u32) -> bool {
        self.visible()
            && match self.pages {
                TbPages::All => true,
                TbPages::First => n == 1,
                TbPages::Last => n == pages,
            }
    }

    fn columns(width_pt: f32) -> usize {
        if width_pt >= 120.0 * MM_TO_PT {
            3
        } else {
            2
        }
    }

    /// Breite und Höhe des Kastens in pt auf einem Blatt der Breite `page_w` (pt) mit Rand `margin` (pt).
    pub fn size(&self, page_w: f32, margin: f32) -> (f32, f32) {
        if !self.visible() {
            return (0.0, 0.0);
        }
        let w = (180.0 * MM_TO_PT).min(page_w - 2.0 * margin).max(40.0 * MM_TO_PT);
        let rest = self.fields.len().saturating_sub(1);
        let rows = rest.div_ceil(Self::columns(w));
        (w, (TB_TITLE_MM + rows as f32 * TB_ROW_MM) * MM_TO_PT)
    }

    /// Platz in pt, den der Schriftkopf oben oder unten auf dem Blatt belegt (mit Abstand zur Map).
    pub fn reserve(&self, page_w: f32, margin: f32) -> f32 {
        let (_, h) = self.size(page_w, margin);
        if h > 0.0 {
            h + TB_GAP_MM * MM_TO_PT
        } else {
            0.0
        }
    }

    /// Äußerer Kasten (x, y, w, h) und Felder, alles in pt relativ zum Blatt.
    pub fn cells(&self, page: (f32, f32), margin: f32) -> ((f32, f32, f32, f32), Vec<TbCell>) {
        let (w, h) = self.size(page.0, margin);
        if w <= 0.0 {
            return ((0.0, 0.0, 0.0, 0.0), Vec::new());
        }
        let m = margin.max(4.0 * MM_TO_PT);
        let x = if self.corner.right() { page.0 - m - w } else { m };
        let y = if self.corner.bottom() { page.1 - m - h } else { m };
        let title_h = TB_TITLE_MM * MM_TO_PT;
        let mut out = vec![TbCell { x, y, w, h: title_h, field: 0, big: true }];
        let cols = Self::columns(w);
        let rest = self.fields.len() - 1;
        let row_h = TB_ROW_MM * MM_TO_PT;
        let cw = w / cols as f32;
        for i in 0..rest {
            let (r, c) = (i / cols, i % cols);
            // letztes Feld füllt die Zeile
            let span = if i == rest - 1 { cols - c } else { 1 };
            out.push(TbCell { x: x + c as f32 * cw, y: y + title_h + r as f32 * row_h, w: cw * span as f32, h: row_h, field: i + 1, big: false });
        }
        ((x, y, w, h), out)
    }

    fn encode(&self) -> (String, String) {
        let head = if self.on || !self.fields.is_empty() { format!("{}:{}:{}", if self.on { "on" } else { "off" }, self.corner.id(), self.pages.id()) } else { String::new() };
        // „;“ und „=“ trennen die Gestaltung der Map: Felder deshalb mit „,“ und „:“
        let fields = self.fields.iter().map(|(l, v)| format!("{}:{}", esc(l), esc(v))).collect::<Vec<_>>().join(",");
        (head, fields)
    }

    fn decode(head: &str, fields: &str) -> Self {
        let mut tb = TitleBlock::default();
        let mut it = head.split(':');
        tb.on = it.next() == Some("on");
        if let Some(c) = it.next().and_then(Corner::parse) {
            tb.corner = c;
        }
        if let Some(p) = it.next().and_then(TbPages::parse) {
            tb.pages = p;
        }
        tb.fields = fields
            .split(',')
            .filter(|f| !f.is_empty())
            .take(TITLE_BLOCK_MAX)
            .map(|f| {
                let (l, v) = f.split_once(':').unwrap_or((f, ""));
                (unesc(l), unesc(v))
            })
            .collect();
        tb
    }
}

/// Werte der Platzhalter für ein Blatt.
#[derive(Clone, Debug, Default)]
pub struct PageVars {
    pub title: String,
    pub file: String,
    pub date: String,
    pub page: u32,
    pub pages: u32,
    /// z. B. „100 %“
    pub scale: String,
    /// z. B. „A4 quer“
    pub format: String,
}

impl PageVars {
    /// Setzt die Platzhalter ein: {titel}, {datum}, {seite}, {seiten}, {datei}, {maßstab}, {format}.
    pub fn fill(&self, s: &str) -> String {
        s.replace("{titel}", &self.title)
            .replace("{datum}", &self.date)
            .replace("{seiten}", &self.pages.to_string())
            .replace("{seite}", &self.page.to_string())
            .replace("{datei}", &self.file)
            .replace("{maßstab}", &self.scale)
            .replace("{massstab}", &self.scale)
            .replace("{format}", &self.format)
    }
}

/// Platzhalter der Kopfzeile, wie sie in der Oberfläche angeboten werden.
pub const HEADER_FIELDS: &[(&str, &str)] = &[
    ("{titel}", "Titel der Map"),
    ("{datum}", "heutiges Datum"),
    ("{seite}", "Seitenzahl"),
    ("{seiten}", "Anzahl Seiten"),
    ("{datei}", "Dateiname"),
    ("{maßstab}", "Druckmaßstab"),
    ("{format}", "Papierformat"),
];

/// Schreibt Trennzeichen der Seiteneinrichtung um (`|`, `;`, `=`, `%`).
fn esc(s: &str) -> String {
    s.replace('%', "%25").replace('|', "%7C").replace(';', "%3B").replace('=', "%3D").replace(',', "%2C").replace(':', "%3A").replace('\n', " ")
}

fn unesc(s: &str) -> String {
    s.replace("%7C", "|").replace("%3B", ";").replace("%3D", "=").replace("%2C", ",").replace("%3A", ":").replace("%25", "%")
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
        PageSetup { paper: "A4".into(), custom: (500.0, 300.0), orientation: Orientation::Auto, margin_mm: 10.0, background: true, canvas: false, fit_one: false, scale_pct: 100.0, header: Default::default(), title_block: TitleBlock::default() }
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
        let res = self.title_block.reserve(pw, m);
        let z = ((pw - 2.0 * m) / content_w.max(1.0)).min((ph - 2.0 * m - res).max(10.0) / content_h.max(1.0)).clamp(0.01, 3.0);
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
        let m = self.margin_mm * MM_TO_PT;
        // Platz für den Schriftkopf: die Map rückt von ihm weg
        let reserve = |page: (f32, f32)| self.title_block.reserve(page.0, m);
        let make = |page: (f32, f32), cols: u32, rows: u32, scale: f32| {
            let (ww, wh) = (cols as f32 * page.0 / scale, rows as f32 * page.1 / scale);
            let shift = reserve(page) / 2.0 / scale * if self.title_block.corner.bottom() { 1.0 } else { -1.0 };
            Sheets { page, cols, rows, scale, origin: (cx - ww / 2.0, cy - wh / 2.0 + shift) }
        };
        if self.fit_one || !self.canvas {
            let (pw, ph, z) = self.fit(w, h);
            return make((pw, ph), 1, 1, z);
        }
        let z = self.scale();
        let tiles = |(pw, ph): (f32, f32)| {
            let n = |len: f32, p: f32| (((len * z + 2.0 * m) / p).ceil() as u32).clamp(1, 400);
            (n(w, pw), n(h + reserve((pw, ph)) / z, ph))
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

    /// Kopfzeile mit eingesetzten Platzhaltern (siehe [`PageVars::fill`]).
    pub fn header_text(&self, part: usize, vars: &PageVars) -> String {
        self.header.get(part).map_or_else(String::new, |h| vars.fill(h))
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
        let mut s = format!(
            "{}|{}x{}|{o}|{}|{}|{}|{}|{}|{}|{}|{}",
            self.paper, self.custom.0, self.custom.1, self.margin_mm, self.background, self.canvas, self.fit_one, self.scale_pct, esc(&self.header[0]), esc(&self.header[1]), esc(&self.header[2])
        );
        let (head, fields) = self.title_block.encode();
        if !head.is_empty() {
            s.push_str(&format!("|{head}|{fields}"));
        }
        s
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
        for (slot, h) in p.header.iter_mut().zip(parts.iter().skip(8)) {
            *slot = unesc(h);
        }
        if let Some(head) = parts.get(11) {
            p.title_block = TitleBlock::decode(head, parts.get(12).copied().unwrap_or_default());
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

    /// Die Seiteneinrichtung steht in der Gestaltung der Map, die „;“ und „=“ als Trenner nutzt.
    #[test]
    fn title_block_survives_map_style() {
        let mut p = PageSetup { canvas: true, ..Default::default() };
        p.title_block.on = true;
        p.title_block.fields = vec![("Titel".into(), "{titel}".into()), ("Projekt: A; B=C, D".into(), "x|y%".into())];
        let st = crate::model::MapStyle { page: Some(p.encode()), ..Default::default() };
        let back = crate::model::MapStyle::decode(&st.encode());
        assert_eq!(PageSetup::decode(back.page.as_deref().unwrap()), p);
    }

    #[test]
    fn header_roundtrip_and_fields() {
        let p = PageSetup { header: ["{titel}".into(), "A|B; c=d 50%".into(), "Seite {seite} von {seiten}".into()], scale_pct: 75.0, ..Default::default() };
        let q = PageSetup::decode(&p.encode());
        assert_eq!(q, p);
        assert!(!p.encode().contains(';') && !p.encode().contains('='));
        let v = PageVars { title: "Plan".into(), file: "plan.mm".into(), date: "2026-12-16".into(), page: 2, pages: 3, scale: "100 %".into(), format: "A4 quer".into() };
        assert_eq!(q.header_text(2, &v), "Seite 2 von 3");
        assert_eq!(q.header_text(0, &v), "Plan");
        assert_eq!(v.fill("{maßstab} · {format}"), "100 % · A4 quer");
    }

    #[test]
    fn title_block_roundtrip_layout_and_reserve() {
        let mut p = PageSetup { canvas: true, ..Default::default() };
        // ältere Dateien ohne Schriftkopf
        assert_eq!(PageSetup::decode(&p.encode()).title_block, TitleBlock::default());
        p.title_block = TitleBlock { on: true, corner: Corner::TopLeft, pages: TbPages::Last, fields: TITLE_BLOCK_DEFAULT.iter().map(|(l, v)| (l.to_string(), v.to_string())).collect() };
        p.title_block.fields[1].1 = "A=B; C|D 5%".into();
        assert_eq!(PageSetup::decode(&p.encode()), p);
        // Felder: Titel über die ganze Breite, dann 3 Spalten, das letzte füllt die Zeile
        let page = p.page_pt(100.0, 100.0);
        let m = p.margin_mm * MM_TO_PT;
        let ((x, y, w, h), cells) = p.title_block.cells(page, m);
        assert_eq!(cells.len(), TITLE_BLOCK_DEFAULT.len());
        assert!((x - m).abs() < 0.01 && (y - m).abs() < 0.01);
        assert!((cells[0].w - w).abs() < 0.01 && cells[0].big);
        let last = cells.last().unwrap();
        assert!((last.x + last.w - (x + w)).abs() < 0.01 && (last.y + last.h - (y + h)).abs() < 0.01);
        assert!(p.title_block.on_page(3, 3) && !p.title_block.on_page(1, 3));
        // die Map bekommt weniger Platz: eingepasst kleiner, im Maßstab eher eine Seite mehr
        let fit = PageSetup { fit_one: true, ..p.clone() };
        let plain = PageSetup { fit_one: true, title_block: TitleBlock::default(), ..p.clone() };
        assert!(fit.fit(400.0, 600.0).2 < plain.fit(400.0, 600.0).2);
        let tall = (0.0, 0.0, 400.0, 700.0);
        assert!(p.sheets(tall).count() >= PageSetup { title_block: TitleBlock::default(), ..p.clone() }.sheets(tall).count());
        // ausgeschaltet: kein Platzbedarf
        p.title_block.on = false;
        assert_eq!(p.title_block.reserve(page.0, m), 0.0);
        assert_eq!(PageSetup::decode(&p.encode()), p);
    }
}
