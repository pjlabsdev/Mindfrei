//! Tabelle im Punkt: Maße (Spalten, Zeilen, Umbruch) und Zeichnen mit Vorlage und Rahmen.

use super::*;
use mindfrei_core::table::{fmt_of, Edge, HAlign, Line, LineKind, Look, Rgb, TableFmt, VAlign};

/// Schriftgröße in Tabellenzellen ohne eigene Größe
pub const TABLE_FS: f32 = mindfrei_core::table::CELL_SIZE;
/// Mindesthöhe einer Zeile ohne eigene Höhe
const ROW_MIN: f32 = 21.0;
/// Mindestbreite einer Spalte
const COL_MIN: f32 = 28.0;
/// ab dieser Breite bricht der Text einer automatisch breiten Spalte um
const AUTO_MAX: f32 = 320.0;
const LINE: f32 = 1.3;

/// Maße einer Tabelle bei 100 %: Spalten- und Zeilenlinien ab der linken oberen Ecke.
#[derive(Clone, Debug)]
pub struct TableGrid {
    pub xs: Vec<f32>,
    pub ys: Vec<f32>,
    /// umbrochener Text je Zelle (Zeile für Zeile)
    lines: Vec<Vec<Vec<String>>>,
    pub fmt: TableFmt,
}

/// Umbruch in einer Zelle: an Wortgrenzen, zu lange Wörter an der Zellbreite.
fn wrap_cell(text: &str, max: f32, width: &dyn Fn(&str) -> f32) -> Vec<String> {
    let mut out = Vec::new();
    for l in wrap_text(text, max, width) {
        if width(&l) <= max + 0.5 {
            out.push(l);
            continue;
        }
        let mut cur = String::new();
        for ch in l.chars() {
            cur.push(ch);
            if cur.chars().count() > 1 && width(&cur) > max {
                cur.pop();
                out.push(std::mem::replace(&mut cur, ch.to_string()));
            }
        }
        out.push(cur);
    }
    out
}

/// Summenfolge: Linien aus Breiten bzw. Höhen.
fn sums(v: &[f32]) -> Vec<f32> {
    std::iter::once(0.0)
        .chain(v.iter().scan(0.0, |a, x| {
            *a += x;
            Some(*a)
        }))
        .collect()
}

impl TableGrid {
    pub fn of(map: &Map, id: NodeId, text_w: &dyn Fn(&str, f32, bool) -> f32) -> Option<TableGrid> {
        let n = &map.nodes[id];
        let t = n.table.as_ref()?;
        let (rows, cols) = (t.len(), t.first().map(Vec::len).unwrap_or(0));
        if cols == 0 {
            return None;
        }
        let fmt = fmt_of(n);
        let (px, py) = fmt.padding();
        let cells: Vec<Vec<Option<(usize, usize, Look)>>> = (0..rows).map(|r| (0..cols).map(|c| fmt.span(r, c).map(|(rs, cs)| (rs.min(rows - r), cs.min(cols - c), fmt.look(r, c, rows, cols)))).collect()).collect();
        let size = |l: &Look| l.size.unwrap_or(TABLE_FS);
        // gewünschte Breite jeder Zelle
        let mut w = vec![COL_MIN; cols];
        let mut wide = Vec::new();
        for (r, row) in t.iter().enumerate() {
            for (c, text) in row.iter().enumerate().take(cols) {
                let Some((_, cs, l)) = &cells[r][c] else { continue };
                let need = if l.turn != 0 { text.split('\n').count() as f32 * size(l) * LINE } else { text.split('\n').map(|x| text_w(x, size(l), l.bold)).fold(0.0, f32::max) } + 2.0 * px;
                if *cs == 1 {
                    w[c] = w[c].max(need.min(AUTO_MAX));
                } else {
                    wide.push((c, *cs, need.min(AUTO_MAX * *cs as f32)));
                }
            }
        }
        for (c, x) in w.iter_mut().enumerate() {
            *x = fmt.width(c).unwrap_or(*x);
        }
        // verbundene Zellen über mehrere Spalten: fehlende Breite auf die automatischen verteilen
        for (c, n, need) in wide {
            let have: f32 = w[c..c + n].iter().sum();
            let free: Vec<usize> = (c..c + n).filter(|i| fmt.width(*i).is_none()).collect();
            if need > have && !free.is_empty() {
                for i in &free {
                    w[*i] += (need - have) / free.len() as f32;
                }
            }
        }
        let xs = sums(&w);
        // Umbruch und Zeilenhöhen
        let mut h: Vec<f32> = (0..rows).map(|r| fmt.height(r).unwrap_or(if fmt.margins.is_some() { 12.0 } else { ROW_MIN })).collect();
        let mut tall = Vec::new();
        let mut lines = vec![vec![Vec::new(); cols]; rows];
        for (r, row) in t.iter().enumerate() {
            for (c, text) in row.iter().enumerate().take(cols) {
                let Some((rs, cs, l)) = &cells[r][c] else { continue };
                let inner = xs[c + cs] - xs[c] - 2.0 * px;
                let measure = |s: &str| text_w(s, size(l), l.bold);
                let (ls, need) = if l.turn != 0 {
                    let ls: Vec<String> = text.split('\n').map(String::from).collect();
                    let long = ls.iter().map(|x| measure(x)).fold(0.0, f32::max);
                    (ls, long + 2.0 * px)
                } else {
                    let ls = wrap_cell(text, inner.max(4.0) + 0.5, &measure);
                    let h = ls.len() as f32 * size(l) * LINE;
                    (ls, h + 2.0 * py)
                };
                lines[r][c] = ls;
                if *rs == 1 {
                    h[r] = h[r].max(need);
                } else {
                    tall.push((r, *rs, need));
                }
            }
        }
        for (r, n, need) in tall {
            let have: f32 = h[r..r + n].iter().sum();
            h[r + n - 1] += (need - have).max(0.0);
        }
        Some(TableGrid { xs, ys: sums(&h), lines, fmt })
    }

    pub fn rows(&self) -> usize {
        self.ys.len() - 1
    }
    pub fn cols(&self) -> usize {
        self.xs.len() - 1
    }
    pub fn size(&self) -> (f32, f32) {
        (self.xs[self.cols()], self.ys[self.rows()])
    }
    /// Fläche der (verbundenen) Zelle ab der Tabellenecke `o` beim Zoom `z`.
    pub fn cell_rect(&self, o: Pos2, z: f32, r: usize, c: usize) -> Rect {
        let (r, c) = self.fmt.anchor(r, c);
        let (rs, cs) = self.fmt.span(r, c).unwrap_or((1, 1));
        self.area_rect(o, z, (r, c, r + rs - 1, c + cs - 1))
    }
    /// Fläche eines Bereichs (oben, links, unten, rechts; einschließlich).
    pub fn area_rect(&self, o: Pos2, z: f32, a: (usize, usize, usize, usize)) -> Rect {
        let (x1, y1) = (self.xs[(a.3 + 1).min(self.cols())], self.ys[(a.2 + 1).min(self.rows())]);
        Rect::from_min_max(o + vec2(self.xs[a.1.min(self.cols())], self.ys[a.0.min(self.rows())]) * z, o + vec2(x1, y1) * z)
    }
}

/// Eine gezeichnete Tabelle auf der Arbeitsfläche: für Klicks, Auswahl und Schreiben in Zellen.
#[derive(Clone, Debug)]
pub struct TableHit {
    pub id: NodeId,
    pub origin: Pos2,
    pub z: f32,
    pub grid: TableGrid,
    /// Schriftfarbe des Punkts und Grundfarbe der Zellen ohne eigene Füllung
    pub text: Color32,
    pub ground: Color32,
}

impl TableHit {
    pub fn rect(&self) -> Rect {
        let (w, h) = self.grid.size();
        Rect::from_min_size(self.origin, vec2(w, h) * self.z)
    }
}

thread_local! {
    pub(super) static TABLE_HITS: std::cell::RefCell<Vec<TableHit>> = const { std::cell::RefCell::new(Vec::new()) };
    /// Zelle, in der gerade geschrieben wird: ihren Text zeichnet das Eingabefeld.
    static OPEN_CELL: std::cell::Cell<Option<(NodeId, usize, usize)>> = const { std::cell::Cell::new(None) };
}

/// Tabellen, die im letzten Bild gezeichnet wurden (die oberste zuletzt).
pub fn table_hits() -> Vec<TableHit> {
    TABLE_HITS.with(|h| h.borrow().clone())
}

/// Trefferflächen der Symbole und Tabellen mit ihrer verschobenen oder vergrößerten Zeichnung mitnehmen.
pub fn move_hits(by: egui::emath::TSTransform) {
    if by == egui::emath::TSTransform::IDENTITY {
        return;
    }
    super::shapes::ICON_HITS.with(|h| h.borrow_mut().iter_mut().for_each(|x| x.0 = by * x.0));
    super::text_hits::shift(by);
    TABLE_HITS.with(|h| {
        for x in h.borrow_mut().iter_mut() {
            (x.origin, x.z) = (by * x.origin, x.z * by.scaling);
        }
    });
}

/// Trefferflächen und offene Zelle eines Fensters, solange ein anderes zeichnet.
#[derive(Default)]
pub struct Hits {
    icons: Vec<(Rect, NodeId, String)>,
    tables: Vec<TableHit>,
    cell: Option<(NodeId, usize, usize)>,
}

/// Tauscht die Trefferflächen gegen die aufbewahrten.
pub fn swap_hits(h: &mut Hits) {
    super::shapes::ICON_HITS.with(|x| std::mem::swap(&mut *x.borrow_mut(), &mut h.icons));
    TABLE_HITS.with(|x| std::mem::swap(&mut *x.borrow_mut(), &mut h.tables));
    h.cell = OPEN_CELL.with(|x| x.replace(h.cell));
}

pub fn open_cell() -> Option<(NodeId, usize, usize)> {
    OPEN_CELL.with(|c| c.get())
}

pub fn set_open_cell(c: Option<(NodeId, usize, usize)>) {
    OPEN_CELL.with(|o| o.set(c));
}

pub fn rgb32(c: Rgb) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// Eine Rahmenlinie von `a` nach `b`.
pub fn table_line(pen: &mut dyn Pen, a: Pos2, b: Pos2, l: &Line, z: f32) {
    let col = parse_hex(&l.color).unwrap_or(Color32::BLACK);
    // Punkt in Pixel der Arbeitsfläche; dünne Linien bleiben beim Verkleinern sichtbar
    let w = (l.width * 4.0 / 3.0 * z).max(0.5);
    let d = b - a;
    let len = d.length();
    if len < 0.1 {
        return;
    }
    let u = d / len;
    let mut dashes = |on: f32, off: f32| {
        // ganze Zahl von Strichen, damit beide Enden gleich aussehen
        let n = ((len + off) / (on + off)).round().clamp(1.0, 400.0);
        let k = len / (n * on + (n - 1.0) * off);
        for i in 0..n as usize {
            let s = i as f32 * (on + off) * k;
            pen.polyline(&[a + u * s, a + u * (s + on * k)], w, col, false);
        }
    };
    match l.kind {
        LineKind::None => {}
        LineKind::Solid => pen.polyline(&[a, b], w, col, false),
        LineKind::Dashed => dashes(5.0 * w.max(1.0), 3.0 * w.max(1.0)),
        LineKind::Dotted => dashes(1.2 * w.max(0.8), 2.0 * w.max(0.8)),
        LineKind::Double => {
            let n = vec2(-u.y, u.x) * w / 3.0;
            let w = (w / 3.0).max(0.4);
            pen.polyline(&[a + n, b + n], w, col, false);
            pen.polyline(&[a - n, b - n], w, col, false);
        }
    }
}

/// Text einer Zelle in ihr Rechteck setzen.
fn cell_text(pen: &mut dyn Pen, cr: Rect, z: f32, lines: &[String], l: &Look, (pad, col): ((f32, f32), Color32), text_w: &dyn Fn(&str, f32, bool) -> f32) {
    let fs = l.size.unwrap_or(TABLE_FS);
    let lh = fs * LINE * z;
    let block = lh * lines.len() as f32;
    if l.turn != 0 {
        // Zeilen laufen senkrecht; bei 90° liegt die erste rechts, bei 270° links
        for (i, s) in lines.iter().enumerate() {
            if s.is_empty() {
                continue;
            }
            let off = -block / 2.0 + (i as f32 + 0.5) * lh;
            let x = cr.center().x + if l.turn == 90 { -off } else { off };
            let half = text_w(s, fs, l.bold) * z / 2.0;
            // „links“ ist der Zeilenanfang: bei 90° oben, bei 270° unten
            let start = if l.turn == 90 { cr.top() + pad.0 * z + half } else { cr.bottom() - pad.0 * z - half };
            let end = if l.turn == 90 { cr.bottom() - pad.0 * z - half } else { cr.top() + pad.0 * z + half };
            let y = match l.h {
                HAlign::Left => start,
                HAlign::Center => cr.center().y,
                HAlign::Right => end,
            };
            pen.text_turned(pos2(x, y), s, fs * z, (l.bold, l.italic), col, l.turn as f32);
        }
        return;
    }
    let top = match l.v {
        VAlign::Top => cr.top() + pad.1 * z,
        VAlign::Middle => cr.center().y - block / 2.0,
        VAlign::Bottom => cr.bottom() - pad.1 * z - block,
    };
    let (x, al) = match l.h {
        HAlign::Left => (cr.left() + pad.0 * z, Align2::LEFT_CENTER),
        HAlign::Center => (cr.center().x, Align2::CENTER_CENTER),
        HAlign::Right => (cr.right() - pad.0 * z, Align2::RIGHT_CENTER),
    };
    for (i, s) in lines.iter().enumerate() {
        if s.is_empty() {
            continue;
        }
        let y = top + (i as f32 + 0.5) * lh;
        if l.italic {
            pen.text_italic(pos2(x, y), al, s, fs * z, l.bold, col);
        } else {
            pen.text(pos2(x, y), al, s, fs * z, l.bold, col);
        }
        if l.underline || l.strike {
            let w = text_w(s, fs, l.bold) * z;
            let x0 = x - w * al.x().to_factor();
            let th = (fs * z / 14.0).max(0.8);
            for (on, dy) in [(l.underline, 0.46), (l.strike, 0.04)] {
                if on {
                    let y = y + fs * z * dy;
                    pen.polyline(&[pos2(x0, y), pos2(x0 + w, y)], th, col, false);
                }
            }
        }
    }
}

/// Farben einer Tabelle ohne Formatvorlage.
pub(super) struct TableInk {
    pub text: Color32,
    pub grid: Color32,
    pub ground: Color32,
}

impl TableGrid {
    /// Meldet die Farben aller beschriebenen Zellen; `under` ist die Farbe unter der Tabelle.
    pub(super) fn saw_cells(&self, id: NodeId, ink: &TableInk, under: Color32) {
        let (rows, cols) = (self.rows(), self.cols());
        for (r, c) in (0..rows).flat_map(|r| (0..cols).map(move |c| (r, c))) {
            if self.fmt.span(r, c).is_none() || self.lines[r][c].iter().all(|l| l.trim().is_empty()) {
                continue;
            }
            let l = self.fmt.look(r, c, rows, cols);
            let ground = l.fill.map_or(under.blend(ink.ground), rgb32);
            super::saw(super::Seen { id, text: l.color.map_or(ink.text, rgb32), ground, pt: l.size.unwrap_or(mindfrei_core::table::CELL_SIZE), bold: l.bold });
        }
    }
}

/// Tabelle ab der Ecke `o` zeichnen.
pub(super) fn paint_table(pen: &mut dyn Pen, g: &TableGrid, o: Pos2, z: f32, ink: &TableInk, id: NodeId, text_w: &dyn Fn(&str, f32, bool) -> f32) {
    let (rows, cols) = (g.rows(), g.cols());
    let fmt = &g.fmt;
    let (w, h) = g.size();
    let tr = Rect::from_min_size(o, vec2(w, h) * z);
    let thin = 0.8 * z.sqrt();
    if !fmt.styled() {
        pen.rect(tr, 3.0 * z, ink.ground, None);
        if fmt.options.header {
            let tint = ink.grid.gamma_multiply(0.25);
            pen.rect(Rect::from_min_size(o, vec2(w, g.ys[1]) * z), 3.0 * z, tint, None);
            // Kopfzellen, die sich über mehrere Zeilen erstrecken, ganz tönen
            for c in (0..cols).filter(|c| fmt.span(0, *c).is_some_and(|s| s.0 > 1)) {
                let mut r = g.cell_rect(o, z, 0, c);
                r.min.y = o.y + g.ys[1] * z;
                pen.rect(r, 0.0, tint, None);
            }
        }
    }
    let open = open_cell();
    let pad = fmt.padding();
    // erst alle Flächen, dann Linien, dann Text: sonst decken Flächen die Linien daneben ab
    let mut looks = Vec::new();
    // gleichfarbige Nachbarn einer Zeile als eine Fläche, sonst scheinen feine Fugen durch
    let mut run: Option<(Rect, Rgb)> = None;
    for r in 0..rows {
        for c in 0..cols {
            if fmt.span(r, c).is_none() {
                continue;
            }
            let l = fmt.look(r, c, rows, cols);
            let cr = g.cell_rect(o, z, r, c);
            match (&mut run, l.fill) {
                (Some((x, a)), Some(b)) if *a == b && x.top() == cr.top() && x.bottom() == cr.bottom() && (x.right() - cr.left()).abs() < 0.01 => x.max.x = cr.right(),
                _ => {
                    if let Some((x, a)) = run.take() {
                        pen.rect(x, 0.0, rgb32(a), None);
                    }
                    run = l.fill.map(|f| (cr, f));
                }
            }
            looks.push((r, c, cr, l));
        }
    }
    if let Some((x, a)) = run {
        pen.rect(x, 0.0, rgb32(a), None);
    }
    let theme = Line { kind: LineKind::Solid, width: 0.75, color: String::new() };
    let mut edge = |a: Pos2, b: Pos2, e: Edge| match e {
        Edge::None => {}
        Edge::Theme => pen.polyline(&[a, b], thin * theme.width / 0.75, ink.grid, false),
        Edge::Line(l) => table_line(pen, a, b, &l, z),
    };
    for (r, c, _, _) in &looks {
        let (rs, cs) = fmt.span(*r, *c).unwrap_or((1, 1));
        // obere und linke Linie jeder Zelle, untere und rechte nur am Rand der Tabelle
        for x in *c..(c + cs).min(cols) {
            let (x0, x1) = (o.x + g.xs[x] * z, o.x + g.xs[x + 1] * z);
            let mut line = |i: usize| edge(pos2(x0, o.y + g.ys[i] * z), pos2(x1, o.y + g.ys[i] * z), fmt.edge_h(i, x, rows, cols));
            line(*r);
            if r + rs >= rows {
                line(rows);
            }
        }
        for y in *r..(r + rs).min(rows) {
            let (y0, y1) = (o.y + g.ys[y] * z, o.y + g.ys[y + 1] * z);
            let mut line = |i: usize| edge(pos2(o.x + g.xs[i] * z, y0), pos2(o.x + g.xs[i] * z, y1), fmt.edge_v(y, i, rows, cols));
            line(*c);
            if c + cs >= cols {
                line(cols);
            }
        }
    }
    for (r, c, cr, l) in &looks {
        if open != Some((id, *r, *c)) {
            cell_text(pen, *cr, z, &g.lines[*r][*c], l, (pad, l.color.map_or(ink.text, rgb32)), text_w);
        }
    }
}

/// Kleine Vorschau einer Tabelle (Schnelltabellen, Formatvorlagen), in `rect` eingepasst.
pub fn table_thumb(p: &egui::Painter, rect: Rect, t: &mindfrei_core::table::Table) {
    let mut m = Map::new("");
    let id = m.root;
    m.nodes[id].table = Some(t.cells.clone());
    mindfrei_core::table::set_fmt(&mut m.nodes[id], t.fmt.clone());
    let tw = |s: &str, size: f32, bold: bool| crate::app::fonts_rt::text_width(p, s, size, bold);
    let Some(g) = TableGrid::of(&m, id, &tw) else { return };
    let (w, h) = g.size();
    let z = (rect.width() / w.max(1.0)).min(rect.height() / h.max(1.0)).min(1.0);
    let ink = TableInk { text: Color32::from_gray(0x24), grid: Color32::from_gray(0x80), ground: Color32::WHITE };
    let p = p.with_clip_rect(rect.expand(1.0).intersect(p.clip_rect()));
    paint_table(&mut EguiPen { painter: &p }, &g, rect.center() - vec2(w, h) * z / 2.0, z, &ink, usize::MAX, &tw);
}
