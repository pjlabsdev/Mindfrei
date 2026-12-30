//! Designvorlagen und Farbschemata wie in EdrawMind: dieselben 55 Designs und 51 Farbschemata,
//! gelesen aus den Programmdateien von EdrawMind 12 (`Contents/Config/PresetTheme*.xml`,
//! erzeugt mit `packaging/edraw_designs.py`). Ein Design legt je Ebene (Mitte, Hauptast,
//! Unterpunkt, tiefere Ebenen, freier Punkt) Form, Füllung, Rand, Textfarbe und die Linie zum
//! Elternpunkt fest; die Farben beziehen sich auf ein Farbschema (Weiß, Schwarz, Akzent 1–10)
//! und lassen sich darum wie in EdrawMind über „Farben“ austauschen.
//! Davor stehen die eigenen Designs von Mindfrei mit eigenem Farbschema ([`own`]).

mod data;
pub mod mode;
pub mod own;
pub mod things;

use crate::model::{LineStyle, Shape};
use crate::theme::Theme;
use ecolor::Color32;
use std::sync::LazyLock;

/// Farbe eines Designs: Farbschema-Eintrag (1 = Weiß, 2 = Schwarz, 3–12 = Akzent 1–10) mit
/// Aufhellung (`tint` > 0), Abdunklung (`tint` < 0 oder `shade`) – oder eine feste Farbe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct P {
    base: u8,
    tint: i8,
    shade: u8,
    argb: u32,
}

impl P {
    pub const NONE: P = P { base: 0, tint: 0, shade: 0, argb: 0 };
    const FIXED: u8 = 255;
    pub const fn t(base: u8, tint: i8, shade: u8) -> P {
        P { base, tint, shade, argb: 0 }
    }
    pub const fn fixed(argb: u32) -> P {
        P { base: P::FIXED, tint: 0, shade: 0, argb }
    }
    pub fn is_none(self) -> bool {
        self.base == 0 || (self.base == P::FIXED && self.argb >> 24 == 0)
    }
    /// Hängt die Farbe am Farbschema (und wechselt damit je Hauptast im Regenbogen)?
    pub fn is_accent(self) -> bool {
        (3..=12).contains(&self.base)
    }
}

/// Regenbogen-Nummer der Mitte (sie nimmt Akzent 1, die Äste Akzent 2, 3, …).
pub const ROOT: usize = usize::MAX;

/// Aussehen einer Ebene.
#[derive(Clone, Copy, Debug)]
pub struct L {
    /// Form wie in EdrawMind: 1 Rechteck (Ecken nach `round`), 2 Rechteck, 3 Ellipse, 4 Kreis,
    /// 5 Unterstrichen, 6 ohne Rand, 7 Raute, 8 Parallelogramm, 9 Sechseck, 10 Achteck,
    /// 11 Kapsel, 13 Wolke, 24 weich gerundet
    pub shape: u8,
    pub fill: P,
    /// zweite Farbe eines Verlaufs (sonst `NONE`)
    pub fill2: P,
    pub line: P,
    pub lw: f32,
    pub round: f32,
    pub text: P,
    pub hand: bool,
    pub shadow: bool,
}

/// Linie von einer Ebene zur nächsten.
#[derive(Clone, Copy, Debug)]
pub struct E {
    /// Linienart wie in EdrawMind (1 Kurve, 2 Gerade, 3/4 Winkel, 5/10/11 Kurve, 6 Gerade)
    pub style: u8,
    /// zur Spitze hin dünner werdend
    pub taper: bool,
    pub w: f32,
    pub col: P,
}

/// Umrandung oder Zusammenfassungs-Klammer eines Designs.
#[derive(Clone, Copy, Debug)]
pub struct B {
    pub fill: P,
    pub line: P,
    pub lw: f32,
    pub round: f32,
    /// gestrichelt
    pub dash: bool,
}

/// Linienführung eines Designs, wie EdrawMind sie zeichnet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Conn {
    /// Kurve (EdrawMind 1, 5, 10)
    Curve,
    /// gerade Linie direkt zum Punkt (0)
    Straight,
    /// schräg hinaus, dann waagrecht zum Punkt (2, 6)
    Angled,
    /// rechter Winkel (3, 4)
    Elbow,
    /// rechter Winkel mit runder Ecke (11)
    Round,
}

/// Designvorlage.
#[derive(Clone, Debug)]
pub struct D {
    /// Nummer des Designs in EdrawMind (`PresetThemes.xml`)
    pub id: u16,
    pub name: &'static str,
    /// Farbschema, das das Design mitbringt
    pub palette: u16,
    pub rainbow: bool,
    /// so viele Farben wechseln sich im Regenbogen ab
    pub cycle: u8,
    pub bg: P,
    /// Papierstruktur als Hintergrund
    pub paper: bool,
    /// Mitte, Hauptast, Unterpunkt, tiefere Ebenen, freier Punkt
    pub levels: [L; 5],
    /// Mitte → Hauptast, Hauptast → Unterpunkt, tiefer
    pub edges: [E; 3],
    /// Umrandung
    pub boundary: B,
    /// Klammer der Zusammenfassung
    pub sum_line: B,
    /// Thema der Zusammenfassung
    pub sum_topic: L,
    /// Callout (Sprechblase am Punkt)
    pub callout: L,
    /// Beziehungslinie
    pub relation: B,
    /// Schriftgrößen: Mitte, Hauptast, Unterpunkt, freier Punkt, Zusammenfassung
    pub fonts: [f32; 5],
}

/// Farbschema: zehn Akzentfarben.
#[derive(Clone, Debug)]
pub struct Pal {
    pub id: u16,
    pub name: &'static str,
    /// englischer Name in EdrawMind
    pub en: &'static str,
    pub acc: [u32; 10],
}

/// Alle Designs: erst die eigenen, dann die übrigen.
pub fn designs() -> &'static [D] {
    static ALL: LazyLock<Vec<D>> = LazyLock::new(|| own::designs().chain(data::DESIGNS).cloned().collect());
    &ALL
}

/// Alle Farbschemata: erst die der eigenen Designs, dann die übrigen.
pub fn palettes() -> &'static [Pal] {
    static ALL: LazyLock<Vec<Pal>> = LazyLock::new(|| own::palettes().chain(data::PALETTES).cloned().collect());
    &ALL
}

pub fn design(id: u16) -> Option<&'static D> {
    designs().iter().find(|d| d.id == id)
}

pub fn design_named(name: &str) -> Option<&'static D> {
    let n = name.trim();
    designs().iter().find(|d| d.name.eq_ignore_ascii_case(n)).or_else(|| n.parse::<u16>().ok().and_then(design))
}

pub fn palette(id: u16) -> Option<&'static Pal> {
    palettes().iter().find(|p| p.id == id)
}

pub fn palette_named(name: &str) -> Option<&'static Pal> {
    let n = name.trim();
    palettes().iter().find(|p| p.name.eq_ignore_ascii_case(n) || p.en.eq_ignore_ascii_case(n)).or_else(|| n.parse::<u16>().ok().and_then(palette))
}

/// Ist das Design dunkel (dunkler Hintergrund)? Gruppe „Dunkel“ in der Galerie.
pub fn is_dark(d: &D) -> bool {
    let pal = palette(d.palette).unwrap_or(&palettes()[0]);
    mode::native_dark(d, pal)
}

fn lum(c: Color32) -> f32 {
    (0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32) / 255.0
}

// sRGB ↔ linear: EdrawMind hellt und dunkelt im linearen Farbraum auf (nachgemessen an den
// gespeicherten Ergebniswerten der Vorlagen, z. B. Schwarz mit Aufhellung 6 → #454545).
fn to_lin(v: u8) -> f32 {
    let c = v as f32 / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}
fn to_srgb(l: f32) -> u8 {
    let l = l.clamp(0.0, 1.0);
    let c = if l <= 0.003_130_8 { l * 12.92 } else { 1.055 * l.powf(1.0 / 2.4) - 0.055 };
    (c * 255.0).round() as u8
}
fn toward(c: Color32, target: f32, f: f32) -> Color32 {
    let m = |v: u8| to_srgb(to_lin(v) + (target - to_lin(v)) * f);
    Color32::from_rgba_unmultiplied(m(c.r()), m(c.g()), m(c.b()), c.a())
}

fn argb(v: u32) -> Color32 {
    Color32::from_rgba_unmultiplied((v >> 16) as u8, (v >> 8) as u8, v as u8, (v >> 24) as u8)
}

impl P {
    /// Farbe im Farbschema `pal`; `shift` verschiebt Akzentfarben um so viele Plätze (Regenbogen).
    /// `rainbow`: Nummer des Hauptasts im Regenbogen ([`ROOT`] für die Mitte: Akzent 1). Dann nimmt jede Akzentfarbe wie in
    /// EdrawMind die Farbe des Asts: Akzent 2, 3, … im Wechsel von `cycle` Farben.
    pub fn resolve(self, pal: &Pal, rainbow: Option<usize>, cycle: u8) -> Option<Color32> {
        let c = match self.base {
            0 => return None,
            P::FIXED => {
                let c = argb(self.argb);
                return (c.a() > 0).then_some(c);
            }
            1 => Color32::WHITE,
            2 => Color32::BLACK,
            b @ 3..=12 => {
                let i = match rainbow {
                    Some(ROOT) => 0,
                    Some(n) => (1 + n % cycle.max(1) as usize) % 10,
                    None => (b - 3) as usize,
                };
                argb(pal.acc[i] | 0xff00_0000)
            }
            _ => return None,
        };
        let mut c = c;
        if self.tint > 0 {
            c = toward(c, 1.0, self.tint as f32 / 100.0);
        } else if self.tint < 0 {
            c = toward(c, 0.0, -(self.tint as f32) / 100.0);
        }
        if self.shade > 0 {
            c = toward(c, 0.0, self.shade as f32 / 100.0);
        }
        Some(c)
    }
}

impl D {
    pub fn bg_color(&self, pal: &Pal) -> Color32 {
        self.bg.resolve(pal, None, self.cycle).unwrap_or(Color32::WHITE)
    }

    /// Aussehen einer Ebene (0 = Mitte); freie Punkte haben ihr eigenes.
    pub fn level(&self, depth: usize, free: bool) -> &L {
        if free && depth > 0 {
            return &self.levels[4];
        }
        &self.levels[depth.min(3)]
    }

    /// Linie zu einem Punkt der Ebene `depth` (≥ 1).
    pub fn edge(&self, depth: usize) -> &E {
        &self.edges[depth.saturating_sub(1).min(2)]
    }

    /// Wie weit Akzentfarben für den Hauptast Nr. `branch` verschoben werden.
    pub fn shift(&self, branch: usize) -> Option<usize> {
        self.rainbow.then_some(branch)
    }

    /// So viele Farben wechseln sich ab, wenn der Regenbogen an ist. Einfarbige Designs haben
    /// keine eigene Folge und nehmen die ersten Farben ihres Farbschemas.
    pub fn colors(&self) -> u8 {
        if self.cycle > 1 { self.cycle } else { 6 }
    }

    /// Farbe des Hauptasts Nr. `branch` im Regenbogen, auch wenn das Design selbst keine Akzente setzt.
    pub fn rainbow_hue(&self, pal: &Pal, branch: usize) -> Color32 {
        self.branch_color(pal, Some(branch)).filter(|_| self.edges[0].col.is_accent() || self.levels[1].fill.is_accent()).or_else(|| P::t(3, 0, 0).resolve(pal, Some(branch), self.colors())).unwrap_or(Color32::GRAY)
    }

    /// Wechselt der Regenbogen die Farbe eines Themas der Ebenen `from` bis `depth`, auch ohne die Linien?
    pub fn takes_rainbow(&self, from: usize, depth: usize) -> bool {
        self.levels.iter().take(depth.clamp(1, 3) + 1).skip(from).flat_map(|l| [l.fill, l.fill2, if l.lw > 0.0 && l.shape != 6 { l.line } else { P::NONE }, l.text]).any(P::is_accent)
    }

    /// Kennfarbe eines Hauptasts: Linie zum Hauptast, sonst seine Füllung oder sein Rand.
    /// `rainbow`: seine Nummer im Regenbogen, siehe [`P::resolve`].
    pub fn branch_color(&self, pal: &Pal, rainbow: Option<usize>) -> Option<Color32> {
        let m = &self.levels[1];
        [self.edges[0].col, m.fill, m.line, self.edges[1].col]
            .into_iter()
            .find(|p| p.is_accent())
            .or_else(|| [self.edges[0].col, m.fill, m.line].into_iter().find(|p| !p.is_none()))
            .and_then(|p| p.resolve(pal, rainbow, self.colors()))
    }

    /// Nächstliegende Form von Mindfrei für Unterpunkte (Anschluss der Linien, Abstände).
    pub fn shape(&self) -> Shape {
        mindfrei_shape(&self.levels[2])
    }

    /// Nächstliegende Linienführung von Mindfrei (Hauptäste).
    pub fn line(&self) -> LineStyle {
        line_style(&self.edges[0])
    }

    /// Handgezeichneter Stil (Mitte oder Hauptäste so gestaltet).
    pub fn hand_drawn(&self) -> bool {
        self.levels[0].hand || self.levels[1].hand
    }

    /// Farbthema dieses Designs im Farbschema `pal`.
    pub fn theme(&self, pal: &Pal) -> Theme {
        let bg = self.bg_color(pal);
        let dark = lum(bg) < 0.45;
        let ink = if dark { Color32::from_rgb(0xee, 0xee, 0xee) } else { Color32::from_rgb(0x24, 0x24, 0x24) };
        let root = &self.levels[0];
        let rr = self.rainbow.then_some(ROOT);
        let root_fill = root.fill.resolve(pal, rr, self.cycle).or_else(|| root.line.resolve(pal, rr, self.cycle)).unwrap_or(ink);
        let root_text = root.text.resolve(pal, rr, self.cycle).unwrap_or(ink);
        let text = self.levels[2].text.resolve(pal, None, self.cycle).unwrap_or(ink);
        let n = if self.rainbow { self.cycle.max(1) as usize } else { 1 };
        let branches: Vec<Color32> = (0..n).map(|i| self.branch_color(pal, self.shift(i)).unwrap_or(ink)).collect();
        crate::theme::derive(self.name, dark, bg, root_fill.to_opaque(), root_text.to_opaque(), text.to_opaque(), branches)
    }
}

/// Form von Mindfrei, die einer Ebene am nächsten kommt.
pub fn mindfrei_shape(l: &L) -> Shape {
    match l.shape {
        5 => Shape::Underline,
        6 => Shape::Plain,
        11 | 3 | 4 | 13 => Shape::Capsule,
        1 if l.round <= 2.0 => Shape::Rect,
        2 => Shape::Rect,
        _ => Shape::Rounded,
    }
}

/// Linienführung von Mindfrei für eine Linie von EdrawMind.
/// Linienführung einer Linie von EdrawMind.
pub fn conn(e: &E) -> Conn {
    match e.style {
        0 => Conn::Straight,
        2 | 6 => Conn::Angled,
        3 | 4 => Conn::Elbow,
        11 => Conn::Round,
        _ => Conn::Curve,
    }
}

pub fn line_style(e: &E) -> LineStyle {
    if e.taper {
        return LineStyle::Taper;
    }
    match e.style {
        0 | 2 | 6 => LineStyle::Straight,
        3 | 4 => LineStyle::Elbow,
        _ => LineStyle::Curve,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_designs_and_palettes() {
        assert_eq!((own::designs().count(), data::DESIGNS.len()), (100, 55));
        assert_eq!((own::palettes().count(), data::PALETTES.len()), (100, 51));
        let mut names: Vec<&str> = designs().iter().map(|d| d.name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), 155, "Namen eindeutig");
        for d in designs() {
            assert!(palette(d.palette).is_some(), "{}", d.name);
            for t in crate::theme::themes() {
                assert!(!t.name.eq_ignore_ascii_case(d.name) || t.name == d.name, "Name {} doppelt", d.name);
            }
        }
        assert_eq!(data::DESIGNS.iter().filter(|d| is_dark(d)).count(), 15);
    }

    /// Jedes eigene Design hat Motiv, Farbschema und eine mitgelieferte Schrift; die Schrift hebt
    /// sich auf jeder Ebene von Fläche oder Hintergrund ab.
    #[test]
    fn own_designs_are_complete_and_readable() {
        for d in own::designs() {
            assert!(own::motif(d.id).is_some(), "{}", d.name);
            assert!(own::font(d.id).and_then(crate::fonts::canonical).is_some(), "{}: Schrift", d.name);
            let pal = palette(d.palette).unwrap();
            assert_eq!(pal.name, d.name);
            let bg = d.bg_color(pal);
            for (i, l) in d.levels.iter().enumerate() {
                for b in 0..d.cycle as usize {
                    let r = if i == 0 { d.rainbow.then_some(ROOT) } else { d.shift(b) };
                    let ground = l.fill.resolve(pal, r, d.cycle).unwrap_or(bg);
                    let text = l.text.resolve(pal, r, d.cycle).unwrap();
                    assert!((lum(ground) - lum(text)).abs() > 0.28, "{} Ebene {i} Ast {b}: {ground:?} {text:?}", d.name);
                }
            }
        }
        assert!(own::motif(88).is_none() && own::motif(1000).is_none() && own::motif(1101).is_none());
    }

    /// Die Designs für Projektmanagement sind für Ausdruck und Beamer gedacht: Schrift hat auf
    /// jeder Ebene mindestens das Kontrastverhältnis 4,5 : 1.
    #[test]
    fn project_designs_have_strong_contrast() {
        let bright = |c: Color32| 0.2126 * to_lin(c.r()) + 0.7152 * to_lin(c.g()) + 0.0722 * to_lin(c.b());
        let mut seen = 0;
        for d in own::designs().filter(|d| own::group(d.id) == Some("Projektmanagement")) {
            seen += 1;
            let pal = palette(d.palette).unwrap();
            for (i, l) in d.levels.iter().enumerate() {
                for b in 0..d.cycle as usize {
                    let r = if i == 0 { d.rainbow.then_some(ROOT) } else { d.shift(b) };
                    let ground = bright(l.fill.resolve(pal, r, d.cycle).unwrap_or(d.bg_color(pal)));
                    let text = bright(l.text.resolve(pal, r, d.cycle).unwrap());
                    let ratio = (ground.max(text) + 0.05) / (ground.min(text) + 0.05);
                    assert!(ratio >= 4.5, "{} Ebene {i} Ast {b}: {ratio:.2}", d.name);
                }
            }
        }
        assert_eq!(seen, 10);
    }

    /// Aufhellen/Abdunkeln ergibt die Werte, die EdrawMind selbst in die Vorlagen schreibt.
    #[test]
    fn tint_and_shade_like_edrawmind() {
        let pal = Pal { id: 0, name: "", en: "", acc: [0x3598db, 0x1bbc9c, 0x989898, 0, 0, 0, 0, 0, 0, 0] };
        let hex = |p: P| crate::theme::to_hex(p.resolve(&pal, None, 10).unwrap());
        assert_eq!(hex(P::t(2, 6, 0)), "#454545");
        assert_eq!(hex(P::t(2, 3, 0)), "#303030");
        assert_eq!(hex(P::t(2, 10, 0)), "#595959");
        assert_eq!(hex(P::t(3, 0, 25)), "#2d85c1");
        assert_eq!(hex(P::t(4, 20, 0)), "#7eccb6");
        assert_eq!(hex(P::t(5, 80, 0)), "#efefef");
    }

    #[test]
    fn rainbow_cycles_accents() {
        let d = design_named("Standard").unwrap();
        let pal = palette(d.palette).unwrap();
        let c: Vec<String> = (0..6).map(|i| crate::theme::to_hex(d.branch_color(pal, d.shift(i)).unwrap())).collect();
        // Hauptäste: Akzent 2, 3, 4 … – nach fünf Farben wieder von vorn
        assert_eq!(c[0], "#825cf5");
        assert_eq!(c[1], "#5064ff");
        assert_eq!(c[2], "#00ac50");
        assert_eq!(c[5], c[0]);
        // Modern: die Hauptäste füllen mit Akzent 1, im Regenbogen aber Akzent 2, 3, 4
        // (rot, gelb, grün wie im Vorschaubild von EdrawMind)
        let d = design_named("Modern").unwrap();
        let pal = palette(d.palette).unwrap();
        let c: Vec<String> = (0..3).map(|i| crate::theme::to_hex(d.levels[1].fill.resolve(pal, d.shift(i), d.cycle).unwrap())).collect();
        assert_eq!(c, ["#f83d2e", "#f7b426", "#26b14c"]);
    }
}
