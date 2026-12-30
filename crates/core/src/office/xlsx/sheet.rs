//! Ein Arbeitsblatt: Zellen, Spaltenbreiten, bedingte Formate, Links und Druckeinstellungen.

use super::*;
use std::collections::BTreeMap;

/// Excel lässt höchstens so viele Zeichen (UTF-16) je Zelle zu; mehr gilt als beschädigte Datei.
const MAX_CELL: usize = 32_767;
/// So viele Links erlaubt Excel je Blatt.
const MAX_LINKS: usize = 65_530;
/// Zeilen eines Arbeitsblatts.
pub(super) const MAX_ROWS: usize = 1_048_576;

pub(super) fn col_name(mut i: usize) -> String {
    let mut s = String::new();
    loop {
        s.insert(0, (b'A' + (i % 26) as u8) as char);
        if i < 26 {
            break;
        }
        i = i / 26 - 1;
    }
    s
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Border {
    #[default]
    None,
    /// feine Linie rundum
    Thin,
    /// feine Linie, links ein kräftiger Strich in dieser Farbe
    Card(Color32),
    /// links, rechts, oben und unten eigene Linien: Art in Excel und Farbe
    Cell([Option<(&'static str, Color32)>; 4]),
}

/// Aussehen einer Zelle.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Style {
    pub bold: bool,
    /// Schriftgröße in Punkt; 0 = 11
    pub size: u8,
    pub color: Option<Color32>,
    pub fill: Option<Color32>,
    pub border: Border,
    /// Zahlenformat; leer = Standard
    pub num: &'static str,
    /// waagrechte Ausrichtung (`left`, `center`, `right`); leer = Standard
    pub align: &'static str,
    /// umbrechen und oben ausrichten
    pub wrap: bool,
    pub indent: u8,
    pub link: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    /// senkrechte Ausrichtung (`top`, `center`, `bottom`); leer = nach `wrap`
    pub valign: &'static str,
    /// Drehung des Texts, wie Excel sie zählt: 90 nach oben, 180 nach unten
    pub turn: u8,
    /// Zahlenformat aus [`Book::format`], ab 1; geht vor `num`
    pub format: usize,
    pub double: bool,
    /// Schrift aus [`Book::font`], ab 1; 0 = Calibri
    pub font: usize,
}

impl Style {
    /// Alles wie in Excel üblich, auch in Konstanten.
    pub const PLAIN: Style = Style { bold: false, size: 0, color: None, fill: None, border: Border::None, num: "", align: "", wrap: false, indent: 0, link: false, italic: false, underline: false, strike: false, valign: "", turn: 0, format: 0, double: false, font: 0 };
}

/// Text für eine Zelle: in XML erlaubt, kurz genug und ohne Zeichenfolgen, die Excel umdeutet.
pub(super) fn cell_text(s: &str) -> String {
    let clean: String = crate::model::clean_text(s).chars().filter(|c| !matches!(c, '\u{fffe}' | '\u{ffff}')).collect();
    let mut out = String::with_capacity(clean.len());
    let mut len = 0;
    for (i, c) in clean.char_indices() {
        len += c.len_utf16();
        if len > MAX_CELL {
            break;
        }
        // „_x0041_“ liest Excel als „A“: den Unterstrich davor selbst so schreiben
        let b = clean.as_bytes();
        if c == '_' && b.get(i + 1) == Some(&b'x') && b.get(i + 6) == Some(&b'_') && b[i + 2..i + 6].iter().all(u8::is_ascii_hexdigit) {
            out.push_str("_x005F_");
        } else {
            out.push(c);
        }
    }
    x(&out)
}

/// Adresse, die Excel sicher als Link annimmt. An einer ungültigen meldet Excel die ganze Datei als
/// beschädigt; solche bleiben deshalb einfacher Text.
pub(crate) fn web_link(l: &str) -> Option<String> {
    let l = l.trim();
    let low = l.to_ascii_lowercase();
    let host = low.strip_prefix("https://").or_else(|| low.strip_prefix("http://")).map(|r| r.split(['/', '?', '#']).next().unwrap_or(""));
    let ok = match host {
        Some(h) => h.starts_with(|c: char| c.is_ascii_alphanumeric()) && h.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':')) && h.matches(':').count() <= 1 && h.split_once(':').is_none_or(|(_, p)| p.parse::<u16>().is_ok()),
        None if low.starts_with("tel:") => low.len() > 4 && low[4..].chars().all(|c| c.is_ascii_digit() || matches!(c, '+' | '-' | '.' | '(' | ')' | ' ')),
        None => low.strip_prefix("mailto:").is_some_and(|m| m.split('@').count() == 2 && !m.starts_with('@') && !m.ends_with('@')),
    };
    if !ok || l.matches('#').count() > 1 {
        return None;
    }
    let mut out = String::new();
    for (i, b) in l.bytes().enumerate() {
        let escaped = b == b'%' && l.as_bytes().get(i + 1..i + 3).is_some_and(|h| h.iter().all(u8::is_ascii_hexdigit));
        if b.is_ascii_graphic() && !matches!(b, b'"' | b'<' | b'>' | b'\\' | b'^' | b'`' | b'{' | b'|' | b'}' | b'[' | b']' | b'%') || escaped {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    (out.len() <= 2000).then_some(out)
}

#[derive(Default)]
pub(super) struct Line {
    cells: BTreeMap<usize, String>,
    height: Option<f32>,
    outline: u8,
}

/// Spalten `from..=to` (ab 0) mit Breite in Zeichen.
pub(super) struct Cols {
    from: usize,
    to: usize,
    width: f32,
    hidden: bool,
}

/// Zeilen zählen ab 1 wie in Excel, Spalten ab 0.
#[derive(Default)]
pub(super) struct Sheet {
    pub(super) lines: BTreeMap<usize, Line>,
    pub(super) cols: Vec<Cols>,
    pub(super) merges: Vec<String>,
    pub(super) formats: String,
    pub(super) rules: usize,
    pub(super) links: Vec<(String, String)>,
    /// Sprünge zu einer anderen Zelle; ohne Blatt im Ziel (`'Name'!A1`) in diesem
    pub(super) jumps: Vec<(String, String)>,
    /// Hinweise, die Excel beim Anklicken einer Zelle zeigt: Zellen je Titel und Text
    pub(super) hints: Vec<((&'static str, &'static str), Vec<String>)>,
    /// letzte Zeile und Spalte der Liste mit Filterknöpfen (sie beginnt in A1)
    pub filter: Option<(usize, usize)>,
    /// so viele Spalten und Zeilen bleiben beim Rollen stehen
    pub freeze: (usize, usize),
    /// erste Spalte rechts der stehenden, die beim Öffnen zu sehen ist
    pub scroll: Option<usize>,
    /// Kopfzeilen (erste, letzte), die auf jeder Druckseite stehen
    pub titles: Option<(usize, usize)>,
    pub grid: bool,
    pub tab: Option<Color32>,
}

impl Sheet {
    fn put(&mut self, r: usize, c: usize, xml: String) {
        self.lines.entry(r).or_default().cells.insert(c, xml);
    }

    pub fn at(r: usize, c: usize) -> String {
        format!("{}{r}", col_name(c))
    }

    pub fn text(&mut self, book: &mut Book, r: usize, c: usize, v: &str, style: &Style) {
        if v.is_empty() {
            return self.blank(book, r, c, style);
        }
        let s = book.style(style);
        self.put(r, c, format!("<c r=\"{}\" s=\"{s}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>", Self::at(r, c), cell_text(v)));
    }

    /// Fetter Titel und darunter blasser Zusatz in einer Zelle.
    pub fn rich(&mut self, book: &mut Book, r: usize, c: usize, (title, more): (&str, &str), style: &Style) {
        if more.is_empty() || title.is_empty() {
            return self.text(book, r, c, if title.is_empty() { more } else { title }, style);
        }
        // beide Teile zusammen müssen in eine Zelle passen
        let title: String = title.chars().take(8_000).collect();
        let more: String = more.chars().take(8_000).collect();
        let s = book.style(style);
        self.put(
            r,
            c,
            format!(
                "<c r=\"{}\" s=\"{s}\" t=\"inlineStr\"><is><r><rPr><b/><sz val=\"11\"/><color rgb=\"FF242424\"/><rFont val=\"Calibri\"/><family val=\"2\"/></rPr><t xml:space=\"preserve\">{}</t></r><r><rPr><sz val=\"9\"/><color rgb=\"FF616161\"/><rFont val=\"Calibri\"/><family val=\"2\"/></rPr><t xml:space=\"preserve\">\n{}</t></r></is></c>",
                Self::at(r, c),
                cell_text(&title),
                cell_text(&more)
            ),
        );
    }

    pub fn number(&mut self, book: &mut Book, r: usize, c: usize, v: f64, style: &Style) {
        let s = book.style(style);
        self.put(r, c, format!("<c r=\"{}\" s=\"{s}\"><v>{v}</v></c>", Self::at(r, c)));
    }

    pub fn blank(&mut self, book: &mut Book, r: usize, c: usize, style: &Style) {
        if *style != Style::default() {
            let s = book.style(style);
            self.put(r, c, format!("<c r=\"{}\" s=\"{s}\"/>", Self::at(r, c)));
        }
    }

    /// Formel mit ihrem jetzigen Ergebnis (`None` = leerer Text).
    pub fn formula(&mut self, book: &mut Book, r: usize, c: usize, (f, now): (&str, Option<f64>), style: &Style) {
        let s = book.style(style);
        let (kind, v) = now.map_or((" t=\"str\"", String::new()), |v| ("", v.to_string()));
        self.put(r, c, format!("<c r=\"{}\" s=\"{s}\"{kind}><f>{}</f><v>{v}</v></c>", Self::at(r, c), x(f)));
    }

    /// Formel, deren Ergebnis Text ist.
    pub fn text_formula(&mut self, book: &mut Book, r: usize, c: usize, (f, now): (&str, &str), style: &Style) {
        let s = book.style(style);
        self.put(r, c, format!("<c r=\"{}\" s=\"{s}\" t=\"str\"><f>{}</f><v>{}</v></c>", Self::at(r, c), x(f), cell_text(now)));
    }

    pub fn link(&mut self, r: usize, c: usize, url: &str) {
        if self.links.len() < MAX_LINKS {
            if let Some(u) = crate::links::address(url).and_then(|u| web_link(&u)) {
                self.links.push((Self::at(r, c), u));
            }
        }
    }

    /// Klick auf die Zelle springt nach `to`.
    pub fn jump(&mut self, r: usize, c: usize, to: String) {
        if self.links.len() + self.jumps.len() < MAX_LINKS {
            self.jumps.push((Self::at(r, c), to));
        }
    }

    /// Hinweis zu einer Zelle; Excel nimmt im Titel 32 und im Text 255 Zeichen.
    pub fn hint(&mut self, r: usize, c: usize, title: &'static str, text: &'static str) {
        let at = Self::at(r, c);
        match self.hints.iter_mut().find(|(k, _)| *k == (title, text)) {
            Some((_, v)) => v.push(at),
            None => self.hints.push(((title, text), vec![at])),
        }
    }

    pub fn width(&mut self, from: usize, to: usize, width: f32) {
        self.cols.push(Cols { from, to, width, hidden: false });
    }

    pub fn hide(&mut self, from: usize, to: usize) {
        self.cols.push(Cols { from, to, width: 10.0, hidden: true });
    }

    pub fn height(&mut self, r: usize, h: f32) {
        self.lines.entry(r).or_default().height = Some(h);
    }

    /// Gliederungsebene einer Zeile (0 bis 7): Excel zeigt links Knöpfe zum Zuklappen.
    pub fn outline(&mut self, r: usize, level: usize) {
        self.lines.entry(r).or_default().outline = level.min(7) as u8;
    }

    pub fn merge(&mut self, r: usize, c0: usize, c1: usize) {
        if c1 > c0 {
            self.merges.push(format!("{}:{}", Self::at(r, c0), Self::at(r, c1)));
        }
    }

    /// Bereich über mehrere Zeilen verbinden.
    pub fn merge_block(&mut self, (r0, c0): (usize, usize), (r1, c1): (usize, usize)) {
        self.merges.push(format!("{}:{}", Self::at(r0, c0), Self::at(r1, c1)));
    }

    /// Bedingtes Format für einen Bereich; früher angelegte gehen vor. Bezüge in der Formel gelten
    /// für die Zelle links oben.
    pub fn when(&mut self, range: &str, formula: &str, look: usize) {
        self.rules += 1;
        self.formats.push_str(&format!("<conditionalFormatting sqref=\"{range}\"><cfRule type=\"expression\" dxfId=\"{look}\" priority=\"{}\"><formula>{}</formula></cfRule></conditionalFormatting>", self.rules, x(formula)));
    }

    /// Beziehungen des Blatts (Links nach außen).
    pub(super) fn rels(&self) -> Option<String> {
        if self.links.is_empty() {
            return None;
        }
        let mut s = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">");
        for (i, (_, url)) in self.links.iter().enumerate() {
            s.push_str(&format!("<Relationship Id=\"rId{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink\" Target=\"{}\" TargetMode=\"External\"/>", i + 1, xa(url)));
        }
        s.push_str("</Relationships>");
        Some(s)
    }

    /// Das Blatt als XML; die Reihenfolge der Abschnitte schreibt das Format vor.
    pub(super) fn xml(&self, first: bool, name: &str) -> String {
        let last_row = self.lines.keys().last().copied().unwrap_or(1);
        let last_col = self.lines.values().filter_map(|l| l.cells.keys().last()).max().copied().unwrap_or(0);
        let mut s = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><sheetPr>");
        if let Some(c) = self.tab {
            s.push_str(&format!("<tabColor rgb=\"{}\"/>", argb(c)));
        }
        s.push_str(&format!("<outlinePr summaryBelow=\"0\"/><pageSetUpPr fitToPage=\"1\"/></sheetPr><dimension ref=\"A1:{}\"/>", Self::at(last_row, last_col)));
        s.push_str(&format!("<sheetViews><sheetView{}{} workbookViewId=\"0\">", if self.grid { "" } else { " showGridLines=\"0\"" }, if first { " tabSelected=\"1\"" } else { "" }));
        let (fc, fr) = self.freeze;
        if fc > 0 || fr > 0 {
            let pane = match (fc > 0, fr > 0) {
                (true, true) => "bottomRight",
                (true, false) => "topRight",
                _ => "bottomLeft",
            };
            let split = |k: &str, n: usize| if n > 0 { format!(" {k}=\"{n}\"") } else { String::new() };
            let corner = Self::at(fr + 1, self.scroll.filter(|&c| c > fc).unwrap_or(fc));
            s.push_str(&format!("<pane{}{} topLeftCell=\"{}\" activePane=\"{pane}\" state=\"frozen\"/>", split("xSplit", fc), split("ySplit", fr), corner));
            s.push_str(&format!("<selection pane=\"{pane}\" activeCell=\"{0}\" sqref=\"{0}\"/>", corner));
        }
        let deepest = self.lines.values().map(|l| l.outline).max().unwrap_or(0);
        let deep = if deepest > 0 { format!(" outlineLevelRow=\"{deepest}\"") } else { String::new() };
        s.push_str(&format!("</sheetView></sheetViews><sheetFormatPr defaultRowHeight=\"15\"{deep}/>"));
        if !self.cols.is_empty() {
            s.push_str("<cols>");
            for c in &self.cols {
                s.push_str(&format!("<col min=\"{}\" max=\"{}\" width=\"{}\"{} customWidth=\"1\"/>", c.from + 1, c.to + 1, c.width, if c.hidden { " hidden=\"1\"" } else { "" }));
            }
            s.push_str("</cols>");
        }
        s.push_str("<sheetData>");
        for (r, l) in &self.lines {
            s.push_str(&format!("<row r=\"{r}\""));
            if let Some(h) = l.height {
                s.push_str(&format!(" ht=\"{h}\" customHeight=\"1\""));
            }
            if l.outline > 0 {
                s.push_str(&format!(" outlineLevel=\"{}\"", l.outline));
            }
            s.push('>');
            for c in l.cells.values() {
                s.push_str(c);
            }
            s.push_str("</row>");
        }
        s.push_str("</sheetData>");
        if let Some((r, c)) = self.filter {
            s.push_str(&format!("<autoFilter ref=\"A1:{}\"/>", Self::at(r, c)));
        }
        if !self.merges.is_empty() {
            s.push_str(&format!("<mergeCells count=\"{}\">", self.merges.len()));
            for m in &self.merges {
                s.push_str(&format!("<mergeCell ref=\"{m}\"/>"));
            }
            s.push_str("</mergeCells>");
        }
        s.push_str(&self.formats);
        if !self.hints.is_empty() {
            s.push_str(&format!("<dataValidations count=\"{}\">", self.hints.len()));
            let cut = |t: &str, n: usize| xa(&word(t).chars().take(n).collect::<String>());
            for ((title, text), at) in &self.hints {
                s.push_str(&format!("<dataValidation allowBlank=\"1\" showInputMessage=\"1\" promptTitle=\"{}\" prompt=\"{}\" sqref=\"{}\"/>", cut(title, 32), cut(text, 255), at.join(" ")));
            }
            s.push_str("</dataValidations>");
        }
        if !self.links.is_empty() || !self.jumps.is_empty() {
            s.push_str("<hyperlinks>");
            for (at, to) in &self.jumps {
                s.push_str(&format!("<hyperlink ref=\"{at}\" location=\"{}\"/>", xa(&if to.starts_with('\'') { to.clone() } else { format!("{name}!{to}") })));
            }
            for (i, (at, _)) in self.links.iter().enumerate() {
                s.push_str(&format!("<hyperlink ref=\"{at}\" r:id=\"rId{}\"/>", i + 1));
            }
            s.push_str("</hyperlinks>");
        }
        // A4 quer, auf Blattbreite verkleinert
        s.push_str("<pageMargins left=\"0.4\" right=\"0.4\" top=\"0.5\" bottom=\"0.5\" header=\"0.3\" footer=\"0.3\"/><pageSetup paperSize=\"9\" orientation=\"landscape\" fitToWidth=\"1\" fitToHeight=\"0\"/><headerFooter><oddFooter>&amp;L&amp;A&amp;R&amp;P / &amp;N</oddFooter></headerFooter>");
        // kein grünes Warndreieck an Nummern wie „1.2“ (Text) und an Sammelzeilen (andere Formel als daneben)
        s.push_str(&format!("<ignoredErrors><ignoredError sqref=\"A1:{}\" twoDigitTextYear=\"1\" numberStoredAsText=\"1\" formula=\"1\" formulaRange=\"1\"/></ignoredErrors></worksheet>", Self::at(last_row, last_col)));
        s
    }

    pub(super) fn rows(&self) -> usize {
        self.lines.keys().last().copied().unwrap_or(0)
    }
}

pub(super) fn argb(c: Color32) -> String {
    format!("FF{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())
}
