//! Die Arbeitsmappe: Blätter mit gültigen Namen, gemeinsame Zellformate und das ZIP-Paket.

use super::sheet::{argb, MAX_ROWS};
use super::*;

/// Aussehen eines bedingten Formats.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Look {
    pub text: Option<Color32>,
    pub fill: Option<Color32>,
    /// senkrechter Strich links
    pub left: Option<Color32>,
    /// Strich oben, Strich unten
    pub top: Option<Color32>,
    pub bottom: Option<Color32>,
}

#[derive(Default)]
pub(super) struct Book {
    styles: Vec<Style>,
    looks: Vec<Look>,
    /// Zahlenformate aus Tabellen
    formats: Vec<String>,
    /// eigene Schriften der Punkte
    fonts: Vec<String>,
    names: Vec<String>,
    sheets: Vec<Sheet>,
    /// Text jedes Punkts aller Seiten nach seiner Kennung, für Links dorthin
    pub topics: std::collections::HashMap<String, String>,
}

/// Nummer eines Eintrags, der höchstens einmal in der Liste steht.
fn index_of<T: PartialEq>(list: &mut Vec<T>, v: T) -> usize {
    list.iter().position(|x| *x == v).unwrap_or_else(|| {
        list.push(v);
        list.len() - 1
    })
}

/// Gültiger, eindeutiger Name eines Arbeitsblatts: höchstens 31 Zeichen (UTF-16), ohne `: \ / ? * [ ]`,
/// ohne Hochkomma am Rand und nicht „History“, das Excel für sich behält.
pub(super) fn sheet_name(title: &str, used: &[String]) -> String {
    let clean: String = title.chars().map(|c| if c == '\n' { ' ' } else { c }).filter(|c| !matches!(c, ':' | '\\' | '/' | '?' | '*' | '[' | ']' | '\u{fffe}' | '\u{ffff}') && !c.is_control()).collect();
    let cut = |t: &str, max: usize| -> String {
        let mut len = 0;
        let short: String = t.chars().take_while(|c| { len += c.len_utf16(); len <= max }).collect();
        short.trim_matches(|c: char| c == '\'' || c.is_whitespace()).to_string()
    };
    let mut base = cut(clean.trim_matches(|c: char| c == '\'' || c.is_whitespace()), 31);
    if base.is_empty() {
        base = word("Seite");
    }
    if base.eq_ignore_ascii_case("history") {
        base.push('_');
    }
    let mut name = base.clone();
    let mut k = 2;
    while used.iter().any(|u| u.to_lowercase() == name.to_lowercase()) {
        let suffix = format!(" ({k})");
        name = format!("{}{suffix}", cut(&base, 31 - suffix.len()));
        k += 1;
    }
    name
}

/// Blattname für Bezüge.
pub(super) fn quoted(name: &str) -> String {
    format!("'{}'", name.replace('\'', "''"))
}

impl Book {
    /// Mappe für diese Seiten.
    pub fn of<'a>(pages: impl IntoIterator<Item = &'a Map>) -> Self {
        let mut topics = std::collections::HashMap::new();
        for n in pages.into_iter().flat_map(|m| &m.nodes).filter(|n| n.alive && !n.uid.is_empty()) {
            topics.entry(n.uid.clone()).or_insert_with(|| one_line(&n.text));
        }
        Book { topics, ..Default::default() }
    }

    pub fn len(&self) -> usize {
        self.sheets.len()
    }

    pub fn is_empty(&self) -> bool {
        self.sheets.is_empty()
    }

    /// Blatt anhängen; gibt seinen Namen zurück.
    pub fn add(&mut self, title: &str, sheet: Sheet) -> String {
        self.insert(self.sheets.len(), title, sheet)
    }

    pub fn insert(&mut self, at: usize, title: &str, sheet: Sheet) -> String {
        let name = sheet_name(title, &self.names);
        self.names.insert(at, name.clone());
        self.sheets.insert(at, sheet);
        name
    }

    /// Inhalt eines Blatts, dessen Name schon feststeht.
    pub fn set(&mut self, at: usize, sheet: Sheet) {
        self.sheets[at] = sheet;
    }

    /// Nummer des Zellformats; 0 ist das Standardformat.
    pub fn style(&mut self, s: &Style) -> usize {
        if self.styles.is_empty() {
            self.styles.push(Style::default());
        }
        index_of(&mut self.styles, *s)
    }

    /// Nummer eines Zahlenformats für [`Style::format`].
    pub fn format(&mut self, code: &str) -> usize {
        index_of(&mut self.formats, code.to_string()) + 1
    }

    /// Nummer einer Schrift für [`Style::font`].
    pub fn font(&mut self, name: &str) -> usize {
        index_of(&mut self.fonts, name.to_string()) + 1
    }

    pub fn look(&mut self, l: Look) -> usize {
        index_of(&mut self.looks, l)
    }

    fn styles_xml(&self) -> String {
        let mut fonts = vec![font(&Style::default(), "Calibri")];
        let mut fills = vec!["<fill><patternFill patternType=\"none\"/></fill>".to_string(), "<fill><patternFill patternType=\"gray125\"/></fill>".to_string()];
        let mut borders = vec![border(Border::None)];
        let mut nums: Vec<&str> = Vec::new();
        let mut xfs = String::new();
        let plain = [Style::default()];
        let styles = if self.styles.is_empty() { &plain[..] } else { &self.styles[..] };
        for s in styles {
            let f = index_of(&mut fonts, font(s, s.font.checked_sub(1).map_or("Calibri", |i| &self.fonts[i])));
            let fill = s.fill.map_or(0, |c| index_of(&mut fills, format!("<fill><patternFill patternType=\"solid\"><fgColor rgb=\"{}\"/><bgColor indexed=\"64\"/></patternFill></fill>", argb(c))));
            let b = index_of(&mut borders, border(s.border));
            let num = match s.format.checked_sub(1).map_or(s.num, |i| &self.formats[i]) {
                "" => 0,
                code => 164 + index_of(&mut nums, code),
            };
            let mut align = String::new();
            if !s.align.is_empty() || s.indent > 0 {
                align.push_str(&format!(" horizontal=\"{}\"", if s.align.is_empty() { "left" } else { s.align }));
            }
            let valign = if !s.valign.is_empty() { s.valign } else if s.wrap { "top" } else { "center" };
            align.push_str(&format!(" vertical=\"{valign}\"{}", if s.wrap { " wrapText=\"1\"" } else { "" }));
            if s.turn > 0 {
                align.push_str(&format!(" textRotation=\"{}\"", s.turn));
            }
            if s.indent > 0 {
                align.push_str(&format!(" indent=\"{}\"", s.indent));
            }
            xfs.push_str(&format!("<xf numFmtId=\"{num}\" fontId=\"{f}\" fillId=\"{fill}\" borderId=\"{b}\" xfId=\"0\" applyNumberFormat=\"1\" applyFont=\"1\" applyFill=\"1\" applyBorder=\"1\" applyAlignment=\"1\"><alignment{align}/></xf>"));
        }
        let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<styleSheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">");
        if !nums.is_empty() {
            out.push_str(&format!("<numFmts count=\"{}\">", nums.len()));
            for (i, n) in nums.iter().enumerate() {
                out.push_str(&format!("<numFmt numFmtId=\"{}\" formatCode=\"{}\"/>", 164 + i, xa(n)));
            }
            out.push_str("</numFmts>");
        }
        out.push_str(&format!("<fonts count=\"{}\">{}</fonts><fills count=\"{}\">{}</fills><borders count=\"{}\">{}</borders>", fonts.len(), fonts.concat(), fills.len(), fills.concat(), borders.len(), borders.concat()));
        out.push_str(&format!("<cellStyleXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/></cellStyleXfs><cellXfs count=\"{}\">{xfs}</cellXfs><cellStyles count=\"1\"><cellStyle name=\"Normal\" xfId=\"0\" builtinId=\"0\"/></cellStyles>", styles.len()));
        out.push_str(&format!("<dxfs count=\"{}\">", self.looks.len()));
        for l in &self.looks {
            out.push_str("<dxf>");
            if let Some(c) = l.text {
                out.push_str(&format!("<font><color rgb=\"{}\"/></font>", argb(c)));
            }
            if let Some(c) = l.fill {
                out.push_str(&format!("<fill><patternFill patternType=\"solid\"><fgColor rgb=\"{0}\"/><bgColor rgb=\"{0}\"/></patternFill></fill>", argb(c)));
            }
            // Excel verlangt die Seiten in dieser Reihenfolge
            let sides: String = [("left", l.left), ("top", l.top), ("bottom", l.bottom)].into_iter().filter_map(|(k, c)| Some(format!("<{k} style=\"thin\"><color rgb=\"{}\"/></{k}>", argb(c?)))).collect();
            if !sides.is_empty() {
                out.push_str(&format!("<border>{sides}</border>"));
            }
            out.push_str("</dxf>");
        }
        out.push_str("</dxfs></styleSheet>");
        out
    }

    /// Die fertige Datei; `title` steht in ihren Eigenschaften.
    pub fn finish(self, map: &Map) -> R<Vec<u8>> {
        if self.sheets.iter().any(|s| s.rows() > MAX_ROWS) {
            return Err("Zu viele Punkte für ein Excel-Blatt".into());
        }
        let mut ct = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/><Override PartName=\"/xl/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml\"/>");
        let mut wb = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><bookViews><workbookView activeTab=\"0\"/></bookViews><sheets>");
        let mut rels = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>");
        // Excel erwartet die Namen alphabetisch: erst die Filter, dann die Drucktitel
        let (mut filters, mut titles) = (String::new(), String::new());
        for (i, (name, s)) in self.names.iter().zip(&self.sheets).enumerate() {
            let n = i + 1;
            ct.push_str(&format!("<Override PartName=\"/xl/worksheets/sheet{n}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>"));
            wb.push_str(&format!("<sheet name=\"{}\" sheetId=\"{n}\" r:id=\"rId{}\"/>", xa(name), n + 1));
            rels.push_str(&format!("<Relationship Id=\"rId{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet{n}.xml\"/>", n + 1));
            let quoted = x(&quoted(name));
            if let Some((r, c)) = s.filter {
                filters.push_str(&format!("<definedName name=\"_xlnm._FilterDatabase\" localSheetId=\"{i}\" hidden=\"1\">{quoted}!$A$1:${}${r}</definedName>", col_name(c)));
            }
            if let Some((a, b)) = s.titles {
                titles.push_str(&format!("<definedName name=\"_xlnm.Print_Titles\" localSheetId=\"{i}\">{quoted}!${a}:${b}</definedName>"));
            }
        }
        ct.push_str(CORE_TYPE);
        ct.push_str("</Types>");
        wb.push_str("</sheets>");
        if !filters.is_empty() || !titles.is_empty() {
            wb.push_str(&format!("<definedNames>{filters}{titles}</definedNames>"));
        }
        // beim Öffnen alles neu rechnen: der heutige Tag kann ein anderer sein als beim Speichern
        wb.push_str("<calcPr calcId=\"191029\" fullCalcOnLoad=\"1\"/></workbook>");
        rels.push_str("</Relationships>");
        let mut z = Zip::new();
        z.add("[Content_Types].xml", ct.as_bytes())?;
        z.add("_rels/.rels", format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/>{CORE_REL}</Relationships>").as_bytes())?;
        z.core(map)?;
        z.add("xl/workbook.xml", wb.as_bytes())?;
        z.add("xl/_rels/workbook.xml.rels", rels.as_bytes())?;
        z.add("xl/styles.xml", self.styles_xml().as_bytes())?;
        for (i, s) in self.sheets.iter().enumerate() {
            z.add(&format!("xl/worksheets/sheet{}.xml", i + 1), s.xml(i == 0, &quoted(&self.names[i])).as_bytes())?;
            if let Some(r) = s.rels() {
                z.add(&format!("xl/worksheets/_rels/sheet{}.xml.rels", i + 1), r.as_bytes())?;
            }
        }
        z.finish()
    }
}

fn font(s: &Style, name: &str) -> String {
    let color = s.color.or(s.link.then_some(Color32::from_rgb(0x05, 0x63, 0xC1)));
    format!(
        "<font>{}{}{}{}<sz val=\"{}\"/>{}<name val=\"{}\"/><family val=\"2\"/></font>",
        if s.bold { "<b/>" } else { "" },
        if s.italic { "<i/>" } else { "" },
        if s.strike { "<strike/>" } else { "" },
        if s.double {
            "<u val=\"double\"/>"
        } else if s.link || s.underline {
            "<u/>"
        } else {
            ""
        },
        if s.size == 0 { 11 } else { s.size },
        color.map_or(String::new(), |c| format!("<color rgb=\"{}\"/>", argb(c))),
        xa(name)
    )
}

fn border(b: Border) -> String {
    let side = |k: &str, w: &str, c: Color32| format!("<{k} style=\"{w}\"><color rgb=\"{}\"/></{k}>", argb(c));
    let grey = Color32::from_rgb(0xD1, 0xD1, 0xD1);
    let rest = |left: String| format!("<border>{left}{}{}{}<diagonal/></border>", side("right", "thin", grey), side("top", "thin", grey), side("bottom", "thin", grey));
    match b {
        Border::None => "<border><left/><right/><top/><bottom/><diagonal/></border>".into(),
        Border::Thin => rest(side("left", "thin", grey)),
        Border::Cell(sides) => {
            let sides: String = ["left", "right", "top", "bottom"].into_iter().zip(sides).map(|(k, s)| s.map_or(format!("<{k}/>"), |(w, c)| side(k, w, c))).collect();
            format!("<border>{sides}<diagonal/></border>")
        }
        Border::Card(c) => rest(side("left", "thick", c)),
    }
}
