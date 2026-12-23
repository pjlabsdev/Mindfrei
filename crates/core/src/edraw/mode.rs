//! Heller und dunkler Modus jeder Designvorlage. Jedes Design ist für Hell oder für Dunkel
//! gezeichnet; die Gegenfassung entsteht hier einmal aus ihm, statt sie für jede Vorlage von Hand
//! zu pflegen – neue Designs und jedes Farbschema haben sie damit von selbst.
//!
//! Umgerechnet wird nach Aufgabe der Farbe (Hintergrund, Fläche, Linie, Schrift) und im
//! Farbraum OKLab, damit der Farbton bleibt und nur die Helligkeit wechselt. Kräftige Flächen
//! behalten ihre Farbe, blasse und fast schwarze tauschen hell gegen dunkel.

use super::{palette, D, L, P, Pal, ROOT};
use crate::theme::Theme;
use ecolor::Color32;
use std::collections::HashMap;
use std::sync::{LazyLock, RwLock};

/// Aufgabe einer umgerechneten Farbe und Ziel (`dark` = für dunkles Papier).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// unverändert
    Keep,
    Fill { dark: bool },
    Line { dark: bool },
    Text { dark: bool },
}

impl Tone {
    pub fn apply(self, c: Color32) -> Color32 {
        let [r, g, b, alpha] = c.to_srgba_unmultiplied();
        let k = Lab::of(Color32::from_rgb(r, g, b));
        let chroma = k.chroma();
        let new = match self {
            Tone::Keep => return c,
            Tone::Fill { dark: true } => k.with(0.30 + 0.9 * (1.0 - k.l), (chroma * 1.3).min(0.06)),
            Tone::Fill { dark: false } => k.with((1.2 - k.l).min(0.995), (chroma * 0.6).min(0.05)),
            Tone::Line { dark } if chroma > COLORED => k.with(if dark { k.l.max(0.62 + 0.15 * k.l) } else { k.l.min(0.42 + 0.2 * k.l) }, chroma),
            Tone::Line { dark } => k.with(turned(k.l, dark), chroma),
            Tone::Text { dark } => k.with(turned(k.l, dark), chroma * 0.6),
        };
        let [r, g, b, _] = new.color().to_array();
        Color32::from_rgba_unmultiplied(r, g, b, alpha)
    }
}

/// Ab dieser Buntheit gilt eine Farbe als bunt, darunter als Grau.
const COLORED: f32 = 0.06;

/// Umgekehrte Helligkeit für Schrift und graue Linien: Schwarz wird fast weiß und umgekehrt.
fn turned(l: f32, dark: bool) -> f32 {
    let rest = (1.0 - l).max(0.0);
    if dark { 0.26 + 0.69 * rest.powf(0.6) } else { 0.25 + 0.72 * rest.powf(0.76) }
}

/// Farbe in OKLab.
#[derive(Clone, Copy)]
struct Lab {
    l: f32,
    a: f32,
    b: f32,
}

impl Lab {
    fn of(c: Color32) -> Lab {
        let [r, g, b] = [c.r(), c.g(), c.b()].map(super::to_lin);
        let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
        let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
        let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
        Lab { l: 0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s, a: 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s, b: 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s }
    }

    fn chroma(self) -> f32 {
        self.a.hypot(self.b)
    }

    /// Gleicher Farbton mit anderer Helligkeit und Buntheit.
    fn with(self, l: f32, chroma: f32) -> Lab {
        let k = chroma / self.chroma().max(1e-6);
        Lab { l: l.clamp(0.0, 1.0), a: self.a * k, b: self.b * k }
    }

    fn linear(self) -> [f32; 3] {
        let l = (self.l + 0.396_337_78 * self.a + 0.215_803_76 * self.b).powi(3);
        let m = (self.l - 0.105_561_346 * self.a - 0.063_854_17 * self.b).powi(3);
        let s = (self.l - 0.089_484_18 * self.a - 1.291_485_5 * self.b).powi(3);
        [4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s, -1.268_438 * l + 2.609_757_4 * m - 0.341_319_4 * s, -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s]
    }

    /// Als Bildschirmfarbe; was zu bunt dafür ist, wird blasser statt im Ton verschoben.
    fn color(self) -> Color32 {
        let mut c = self;
        for _ in 0..24 {
            if c.linear().iter().all(|v| (-0.002..=1.002).contains(v)) {
                break;
            }
            (c.a, c.b) = (c.a * 0.9, c.b * 0.9);
        }
        let [r, g, b] = c.linear().map(super::to_srgb);
        Color32::from_rgb(r, g, b)
    }
}

/// Kontrast zweier Farben nach WCAG (1 bis 21).
pub fn contrast(a: Color32, b: Color32) -> f32 {
    let y = |c: Color32| 0.2126 * super::to_lin(c.r()) + 0.7152 * super::to_lin(c.g()) + 0.0722 * super::to_lin(c.b()) + 0.05;
    let (a, b) = (y(a), y(b));
    a.max(b) / a.min(b)
}

/// Hintergrund für den anderen Modus: ruhiges Dunkel oder fast weißes Papier mit einem Hauch der Farbe.
pub fn ground(bg: Color32, dark: bool) -> Color32 {
    let k = Lab::of(bg);
    if dark { k.with(0.245, (k.chroma() * 1.2).min(0.035)) } else { k.with(0.965, (k.chroma() * 0.25).min(0.02)) }.color()
}

/// Farbe eines Hintergrundbilds, umgerechnet vom Hintergrund `from` auf `to`: Der Abstand zum
/// Hintergrund bleibt, was dunkler war, wird heller und umgekehrt.
pub fn backdrop(c: Color32, from: Color32, to: Color32) -> Color32 {
    let [r, g, b, alpha] = c.to_srgba_unmultiplied();
    let (c, f, t) = (Lab::of(Color32::from_rgb(r, g, b)), Lab::of(from), Lab::of(to));
    let k = 0.75;
    let [r, g, b, _] = Lab { l: (t.l - (c.l - f.l) * k).clamp(0.0, 1.0), a: t.a + (c.a - f.a) * k, b: t.b + (c.b - f.b) * k }.color().to_array();
    Color32::from_rgba_unmultiplied(r, g, b, alpha)
}

/// Zweite Farbe eines Verlaufs: bleibt, wenn sie zum Papier passt, sonst die Gegenfarbe.
pub fn end_color(c: Color32, dark: bool) -> Color32 {
    if (super::lum(c) < 0.45) == dark { c } else { ground(c, dark) }
}

const LIGHT_INK: P = P::fixed(0xfff4_f5f7);
const DARK_INK: P = P::fixed(0xff17_181c);

/// Bleibt eine Fläche dieser Farben auf dem neuen Hintergrund, wie sie ist? Kräftige und mittlere
/// Töne ja; blasse und fast schwarze würden blenden oder verschwinden.
fn stays(fills: &[Color32], bg: Color32) -> bool {
    let n = fills.len().max(1) as f32;
    let labs = || fills.iter().map(|&c| Lab::of(c));
    let (l, chroma) = (labs().map(|k| k.l).sum::<f32>() / n, labs().map(Lab::chroma).sum::<f32>() / n);
    // auf hellem Papier darf auch ein Pastellton bleiben, auf dunklem würde er blenden
    let pale = if Lab::of(bg).l > 0.5 { 0.96 } else { 0.93 };
    if chroma > COLORED { (0.38..pale).contains(&l) } else { (0.42..0.75).contains(&l) }
}

fn solid(c: Color32) -> P {
    P::fixed(u32::from_be_bytes([255, c.r(), c.g(), c.b()]))
}

fn level(d: &D, pal: &Pal, l: &L, root: bool, bg: Color32, new_bg: Color32, dark: bool) -> L {
    let shifts: Vec<Option<usize>> = match (d.rainbow, root) {
        (false, _) => vec![None],
        (true, true) => vec![Some(ROOT)],
        (true, false) => (0..d.cycle.max(1) as usize).map(Some).collect(),
    };
    let all = |p: P| -> Vec<Color32> { shifts.iter().filter_map(|&s| p.resolve(pal, s, d.cycle)).collect() };
    let mut out = *l;
    let fills = all(l.fill);
    let keep = !fills.is_empty() && stays(&fills, new_bg);
    if !keep {
        out.fill = l.fill.toned(Tone::Fill { dark });
        out.fill2 = l.fill2.toned(Tone::Fill { dark });
        out.text = l.text.toned(Tone::Text { dark });
    }
    if !fills.is_empty() && fills.iter().all(|&f| contrast(f, bg) < 1.02) {
        // Fläche in der Farbe des Hintergrunds: bleibt unsichtbar
        out.fill = solid(new_bg);
    }
    out.line = l.line.toned(Tone::Line { dark });
    if l.text.is_none() {
        return out;
    }
    // Schrift muss lesbar bleiben – mindestens so gut wie im Original, höchstens 4,5 : 1 verlangt
    let worst = |lk: &L, text: P, bg: Color32| {
        let mut low = f32::MAX;
        for &s in &shifts {
            let Some(t) = text.resolve(pal, s, d.cycle) else { continue };
            for f in [lk.fill, lk.fill2] {
                let f = f.resolve(pal, s, d.cycle);
                // Handzeichnung: aufgehellte Grundfläche unter den Strichen
                let under = f.filter(|_| lk.hand).map(|f| crate::theme::blend(f, bg, 0.35));
                for g in [f.or((lk.fill.is_none()).then_some(bg)), under].into_iter().flatten() {
                    low = low.min(contrast(t, g));
                }
            }
        }
        low
    };
    if worst(&out, out.text, new_bg) < worst(l, l.text, bg).min(4.5) * 0.98 {
        for ink in [LIGHT_INK, DARK_INK] {
            if worst(&out, ink, new_bg) > worst(&out, out.text, new_bg) {
                out.text = ink;
            }
        }
    }
    out
}

fn turn(d: &D, pal: &Pal, dark: bool) -> D {
    let bg = d.bg_color(pal);
    let new_bg = ground(bg, dark);
    let lv = |l: &L, root: bool| level(d, pal, l, root, bg, new_bg, dark);
    let line = Tone::Line { dark };
    let mut out = d.clone();
    out.bg = solid(new_bg);
    out.levels = std::array::from_fn(|i| lv(&d.levels[i], i == 0));
    for e in &mut out.edges {
        e.col = e.col.toned(line);
    }
    (out.sum_topic, out.callout) = (lv(&d.sum_topic, false), lv(&d.callout, false));
    for x in [&mut out.boundary, &mut out.sum_line, &mut out.relation] {
        // die Fläche einer Umrandung liegt durchscheinend auf dem Hintergrund
        (x.fill, x.line) = (x.fill.toned(line), x.line.toned(line));
    }
    out
}

/// Das Design im Farbschema `pal` für helles oder dunkles Papier; passt es schon, bleibt es, wie es ist.
pub fn design_in(d: &'static D, pal: &'static Pal, dark: bool) -> &'static D {
    /// Fassungen nach Design und Farbschema. Beide sind feste Listen, deshalb wächst der
    /// Speicher nicht beliebig und die Einträge dürfen für immer bleiben.
    static MADE: LazyLock<RwLock<HashMap<(u16, u16), &'static D>>> = LazyLock::new(Default::default);
    if native_dark(d, pal) == dark {
        return d;
    }
    let key = (d.id, pal.id);
    if let Some(v) = MADE.read().ok().and_then(|m| m.get(&key).copied()) {
        return v;
    }
    let made: &'static D = Box::leak(Box::new(turn(d, pal, dark)));
    match MADE.write() {
        Ok(mut m) => m.entry(key).or_insert(made),
        Err(_) => made,
    }
}

/// Ist das Design von Haus aus dunkel?
pub fn native_dark(d: &D, pal: &Pal) -> bool {
    super::lum(d.bg_color(pal)) < 0.45
}

/// Design einer Gestaltung mit ihrem Farbschema.
pub fn of_style(st: &crate::model::MapStyle) -> Option<(&'static D, &'static Pal)> {
    let d = super::design(st.design?)?;
    let pal = st.palette.and_then(palette).or_else(|| palette(d.palette))?;
    Some((d, pal))
}

/// Farbthema ohne Designvorlage für helles oder dunkles Papier.
pub fn theme_in(t: &Theme, dark: bool) -> Theme {
    if t.dark == dark {
        return t.clone();
    }
    let bg = ground(t.background, dark);
    let (text, line, fill) = (Tone::Text { dark }, Tone::Line { dark }, Tone::Fill { dark });
    let (root, root_text) = if stays(&[t.root_fill], bg) { (t.root_fill, t.root_text) } else { (fill.apply(t.root_fill), text.apply(t.root_text)) };
    crate::theme::derive(t.name, dark, bg, root, root_text, text.apply(t.text), t.branches.iter().map(|&c| line.apply(c)).collect())
}

#[cfg(test)]
mod tests;
