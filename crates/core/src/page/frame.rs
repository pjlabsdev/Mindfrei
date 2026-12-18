//! Zeichnungsrahmen: einfacher Rahmen oder Normrahmen nach ISO 5457 mit Heftrand,
//! Feldeinteilung (1, 2, 3 … / A, B, C …) und Mittenmarken.

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameKind {
    /// kein Rahmen
    None,
    /// eine Linie um den Zeichenbereich
    Simple,
    /// Rahmen nach ISO 5457: breite Rahmenlinie, Feldeinteilung, Mittenmarken
    Norm,
}

impl FrameKind {
    pub const ALL: [(FrameKind, &'static str, &'static str); 3] = [(FrameKind::None, "none", "Ohne Rahmen"), (FrameKind::Simple, "simple", "Einfacher Rahmen"), (FrameKind::Norm, "norm", "Normrahmen (ISO 5457)")];
    pub fn id(self) -> &'static str {
        FrameKind::ALL.iter().find(|c| c.0 == self).map_or("none", |c| c.1)
    }
    pub fn parse(s: &str) -> Option<FrameKind> {
        let s = s.to_ascii_lowercase();
        let s = match s.as_str() {
            "iso" | "iso5457" | "din" => "norm",
            "off" | "" => "none",
            x => x,
        };
        FrameKind::ALL.iter().find(|c| c.1 == s).map(|c| c.0)
    }
    pub fn name(self) -> &'static str {
        FrameKind::ALL.iter().find(|c| c.0 == self).map_or("", |c| c.2)
    }
}

/// Rahmen des Blatts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub kind: FrameKind,
    /// Heftrand: links 20 mm statt 10 mm
    pub filing: bool,
    /// Feldeinteilung am Rand (nur beim Normrahmen)
    pub zones: bool,
}

impl Default for Frame {
    fn default() -> Self {
        Frame { kind: FrameKind::None, filing: false, zones: true }
    }
}

/// Abstand der Rahmenlinie vom Blattrand in mm (ISO 5457), links mit Heftrand
pub const FRAME_BORDER_MM: f32 = 10.0;
pub const FRAME_FILING_MM: f32 = 20.0;
/// Breite des Streifens mit der Feldeinteilung außen an der Rahmenlinie
pub const FRAME_ZONE_STRIP_MM: f32 = 5.0;
/// Sollänge eines Felds der Einteilung
pub const FRAME_ZONE_MM: f32 = 50.0;
/// Schrift der Feldeinteilung in pt (3,5 mm)
pub const FRAME_LABEL_PT: f32 = 3.5 * MM_TO_PT * 0.75;

/// Linie (Anfang, Ende in pt relativ zum Blatt) mit Strichstärke in mm.
#[derive(Clone, Debug, PartialEq)]
pub struct FrameLine {
    pub a: (f32, f32),
    pub b: (f32, f32),
    pub width_mm: f32,
}

/// Was zum Rahmen auf einem Blatt gehört.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FrameParts {
    /// Innenkante des Rahmens (x, y, w, h) in pt
    pub inner: (f32, f32, f32, f32),
    pub lines: Vec<FrameLine>,
    /// Beschriftung der Felder: Mittelpunkt in pt und Text
    pub labels: Vec<((f32, f32), String)>,
}

/// Buchstaben der Feldeinteilung ohne I und O (verwechselbar mit 1 und 0).
fn zone_letter(i: usize) -> String {
    const L: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ";
    let one = |n: usize| (L[n % L.len()] as char).to_string();
    if i < L.len() {
        one(i)
    } else {
        format!("{}{}", one(i / L.len() - 1), one(i))
    }
}

/// Anzahl der Felder auf einer Seite der Länge `len` pt: gerade, damit die Mittenmarke auf
/// eine Feldgrenze fällt (A4 hoch 4 × 6, A3 quer 8 × 6, A0 quer 24 × 16).
pub fn zone_count(len: f32) -> usize {
    let n = (len / (FRAME_ZONE_MM * MM_TO_PT)).round().max(2.0) as usize;
    n + n % 2
}

impl Frame {
    pub fn on(&self) -> bool {
        self.kind != FrameKind::None
    }

    /// Abstand der Rahmenlinie vom Blattrand in pt: links, oben, rechts, unten
    pub fn insets(&self) -> [f32; 4] {
        if !self.on() {
            return [0.0; 4];
        }
        let b = FRAME_BORDER_MM * MM_TO_PT;
        let l = if self.filing { FRAME_FILING_MM * MM_TO_PT } else { b };
        [l, b, b, b]
    }

    /// Linien und Beschriftung des Rahmens auf einem Blatt der Größe `page` (pt).
    pub fn parts(&self, page: (f32, f32)) -> FrameParts {
        if !self.on() {
            return FrameParts { inner: (0.0, 0.0, page.0, page.1), ..Default::default() };
        }
        let [l, t, r, b] = self.insets();
        let (x0, y0, x1, y1) = (l, t, page.0 - r, page.1 - b);
        let mut out = FrameParts { inner: (x0, y0, x1 - x0, y1 - y0), ..Default::default() };
        let rect = |out: &mut FrameParts, x0: f32, y0: f32, x1: f32, y1: f32, w: f32| {
            for (a, b) in [((x0, y0), (x1, y0)), ((x1, y0), (x1, y1)), ((x1, y1), (x0, y1)), ((x0, y1), (x0, y0))] {
                out.lines.push(FrameLine { a, b, width_mm: w });
            }
        };
        if self.kind == FrameKind::Simple {
            rect(&mut out, x0, y0, x1, y1, 0.5);
            return out;
        }
        rect(&mut out, x0, y0, x1, y1, 0.7);
        let s = FRAME_ZONE_STRIP_MM * MM_TO_PT;
        if self.zones {
            // äußere dünne Linie des Streifens mit der Feldeinteilung
            rect(&mut out, x0 - s, y0 - s, x1 + s, y1 + s, 0.25);
            let (cols, rows) = (zone_count(x1 - x0), zone_count(y1 - y0));
            let (zw, zh) = ((x1 - x0) / cols as f32, (y1 - y0) / rows as f32);
            for i in 0..cols {
                let x = x0 + i as f32 * zw;
                if i > 0 {
                    out.lines.push(FrameLine { a: (x, y0 - s), b: (x, y0), width_mm: 0.35 });
                    out.lines.push(FrameLine { a: (x, y1), b: (x, y1 + s), width_mm: 0.35 });
                }
                let n = (i + 1).to_string();
                out.labels.push(((x + zw / 2.0, y0 - s / 2.0), n.clone()));
                out.labels.push(((x + zw / 2.0, y1 + s / 2.0), n));
            }
            for j in 0..rows {
                let y = y0 + j as f32 * zh;
                if j > 0 {
                    out.lines.push(FrameLine { a: (x0 - s, y), b: (x0, y), width_mm: 0.35 });
                    out.lines.push(FrameLine { a: (x1, y), b: (x1 + s, y), width_mm: 0.35 });
                }
                let c = zone_letter(j);
                out.labels.push(((x0 - s / 2.0, y + zh / 2.0), c.clone()));
                out.labels.push(((x1 + s / 2.0, y + zh / 2.0), c));
            }
        }
        // Mittenmarken: vom Blattrand bis 5 mm in den Zeichenbereich
        let (cx, cy) = (page.0 / 2.0, page.1 / 2.0);
        let mut mark = |a: (f32, f32), b: (f32, f32)| out.lines.push(FrameLine { a, b, width_mm: 0.7 });
        mark((cx, 0.0), (cx, y0 + s));
        mark((cx, page.1), (cx, y1 - s));
        mark((0.0, cy), (x0 + s, cy));
        mark((page.0, cy), (x1 - s, cy));
        out
    }

    pub(super) fn encode(&self) -> String {
        format!("{}:{}:{}", self.kind.id(), self.filing as u8, self.zones as u8)
    }

    pub(super) fn decode(s: &str) -> Self {
        let mut f = Frame::default();
        let mut it = s.split(':');
        f.kind = it.next().and_then(FrameKind::parse).unwrap_or(FrameKind::None);
        f.filing = it.next() == Some("1");
        f.zones = it.next() != Some("0");
        f
    }
}
