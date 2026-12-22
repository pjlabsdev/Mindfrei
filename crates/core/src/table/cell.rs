//! Format einer einzelnen Zelle und einer Rahmenlinie.

/// Waagrechte Ausrichtung
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HAlign {
    #[default]
    Left,
    Center,
    Right,
}

/// Senkrechte Ausrichtung
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VAlign {
    Top,
    #[default]
    Middle,
    Bottom,
}

impl HAlign {
    pub fn id(self) -> &'static str {
        match self {
            HAlign::Left => "left",
            HAlign::Center => "center",
            HAlign::Right => "right",
        }
    }
    pub fn from_id(s: &str) -> Option<Self> {
        [HAlign::Left, HAlign::Center, HAlign::Right].into_iter().find(|a| a.id() == s)
    }
}

impl VAlign {
    pub fn id(self) -> &'static str {
        match self {
            VAlign::Top => "top",
            VAlign::Middle => "middle",
            VAlign::Bottom => "bottom",
        }
    }
    pub fn from_id(s: &str) -> Option<Self> {
        [VAlign::Top, VAlign::Middle, VAlign::Bottom].into_iter().find(|a| a.id() == s)
    }
}

/// Eigenes Format einer Zelle; `None` = wie die Formatvorlage der Tabelle.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CellFmt {
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underline: Option<bool>,
    pub strike: Option<bool>,
    /// Schriftfarbe #rrggbb
    pub color: Option<String>,
    /// Schriftgröße in Punkt
    pub size: Option<f32>,
    pub h: Option<HAlign>,
    pub v: Option<VAlign>,
    /// Textrichtung: 90 (von oben nach unten) oder 270 (von unten nach oben)
    pub turn: Option<u16>,
    /// Formel, aus der der Text der Zelle berechnet wurde (`=SUM(ABOVE)`), und Zahlenformat
    pub formula: Option<String>,
    pub number: Option<String>,
}

/// Schriftgröße in Zellen ohne eigene Größe
pub const CELL_SIZE: f32 = 12.5;
pub const MIN_SIZE: f32 = crate::model::FONT_PT_MIN;
pub const MAX_SIZE: f32 = crate::model::FONT_PT_MAX;

fn bit(v: Option<bool>, key: char, out: &mut Vec<String>) {
    if let Some(b) = v {
        out.push(format!("{key}{}", u8::from(b)));
    }
}

/// Zeichen, die in der Kurzform eine Bedeutung haben, verstecken.
fn hide(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        if b.is_ascii_graphic() && !matches!(b, b';' | b',' | b'%') {
            o.push(b as char);
        } else {
            o.push_str(&format!("%{b:02x}"));
        }
    }
    o
}

fn reveal(s: &str) -> String {
    let b = s.as_bytes();
    let mut o = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| b.get(i + 1..i + 3)).flatten().and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
        match hex {
            Some(x) => {
                o.push(x);
                i += 3;
            }
            None => {
                o.push(b[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&o).into_owned()
}

impl CellFmt {
    pub fn is_empty(&self) -> bool {
        *self == CellFmt::default()
    }

    /// Zeichen- und Absatzformat ohne die Formel (für neue Zeilen und Spalten neben dieser Zelle).
    pub fn without_formula(&self) -> CellFmt {
        CellFmt { formula: None, number: None, ..self.clone() }
    }

    pub(super) fn encode(&self) -> String {
        let mut v = Vec::new();
        bit(self.bold, 'b', &mut v);
        bit(self.italic, 'i', &mut v);
        bit(self.underline, 'u', &mut v);
        bit(self.strike, 's', &mut v);
        if let Some(c) = &self.color {
            v.push(format!("t{c}"));
        }
        if let Some(z) = self.size {
            v.push(format!("z{z}"));
        }
        if let Some(h) = self.h {
            v.push(format!("h{}", h.id()));
        }
        if let Some(a) = self.v {
            v.push(format!("v{}", a.id()));
        }
        if let Some(d) = self.turn {
            v.push(format!("d{d}"));
        }
        if let Some(f) = &self.formula {
            v.push(format!("x{}", hide(f)));
        }
        if let Some(n) = &self.number {
            v.push(format!("n{}", hide(n)));
        }
        v.join(",")
    }

    pub(super) fn decode(s: &str) -> CellFmt {
        let mut f = CellFmt::default();
        for part in s.split(',') {
            let Some(key) = part.chars().next() else { continue };
            let val = &part[key.len_utf8()..];
            let on = match val {
                "1" => Some(true),
                "0" => Some(false),
                _ => None,
            };
            match key {
                'b' => f.bold = on,
                'i' => f.italic = on,
                'u' => f.underline = on,
                's' => f.strike = on,
                't' if super::is_hex(val) => f.color = Some(val.to_lowercase()),
                'z' => f.size = val.parse::<f32>().ok().filter(|x| x.is_finite()).map(|x| x.clamp(MIN_SIZE, MAX_SIZE)),
                'h' => f.h = HAlign::from_id(val),
                'v' => f.v = VAlign::from_id(val),
                'd' => f.turn = val.parse().ok().filter(|d| matches!(d, 90 | 270)),
                'x' => f.formula = Some(reveal(val)).filter(|x| !x.is_empty()),
                'n' => f.number = Some(reveal(val)).filter(|x| !x.is_empty()),
                _ => {}
            }
        }
        f
    }
}

/// Art einer Rahmenlinie
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum LineKind {
    /// ausdrücklich keine Linie
    None,
    #[default]
    Solid,
    Dashed,
    Dotted,
    Double,
}

impl LineKind {
    pub const ALL: [LineKind; 5] = [LineKind::None, LineKind::Solid, LineKind::Dashed, LineKind::Dotted, LineKind::Double];
    pub fn id(self) -> &'static str {
        match self {
            LineKind::None => "none",
            LineKind::Solid => "solid",
            LineKind::Dashed => "dashed",
            LineKind::Dotted => "dotted",
            LineKind::Double => "double",
        }
    }
    pub fn from_id(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.id() == s)
    }
}

/// Eine Rahmenlinie: Art, Breite in Punkt, Farbe (#rrggbb).
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub kind: LineKind,
    pub width: f32,
    pub color: String,
}

impl Line {
    pub fn new(kind: LineKind, width: f32, color: &str) -> Line {
        Line { kind, width: width.clamp(0.25, 6.0), color: color.to_lowercase() }
    }
    pub fn none() -> Line {
        Line { kind: LineKind::None, width: 0.25, color: "#000000".into() }
    }
}
