//! Markierungen der Nachverfolgung am Punkt, wie in Word: Eingefügtes unterstrichen, Gelöschtes
//! durchgestrichen, beides in der Farbe des Verfassers, Verschobenes grün und doppelt
//! unterstrichen. Links am Punkt steht ein Änderungsstrich, vereinfacht nur er.

use super::*;
use mindfrei_core::track::{Kind, Markup, Merged, Origin};

/// Änderungsstrich am Punkt: Ein Klick schaltet zwischen einfachem und allem Markup um.
pub const CHANGE_MARK: &str = "change-mark";

/// Farben der Verfasser; weiße Schrift ist auf allen zu lesen.
const AUTHORS: [u32; 8] = [0x1E6FD9, 0xA4373A, 0x2E7D4F, 0x8A3D9B, 0xA85A00, 0x0B7285, 0x5C5FC4, 0xB0306A];
const MOVED: Color32 = Color32::from_rgb(0x1E, 0x86, 0x3A);
const SIMPLE: Color32 = Color32::from_rgb(0xD1, 0x34, 0x38);
/// Abstand und Dicke des Änderungsstrichs
const BAR_GAP: f32 = 8.0;
const BAR_W: f32 = 2.5;

/// Farbe eines Verfassers: Namensbild, Linie zum Kommentar und seine Änderungen.
pub fn author_color(name: &str) -> Color32 {
    let sum = name.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)));
    let c = AUTHORS[(sum ^ (sum >> 13)) as usize % AUTHORS.len()];
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

/// Text, den die Ansicht zeigt: mit allen Markierungen stehen alter und neuer Text nebeneinander.
pub fn marked_text(map: &Map, id: NodeId) -> Option<String> {
    map.nodes[id].merged_text().filter(|_| !map.marked_deleted(id)).map(|m| m.text)
}

/// Wie ein Stück Text aussieht.
#[derive(Clone, Copy, PartialEq)]
enum Ink {
    Plain,
    New(Color32),
    Old(Color32),
    Moved,
}

/// Markierungen eines Punkts.
pub(super) struct Marks {
    whole: Ink,
    /// Herkunft jedes Stücks bei geändertem Text
    text: Option<(Merged, Color32)>,
    simple: bool,
}

impl Marks {
    pub(super) fn of(map: &Map, id: NodeId, markup: Markup) -> Option<Marks> {
        let n = &map.nodes[id];
        if matches!(markup, Markup::None | Markup::Original) {
            return None;
        }
        if markup == Markup::Simple {
            return (!n.changes.is_empty()).then_some(Marks { whole: Ink::Plain, text: None, simple: true });
        }
        let by = |id: NodeId, kind: Kind| map.nodes[id].changes.iter().find(|c| c.kind == kind).map(|c| author_color(&c.author));
        let gone = std::iter::successors(Some(id), |&i| map.nodes[i].parent).find_map(|i| by(i, Kind::Delete));
        if gone.is_none() && n.changes.is_empty() {
            return None;
        }
        let whole = match (gone, by(id, Kind::Insert)) {
            (Some(c), _) => Ink::Old(c),
            (_, Some(c)) => Ink::New(c),
            _ if n.has_change(Kind::Move) => Ink::Moved,
            _ => Ink::Plain,
        };
        let text = if gone.is_some() { None } else { n.merged_text().zip(by(id, Kind::Text)) };
        Some(Marks { whole, text, simple: false })
    }

    fn ink(&self, o: Origin) -> Ink {
        match (o, &self.text) {
            (Origin::Old, Some((_, c))) => Ink::Old(*c),
            (Origin::New, Some((_, c))) => Ink::New(*c),
            _ => self.whole,
        }
    }

    /// Stücke der Zeile `i`: wo sie im Text der Zeile enden und wie sie aussehen.
    fn pieces(&self, lines: &[String], i: usize) -> Vec<(usize, Ink)> {
        let line = &lines[i];
        let Some((m, _)) = &self.text else { return vec![(line.len(), self.whole)] };
        // die Zeilen stehen der Reihe nach im Text, am Umbruch fehlt Leerraum, vor der ersten kann
        // die Nummer des Punkts stehen; passt etwas nicht, ist es ein anderer (getippter) Text
        let plain = || vec![(line.len(), self.whole)];
        let mut at = 0;
        let mut out: Vec<(usize, Ink)> = Vec::new();
        for (k, l) in lines.iter().enumerate().take(i + 1) {
            let mut skip = 0;
            if k == 0 && !m.text.trim_start().starts_with(l.trim()) {
                match l.find("  ") {
                    Some(p) if m.text.trim_start().starts_with(l[p..].trim()) => skip = p + 2,
                    _ => return plain(),
                }
            }
            for (p, ch) in l.char_indices() {
                let ink = if p < skip {
                    self.whole
                } else {
                    if !ch.is_whitespace() {
                        at += m.text[at..].len() - m.text[at..].trim_start().len();
                    }
                    let here = m.text[at..].chars().next();
                    let origin = m.origin(at);
                    if here == Some(ch) {
                        at += ch.len_utf8();
                    } else if !ch.is_whitespace() {
                        return plain();
                    }
                    self.ink(origin)
                };
                if k == i {
                    match out.last_mut() {
                        Some(o) if o.1 == ink => o.0 = p + ch.len_utf8(),
                        _ => out.push((p + ch.len_utf8(), ink)),
                    }
                }
            }
        }
        out
    }
}

/// Text eines Punkts in einer Zeile mit seinen Markierungen, für die Gliederung; `None` ohne
/// Markierung. `ground`: Farbe der Fläche dahinter.
pub fn marked_job(map: &Map, id: NodeId, markup: Markup, font: egui::FontId, color: Color32, ground: Color32) -> Option<egui::text::LayoutJob> {
    use egui::text::{LayoutJob, TextFormat};
    let m = Marks::of(map, id, markup)?;
    let hand = Hand { size: 0.0, bold: false, italic: false, color, ground };
    let mut job = LayoutJob::default();
    let mut add = |s: &str, ink: Ink| {
        let c = hand.of(ink);
        let line = egui::Stroke::new(1.0, c);
        let mut f = TextFormat { font_id: font.clone(), color: c, ..Default::default() };
        match ink {
            Ink::Plain => {}
            Ink::New(_) | Ink::Moved => f.underline = line,
            Ink::Old(_) => f.strikethrough = line,
        }
        job.append(&s.replace('\n', " "), 0.0, f);
    };
    match &m.text {
        Some((t, _)) => {
            let mut at = 0;
            for (o, len) in &t.parts {
                add(&t.text[at..at + len], m.ink(*o));
                at += len;
            }
        }
        None => add(&map.nodes[id].text, m.whole),
    }
    Some(job)
}

/// Farbe des Änderungsstrichs am Punkt; `None` ohne Änderung.
pub fn bar_color(map: &Map, id: NodeId, markup: Markup, muted: Color32) -> Option<Color32> {
    Marks::of(map, id, markup).map(|m| if m.simple { SIMPLE } else { muted })
}

/// Schrift eines Punkts, für [`Scene::marked_line`].
pub(super) struct Hand {
    pub size: f32,
    pub bold: bool,
    pub italic: bool,
    pub color: Color32,
    /// Fläche dahinter: Die Farbe des Verfassers bleibt darauf lesbar
    pub ground: Color32,
}

impl Hand {
    fn of(&self, ink: Ink) -> Color32 {
        match ink {
            Ink::Plain => self.color,
            Ink::New(c) | Ink::Old(c) => self.on_ground(c),
            Ink::Moved => self.on_ground(MOVED),
        }
    }

    fn on_ground(&self, c: Color32) -> Color32 {
        (0..=10).map(|i| mix(c, self.color, i as f32 / 10.0)).find(|&x| mindfrei_core::edraw::mode::contrast(x, self.ground) >= 3.0).unwrap_or(self.color)
    }
}

impl Scene<'_> {
    pub(super) fn marks(&self, id: NodeId) -> Option<Marks> {
        Marks::of(self.map, id, self.show.markup?)
    }

    /// Zeile `i` mit ihren Markierungen, linke obere Ecke bei `at`.
    pub(super) fn marked_line(&self, pen: &mut dyn Pen, m: &Marks, lines: &[String], i: usize, at: Pos2, hand: &Hand) {
        let (z, line) = (self.z, &lines[i]);
        let x = |end: usize| at.x + (self.text_w)(&line[..end], hand.size, hand.bold) * z;
        let thick = (hand.size * z / 14.0).max(0.8);
        let mut from = 0;
        for (end, ink) in m.pieces(lines, i) {
            let part = &line[from..end];
            let color = hand.of(ink);
            let word = part.trim_start();
            let start = x(from + part.len() - word.len());
            if !word.trim().is_empty() {
                let pos = pos2(start, at.y);
                if hand.italic {
                    pen.text_italic(pos, Align2::LEFT_TOP, word.trim_end(), hand.size * z, hand.bold, color);
                } else {
                    pen.text(pos, Align2::LEFT_TOP, word.trim_end(), hand.size * z, hand.bold, color);
                }
            }
            let mut rule = |f: f32| pen.polyline(&[pos2(x(from), at.y + hand.size * z * f), pos2(x(end), at.y + hand.size * z * f)], thick, color, false);
            match ink {
                Ink::Plain => {}
                Ink::New(_) => rule(1.14),
                Ink::Old(_) => rule(0.62),
                Ink::Moved => {
                    rule(1.12);
                    rule(1.27);
                }
            }
            from = end;
        }
    }

    /// Änderungsstrich links am Punkt; Gelöschtes ohne Text ist quer durchgestrichen.
    pub(super) fn change_bar(&self, pen: &mut dyn Pen, m: &Marks, p: &Placed, r: Rect) {
        let z = self.z;
        let n = &self.map.nodes[p.id];
        if let (Ink::Old(c), true) = (m.whole, n.image.is_some() || n.table.is_some() || n.formula.is_some()) {
            pen.polyline(&[r.left_bottom(), r.right_top()], 2.0 * z.sqrt(), c, false);
        }
        let color = if m.simple { SIMPLE } else { self.theme.muted };
        let x = r.left() - BAR_GAP * z;
        pen.polyline(&[pos2(x, r.top()), pos2(x, r.bottom())], (BAR_W * z).max(1.2), color, false);
        if self.ui {
            let hit = Rect::from_min_max(pos2(x - 5.0 * z, r.top()), pos2(x + 4.0 * z, r.bottom()));
            ICON_HITS.with(|h| h.borrow_mut().push((hit, p.id, CHANGE_MARK.to_string())));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mindfrei_core::track::merged;

    fn inks(old: &str, new: &str, lines: &[&str], i: usize) -> Vec<(usize, char)> {
        let c = Color32::RED;
        let m = Marks { whole: Ink::Plain, text: Some((merged(old, new), c)), simple: false };
        let lines: Vec<String> = lines.iter().map(|s| s.to_string()).collect();
        m.pieces(&lines, i).into_iter().map(|(e, k)| (e, match k { Ink::Plain => '=', Ink::New(_) => '+', Ink::Old(_) => '-', Ink::Moved => '~' })).collect()
    }

    #[test]
    fn wrapped_and_numbered_lines_find_their_pieces() {
        assert_eq!(inks("das alte Haus", "das neue Haus", &["das alteneue", "Haus"], 0), [(4, '='), (8, '-'), (12, '+')]);
        assert_eq!(inks("das alte Haus", "das neue Haus", &["das alteneue", "Haus"], 1), [(4, '=')]);
        assert_eq!(inks("eins zwei drei", "eins vier fünf drei", &["eins zwei", "vier fünf drei"], 1).len(), 2, "am Umbruch mitten in der Änderung");
        assert_eq!(inks("alt", "neu", &["1.2  altneu"], 0), [(5, '='), (8, '-'), (11, '+')]);
        // gerade getippter Text ist weder alt noch neu
        assert_eq!(inks("alt", "neu", &["neues Wort"], 0), [(10, '=')]);
    }
}
