//! Formatvorlagen für Tabellen und das daraus berechnete Aussehen jeder Zelle und Linie.
//!
//! Eine Vorlage ist Bauart × Farbe, gespeichert als `bauart-farbe` (z. B. `head-1`).

use super::*;

pub type Rgb = [u8; 3];

/// Bauarten: Kennung und deutscher Name
pub const FAMILIES: [(&str, &str); 9] = [
    ("grid", "Raster"),
    ("plain", "Schlicht"),
    ("light", "Raster hell"),
    ("head", "Raster mit farbigem Kopf"),
    ("dark", "Raster kräftig"),
    ("list", "Liste"),
    ("listhead", "Liste mit farbigem Kopf"),
    ("solid", "Liste auf Farbe"),
    ("rule", "Liste mit farbigem Text"),
];

/// Farben der Vorlagen: Grau und sechs Akzente
pub const STYLE_COLORS: [(&str, Rgb); 7] =
    [("Grau", [0x59, 0x59, 0x59]), ("Blau", [0x2f, 0x6d, 0xb5]), ("Orange", [0xc7, 0x6b, 0x1f]), ("Grün", [0x2f, 0x8f, 0x6b]), ("Violett", [0x8a, 0x5c, 0xc2]), ("Rot", [0xc8, 0x46, 0x3d]), ("Türkis", [0x00, 0x83, 0x8a])];

/// Bauart und Farbe einer Kennung.
fn parts(id: &str) -> Option<(&'static str, usize)> {
    let (f, n) = id.split_once('-')?;
    let fam = FAMILIES.iter().find(|x| x.0 == f)?.0;
    n.parse::<usize>().ok().filter(|n| *n < STYLE_COLORS.len()).map(|n| (fam, n))
}

pub fn style_exists(id: &str) -> bool {
    parts(id).is_some()
}

/// Alle Vorlagen, nach Bauart geordnet.
pub fn style_ids() -> Vec<String> {
    FAMILIES.iter().flat_map(|(f, _)| (0..STYLE_COLORS.len()).map(move |i| format!("{f}-{i}"))).collect()
}

/// Mischung mit Weiß: 0 = Weiß, 1 = volle Farbe.
fn tint(c: Rgb, a: f32) -> Rgb {
    c.map(|v| (255.0 + (v as f32 - 255.0) * a).round() as u8)
}

pub fn rgb(hex: &str) -> Option<Rgb> {
    if !is_hex(hex) {
        return None;
    }
    let v = u32::from_str_radix(&hex[1..], 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

pub fn hex(c: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

/// Lesbare Schriftfarbe auf einer Fläche.
pub fn readable_on(c: Rgb) -> Rgb {
    if c[0] as u32 * 299 + c[1] as u32 * 587 + c[2] as u32 * 114 > 140_000 { [25, 25, 25] } else { [255, 255, 255] }
}

/// Fertiges Aussehen einer Zelle. `fill`/`color` `None` = wie das Thema des Punkts.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub fill: Option<Rgb>,
    pub color: Option<Rgb>,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub size: Option<f32>,
    pub h: HAlign,
    pub v: VAlign,
    pub turn: u16,
}

/// Aussehen einer Linie zwischen zwei Zellen oder am Rand.
#[derive(Clone, Debug, PartialEq)]
pub enum Edge {
    /// Gitterlinie in der Farbe des Punkts (Tabelle ohne Formatvorlage)
    Theme,
    None,
    Line(Line),
}

/// Wo eine Zelle in der Vorlage liegt.
struct Place {
    head: bool,
    total: bool,
    first: bool,
    last: bool,
    /// jede zweite Zeile bzw. Spalte
    band: bool,
}

fn style_fill(fam: &str, base: Rgb, p: &Place) -> Rgb {
    const WHITE: Rgb = [255, 255, 255];
    let band = |a: f32| if p.band { tint(base, a) } else { WHITE };
    match fam {
        "plain" => band(0.08),
        "light" | "list" | "rule" => band(0.14),
        "head" | "listhead" if p.head => base,
        "head" => band(0.18),
        "dark" if p.head || p.total || p.first || p.last => base,
        "dark" => tint(base, if p.band { 0.45 } else { 0.24 }),
        "solid" if p.band && !p.head => base.map(|v| (v as f32 * 0.88) as u8),
        "solid" => base,
        _ => WHITE,
    }
}

impl TableFmt {
    fn place(&self, r: usize, c: usize, rows: usize, cols: usize) -> Place {
        let o = self.options;
        let row = r.saturating_sub(usize::from(o.header));
        let col = c.saturating_sub(usize::from(o.first_col));
        let (head, total) = (o.header && r == 0, o.total && r + 1 == rows);
        let (first, last) = (o.first_col && c == 0, o.last_col && c + 1 == cols);
        let band = !head && !total && ((o.band_rows && row.is_multiple_of(2)) || (o.band_cols && !first && !last && col.is_multiple_of(2)));
        Place { head, total, first, last, band }
    }

    /// Aussehen der Zelle aus Formatvorlage und eigenem Format.
    pub fn look(&self, r: usize, c: usize, rows: usize, cols: usize) -> Look {
        let p = self.place(r, c, rows, cols);
        let mut l = Look {
            fill: None,
            color: None,
            bold: p.head || p.total || p.first || p.last,
            italic: false,
            underline: false,
            strike: false,
            size: None,
            h: HAlign::Left,
            v: VAlign::Middle,
            turn: 0,
        };
        if let Some((fam, n)) = parts(&self.style) {
            let base = STYLE_COLORS[n].1;
            let fill = style_fill(fam, base, &p);
            l.fill = Some(fill);
            l.color = Some(if fam == "rule" { base.map(|v| (v as f32 * 0.85) as u8) } else { readable_on(fill) });
        } else if self.style.is_empty() && self.span(r, c).is_some_and(|s| s != (1, 1)) {
            // Tabellen ohne Vorlage: verbundene Zellen stehen seit jeher mittig
            l.h = HAlign::Center;
        }
        match self.fill(r, c) {
            Some(crate::theme::NO_COLOR) => {
                l.fill = None;
                l.color = None;
            }
            Some(f) => {
                l.fill = rgb(f).or(l.fill);
                l.color = l.fill.map(readable_on);
            }
            None => {}
        }
        if let Some(f) = self.cells.get(&(r, c)) {
            l.bold = f.bold.unwrap_or(l.bold);
            l.italic = f.italic.unwrap_or(l.italic);
            l.underline = f.underline.unwrap_or(l.underline);
            l.strike = f.strike.unwrap_or(l.strike);
            l.color = f.color.as_deref().and_then(rgb).or(l.color);
            l.size = f.size;
            l.h = f.h.unwrap_or(l.h);
            l.v = f.v.unwrap_or(l.v);
            l.turn = f.turn.unwrap_or(0);
        }
        l
    }

    /// Waagrechte Linie `line` (0 = oberer Rand) über der Spalte `c`.
    pub fn edge_h(&self, line: usize, c: usize, rows: usize, cols: usize) -> Edge {
        match self.lines_h.get(&(line, c)) {
            Some(l) if l.kind == LineKind::None => Edge::None,
            Some(l) => Edge::Line(l.clone()),
            None => self.style_edge(true, line, c, rows, cols),
        }
    }

    /// Senkrechte Linie `line` (0 = linker Rand) in der Zeile `r`.
    pub fn edge_v(&self, r: usize, line: usize, rows: usize, cols: usize) -> Edge {
        match self.lines_v.get(&(r, line)) {
            Some(l) if l.kind == LineKind::None => Edge::None,
            Some(l) => Edge::Line(l.clone()),
            None => self.style_edge(false, line, r, rows, cols),
        }
    }

    /// Linie der Formatvorlage: `line` quer zur Richtung, `across` die Zelle entlang der Linie.
    fn style_edge(&self, horizontal: bool, line: usize, across: usize, rows: usize, cols: usize) -> Edge {
        let Some((fam, n)) = parts(&self.style) else { return Edge::Theme };
        let base = STYLE_COLORS[n].1;
        let count = if horizontal { rows } else { cols };
        let outer = line == 0 || line == count;
        let under_head = horizontal && self.options.header && line == 1;
        let over_total = horizontal && self.options.total && line + 1 == rows && rows > 1;
        let solid = |w: f32, c: Rgb| Edge::Line(Line::new(LineKind::Solid, w, &hex(c)));
        match fam {
            "grid" => solid(0.75, if n == 0 { [0, 0, 0] } else { base }),
            "plain" => solid(0.75, tint(base, 0.4)),
            _ if over_total => Edge::Line(Line::new(LineKind::Double, 2.25, &hex(if matches!(fam, "solid" | "dark") { [255, 255, 255] } else { base }))),
            "light" if under_head => solid(1.5, base),
            "light" => solid(0.75, tint(base, 0.55)),
            "head" => {
                // im farbigen Kopf keine helleren Trennlinien
                let in_head = !horizontal && self.options.header && across == 0;
                solid(0.75, if in_head || (horizontal && line <= 1 && self.options.header) { base } else { tint(base, 0.6) })
            }
            "dark" => solid(0.75, [255, 255, 255]),
            "list" if horizontal && (outer || under_head) => solid(if under_head { 1.0 } else { 0.75 }, base),
            "rule" if horizontal && (outer || under_head) => solid(1.0, base),
            "listhead" if outer => solid(0.75, base),
            "listhead" if horizontal => solid(0.75, tint(base, 0.5)),
            "solid" if under_head => solid(2.25, [255, 255, 255]),
            "solid" if !horizontal && !outer => solid(0.5, [255, 255, 255]),
            _ => Edge::None,
        }
    }

    /// Ob die Tabelle eine Formatvorlage hat (dann ist der Grund hell statt in der Farbe des Punkts).
    pub fn styled(&self) -> bool {
        style_exists(&self.style)
    }
}
