use super::super::tests::docx;
use super::*;

const STYLES: &str = r#"<w:docDefaults><w:rPrDefault><w:rPr><w:sz w:val="22"/></w:rPr></w:rPrDefault></w:docDefaults>
    <w:style w:type="paragraph" w:default="1" w:styleId="Standard"><w:name w:val="Normal"/></w:style>
    <w:style w:type="paragraph" w:styleId="Kopf"><w:name w:val="Table Heading"/><w:basedOn w:val="Standard"/><w:pPr><w:jc w:val="center"/></w:pPr><w:rPr><w:b/><w:sz w:val="28"/></w:rPr></w:style>
    <w:style w:type="table" w:styleId="Gitter"><w:name w:val="Table Grid"/></w:style>
    <w:style w:type="table" w:styleId="Akzent"><w:name w:val="Grid Table 4 Accent 1"/>
      <w:tblStylePr w:type="firstRow"><w:rPr><w:b/><w:color w:val="FFFFFF"/></w:rPr><w:tcPr><w:shd w:val="clear" w:color="auto" w:fill="156082"/></w:tcPr></w:tblStylePr>
      <w:tblStylePr w:type="firstCol"><w:rPr><w:b/></w:rPr></w:tblStylePr>
      <w:tblStylePr w:type="band1Horz"><w:tcPr><w:shd w:val="clear" w:color="auto" w:fill="C1E4F5"/></w:tcPr></w:tblStylePr></w:style>"#;

/// Zelle: Angaben der Zelle, des Absatzes und des Textstücks
fn c(cell: &str, para: &str, run: &str, text: &str) -> String {
    format!("<w:tc><w:tcPr>{cell}</w:tcPr><w:p><w:pPr>{para}</w:pPr><w:r><w:rPr>{run}</w:rPr><w:t>{text}</w:t></w:r></w:p></w:tc>")
}

fn open(pr: &str, rows: &[&[String]]) -> Table {
    let rows: String = rows.iter().map(|r| format!("<w:tr>{}</w:tr>", r.concat())).collect();
    let m = from_docx(&docx(&format!("<w:tbl><w:tblPr>{pr}</w:tblPr>{rows}</w:tbl>"), STYLES, ""), "Datei").unwrap();
    let t = m.nodes.iter().find_map(Table::of).expect("Tabelle");
    // so steht es auch in der Datei von Mindfrei
    assert_eq!(crate::table::TableFmt::decode(&t.fmt.encode()), t.fmt);
    t
}

#[test]
fn cells_bring_their_own_format() {
    let t = open(
        r#"<w:tblStyle w:val="Gitter"/><w:tblLook w:val="04A0"/>"#,
        &[
            &[c("", "", "", "schlicht"), c(r#"<w:shd w:val="clear" w:color="auto" w:fill="D9D9D9"/><w:vAlign w:val="bottom"/>"#, r#"<w:jc w:val="right"/>"#, r#"<w:b/><w:i/><w:color w:val="C00000"/><w:sz w:val="28"/>"#, "bunt")],
            &[c(r#"<w:textDirection w:val="btLr"/>"#, r#"<w:jc w:val="center"/>"#, r#"<w:strike/><w:u w:val="double"/><w:sz w:val="22"/>"#, "quer"), c("", "", r#"<w:highlight w:val="yellow"/>"#, "Marker")],
        ],
    );
    let l = |r, c| t.fmt.look(r, c, 2, 2);
    // in Word ist die erste Zeile dieser Vorlage nicht fett
    assert!(!t.fmt.options.header && !l(0, 0).bold && !t.fmt.cells.contains_key(&(0, 0)));
    let b = l(0, 1);
    assert_eq!((b.bold, b.italic, b.color, b.size, b.h, b.v), (true, true, Some([0xc0, 0, 0]), Some(14.0), HAlign::Right, VAlign::Bottom));
    assert_eq!(b.fill, Some([0xd9; 3]));
    let q = l(1, 0);
    assert_eq!((q.strike, q.underline, q.size, q.h, q.turn), (true, true, None, HAlign::Center, 270));
    assert_eq!(t.fmt.fill(1, 1), Some("#ffff00"));
}

#[test]
fn the_parts_of_a_table_style_are_visible() {
    let row = |a: &str| [c("", "", "", a), c("", "", "", "x")];
    let rows = [row("Kopf"), row("eins"), row("zwei"), row("drei")];
    let rows: Vec<&[String]> = rows.iter().map(|r| &r[..]).collect();
    let t = open(r#"<w:tblStyle w:val="Akzent"/><w:tblLook w:val="04A0" w:firstRow="1" w:lastRow="0" w:firstColumn="1" w:lastColumn="0" w:noHBand="0" w:noVBand="1"/>"#, &rows);
    assert!(t.fmt.options.header && t.fmt.options.first_col && !t.fmt.options.total);
    assert_eq!([0, 1, 2, 3].map(|r| t.fmt.fill(r, 1)), [Some("#156082"), Some("#c1e4f5"), None, Some("#c1e4f5")]);
    // Weiß auf der dunklen Kopfzeile ergibt sich von selbst
    assert_eq!(t.fmt.look(0, 1, 4, 2).color, Some([255; 3]));
    assert!(t.fmt.look(2, 0, 4, 2).bold && !t.fmt.look(2, 1, 4, 2).bold);
    // ohne Haken bei Kopfzeile und Bändern
    let t = open(r#"<w:tblStyle w:val="Akzent"/><w:tblLook w:val="0600" w:firstRow="0" w:firstColumn="0" w:noHBand="1"/>"#, &rows);
    assert!(!t.fmt.options.header && t.fmt.fills.is_empty() && t.fmt.cells.is_empty());
}

/// Eine Tabelle aus Mindfrei sieht nach dem Umweg über Word aus wie vorher.
#[test]
fn own_tables_keep_their_look() {
    for (style, header) in [("", true), ("", false), ("head-1", true), ("dark-3", true), ("rule-5", false)] {
        let mut t = Table { cells: vec![vec!["a".into(), "b".into(), "c".into()]; 4], fmt: Default::default() };
        t.fmt.style = style.into();
        t.fmt.options.header = header;
        t.merge(1, 0, 2, 1).unwrap();
        t.fmt.cells.insert((0, 1), CellFmt { bold: Some(false), italic: Some(true), h: Some(HAlign::Center), ..Default::default() });
        t.fmt.cells.insert((3, 2), CellFmt { bold: Some(true), color: Some("#c00000".into()), size: Some(16.0), turn: Some(90), v: Some(VAlign::Top), ..Default::default() });
        let mut m = Map::new("Plan");
        let id = m.add_child(m.root, "Thema");
        t.clone().store(&mut m.nodes[id]);
        let back = from_docx(&crate::office::docx(&m).unwrap(), "Datei").unwrap();
        let b = back.nodes.iter().find_map(Table::of).unwrap();
        for (r, c) in (0..4).flat_map(|r| (0..3).map(move |c| (r, c))).filter(|&(r, c)| t.fmt.span(r, c).is_some()) {
            let (mut old, new) = (t.fmt.look(r, c, 4, 3), b.fmt.look(r, c, 4, 3));
            // Schwarz, Weiß und Grau richten sich nach der Füllung
            if old.color.is_some_and(|c| c.iter().max().unwrap() - c.iter().min().unwrap() <= 16) {
                old.color = new.color;
            }
            assert_eq!(new, old, "{style} {header} {r}/{c}");
            assert_eq!([b.fmt.edge_h(r, c, 4, 3), b.fmt.edge_v(r, c, 4, 3)], [t.fmt.edge_h(r, c, 4, 3), t.fmt.edge_v(r, c, 4, 3)], "Linien {style} {r}/{c}");
        }
    }
}

/// Den Kopf seiner Tabellen macht LibreOffice über eine Absatzvorlage fett und mittig.
#[test]
fn paragraph_styles_count_in_cells() {
    let kopf = r#"<w:pStyle w:val="Kopf"/>"#;
    let t = open("", &[&[c("", kopf, "", "a"), c("", kopf, "", "b")], &[c("", kopf, r#"<w:b w:val="0"/>"#, "c"), c("", r#"<w:pStyle w:val="Standard"/>"#, "", "d")]]);
    assert!(t.fmt.options.header);
    let l = |r, c| t.fmt.look(r, c, 2, 2);
    assert_eq!((l(0, 0).bold, l(0, 0).h, l(0, 0).size), (true, HAlign::Center, Some(14.0)));
    assert_eq!((l(1, 0).bold, l(1, 0).h), (false, HAlign::Center));
    assert!(!t.fmt.cells.contains_key(&(1, 1)));
    // LibreOffice sagt nicht immer, welche Vorlage der Standard ist
    let rows = format!("<w:tbl><w:tr>{}</w:tr></w:tbl>", c("", kopf, "", "a"));
    let m = from_docx(&docx(&rows, &STYLES.replace(r#" w:default="1""#, ""), ""), "Datei").unwrap();
    assert!(m.nodes.iter().find_map(Table::of).unwrap().fmt.options.header);
}

/// Reihenfolge wie in Word: Tabellenvorlage, Absatzvorlage, eigene Angaben; ein Aus gilt auch.
#[test]
fn styles_lie_on_top_of_each_other() {
    let more = r#"<w:style w:type="paragraph" w:styleId="Laut"><w:name w:val="Laut"/><w:basedOn w:val="Standard"/><w:rPr><w:i/><w:strike/><w:u w:val="single"/></w:rPr></w:style>
      <w:style w:type="table" w:styleId="Spalten"><w:name w:val="Spalten"/>
      <w:tblStylePr w:type="firstRow"><w:pPr><w:jc w:val="center"/></w:pPr><w:rPr><w:i/></w:rPr></w:tblStylePr>
      <w:tblStylePr w:type="band1Vert"><w:pPr><w:jc w:val="right"/></w:pPr><w:tcPr><w:shd w:val="clear" w:fill="DDEEFF"/></w:tcPr></w:tblStylePr></w:style>"#;
    let laut = r#"<w:pStyle w:val="Laut"/>"#;
    let two = |a: &str, b: &str| format!("<w:tc><w:p><w:pPr>{a}</w:pPr><w:r><w:t>eins</w:t></w:r></w:p><w:p><w:pPr>{b}</w:pPr><w:r><w:t>zwei</w:t></w:r></w:p></w:tc>");
    let rows = [
        [c("", "", "", "Kopf"), c("", r#"<w:jc w:val="left"/>"#, r#"<w:i w:val="0"/>"#, "aus"), c("", "", "", "x")],
        [c("", laut, "", "laut"), c("", laut, r#"<w:i w:val="0"/><w:strike w:val="0"/><w:u w:val="none"/>"#, "leise"), c("", "", "", "x")],
        [two(laut, laut), two(laut, ""), two("", r#"<w:jc w:val="center"/>"#)],
    ];
    let body: String = rows.iter().map(|r| format!("<w:tr>{}</w:tr>", r.concat())).collect();
    let body = format!(r#"<w:tbl><w:tblPr><w:tblStyle w:val="Spalten"/><w:tblLook w:val="0220"/></w:tblPr>{body}</w:tbl>"#);
    let m = from_docx(&docx(&body, &format!("{STYLES}{more}"), ""), "Datei").unwrap();
    let t = m.nodes.iter().find_map(Table::of).unwrap();
    let l = |r, c| t.fmt.look(r, c, 3, 3);
    assert_eq!((l(0, 0).italic, l(0, 0).h, l(0, 0).fill), (true, HAlign::Center, None));
    assert_eq!((l(0, 1).italic, l(0, 1).h), (false, HAlign::Left));
    assert_eq!((l(1, 0).italic, l(1, 0).strike, l(1, 0).underline, l(1, 0).h), (true, true, true, HAlign::Right));
    assert_eq!((l(1, 1).italic, l(1, 1).strike, l(1, 1).underline, l(1, 1).h), (false, false, false, HAlign::Left));
    assert_eq!([0, 1, 2].map(|c| t.fmt.fill(1, c)), [Some("#ddeeff"), None, Some("#ddeeff")]);
    // nur was in allen Absätzen gilt
    assert_eq!(t.cells[2][1], "eins\nzwei");
    assert_eq!((l(2, 0).italic, l(2, 1).italic, l(2, 2).h), (true, false, HAlign::Left));
}

#[test]
fn borders_come_from_style_table_and_cell() {
    use crate::table::{Edge, LineKind};
    let more = r#"<w:style w:type="table" w:styleId="Linien"><w:name w:val="Linien"/>
      <w:tblPr><w:tblBorders><w:top w:val="single" w:sz="12" w:color="156082"/><w:bottom w:val="single" w:sz="12" w:color="156082"/><w:insideH w:val="dotted" w:sz="8" w:color="AAAAAA"/></w:tblBorders></w:tblPr>
      <w:tblStylePr w:type="firstRow"><w:tcPr><w:tcBorders><w:bottom w:val="double" w:sz="18" w:color="156082"/></w:tcBorders></w:tcPr></w:tblStylePr></w:style>"#;
    let row = |a: &str| format!("<w:tr>{}{}</w:tr>", c(a, "", "", "a"), c("", "", "", "b"));
    let own = r#"<w:tcBorders><w:left w:val="dashed" w:sz="4" w:color="FF0000"/><w:bottom w:val="nil"/></w:tcBorders>"#;
    let read = |pr: &str, rows: String| {
        let m = from_docx(&docx(&format!("<w:tbl><w:tblPr>{pr}</w:tblPr>{rows}</w:tbl>"), &format!("{STYLES}{more}"), ""), "Datei").unwrap();
        m.nodes.iter().find_map(Table::of).unwrap()
    };
    let t = read(r#"<w:tblStyle w:val="Linien"/><w:tblLook w:val="0620"/>"#, [row(""), row(own), row("")].concat());
    let h = |line, c| match t.fmt.edge_h(line, c, 3, 2) {
        Edge::Line(l) => (l.kind, l.width, l.color),
        e => panic!("{line}/{c}: {e:?}"),
    };
    assert_eq!(h(0, 0), (LineKind::Solid, 1.5, "#156082".into()));
    assert_eq!(h(1, 1), (LineKind::Double, 2.25, "#156082".into()), "unter dem Kopf");
    assert_eq!(h(2, 1), (LineKind::Dotted, 1.0, "#aaaaaa".into()));
    assert!(matches!(t.fmt.edge_h(2, 0, 3, 2), Edge::None), "die Zelle selbst geht vor");
    assert!(matches!(t.fmt.edge_v(0, 1, 3, 2), Edge::None), "die Vorlage hat keine senkrechten");
    assert!(matches!(t.fmt.edge_v(1, 0, 3, 2), Edge::Line(l) if l.kind == LineKind::Dashed));

    // das gewöhnliche Gitter bleibt bei den Linien des Designs, ausdrücklich ohne Rahmen ist ohne
    let all = |v: &str| format!("<w:tblBorders>{}</w:tblBorders>", ["top", "left", "bottom", "right", "insideH", "insideV"].map(|n| format!("<w:{n} w:val=\"{v}\" w:sz=\"4\" w:color=\"auto\"/>")).concat());
    let t = read(&all("single"), row(""));
    assert!(t.fmt.lines_h.is_empty() && t.fmt.lines_v.is_empty());
    let t = read(&all("nil"), row(""));
    assert!(matches!((t.fmt.edge_h(0, 0, 1, 2), t.fmt.edge_v(0, 1, 1, 2)), (Edge::None, Edge::None)));
    let t = read("", row(""));
    assert!(t.fmt.lines_h.is_empty(), "nichts gesagt");
}
