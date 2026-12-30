use super::*;
use crate::engine::Session;

fn look(t: &Table, r: usize, c: usize) -> crate::table::Look {
    t.fmt.look(r, c, t.rows(), t.cols())
}

/// So legt Word eine Tabelle ab.
#[test]
fn cells_from_word_keep_their_format() {
    let td = |more: &str, inner: &str| format!("<td width=200 valign=top {more}>{inner}</td>");
    let html = format!(
        "<html xmlns:o=\"urn:schemas-microsoft-com:office:office\"><head><style><!-- /* Style */\r\n p.MsoNormal, li.MsoNormal {{margin:0cm; font-size:12.0pt;}} table.MsoTableGrid {{border:none}} --></style></head><body lang=DE><!--StartFragment-->\
<table class=MsoTableGrid border=1 style='border-collapse:collapse'><tr>{}{}</tr><tr>{}{}</tr><tr>{}</tr></table><p class=MsoNormal><o:p>&nbsp;</o:p></p><!--EndFragment--></body></html>",
        td("style='background:#156082'", "<p class=MsoNormal><b><span style='color:white'>Posten<o:p></o:p></span></b></p>"),
        td("colspan=2 style='background:#156082'", "<p class=MsoNormal align=center style='text-align:center'><b><span style='color:white'>Kosten &amp;\r\nmehr</span></b></p>"),
        td("rowspan=2 style='background:#D9D9D9'", "<p class=MsoNormal>erste</p><p class=MsoNormal>zweite</p>"),
        td("", "<p class=MsoNormal align=right style='text-align:right'><i><span style='font-size:18.0pt;color:#C00000'>120</span></i></p>"),
        td("", "<p class=MsoNormal>Ein <b>Wort</b></p>"),
    );
    let t = html_table(&html).unwrap();
    assert_eq!(t.cells, [["Posten", "Kosten & mehr", ""], ["erste\nzweite", "120", ""], ["", "Ein Wort", ""]]);
    assert_eq!((t.fmt.span(0, 1), t.fmt.span(1, 0)), (Some((1, 2)), Some((2, 1))));
    assert!(t.fmt.options.header);
    let head = look(&t, 0, 1);
    assert_eq!((head.bold, head.h, head.fill, head.color), (true, HAlign::Center, Some([0x15, 0x60, 0x82]), Some([255; 3])));
    assert_eq!((look(&t, 1, 0).fill, look(&t, 1, 0).h), (Some([0xd9; 3]), HAlign::Left));
    let n = look(&t, 1, 1);
    assert_eq!((n.italic, n.size, n.color, n.h), (true, Some(18.0), Some([0xc0, 0, 0]), HAlign::Right));
    assert!(!t.fmt.cells.contains_key(&(2, 1)));
}

/// Excel schreibt das Format in Klassen und lässt die Schlussmarken stehen, wo sie stören.
#[test]
fn cells_from_excel_keep_their_format() {
    let html = "<html><head><style>\r\n<!--table\r\n\t{mso-displayed-decimal-separator:\"\\,\";}\r\ntd\r\n\t{color:black; font-size:11.0pt; font-weight:400; font-family:\"Aptos Narrow\", sans-serif; text-align:general; vertical-align:bottom;}\r\n.xl65\r\n\t{font-weight:700; text-align:center; background:#FFC000;}\r\n.xl66\r\n\t{color:red; font-size:14.0pt;}\r\n--></style></head><body>\
<table border=0><!--StartFragment--> <col width=80 span=2><tr height=20><td class=xl65>Name</td><td class=xl65>Preis</td></tr><tr><td>Holz</td><td class=xl66 align=right>12,50 \u{20ac}</td></tr><!--EndFragment--><![if supportMisalignedColumns]><tr height=0 style='display:none'><td width=80></td></tr><![endif]></table></body></html>";
    let t = html_table(html).unwrap();
    assert_eq!(t.cells, [["Name", "Preis"], ["Holz", "12,50 €"]]);
    let (a, b, c) = (look(&t, 0, 0), look(&t, 1, 1), look(&t, 1, 0));
    assert_eq!((a.bold, a.h, a.fill, a.size), (true, HAlign::Center, Some([255, 0xc0, 0]), None));
    assert_eq!((b.bold, b.color, b.size, b.h), (false, Some([255, 0, 0]), Some(14.0), HAlign::Right));
    assert_eq!((c.bold, c.color, c.size, c.h, c.fill), (false, None, None, HAlign::Left, None));
}

#[test]
fn a_table_from_a_browser() {
    let t = html_table("<table><tr bgcolor=silver><th>A<th>B<tr><td>1<td style=\"background-color:#ffffff\">2</table>").unwrap();
    assert_eq!(t.cells, [["A", "B"], ["1", "2"]]);
    assert_eq!((look(&t, 0, 0).bold, look(&t, 0, 0).h, look(&t, 0, 0).fill), (true, HAlign::Center, Some([192; 3])));
    assert_eq!(t.fmt.fill(1, 1), None);
    // LibreOffice
    let t = html_table("<style>p { text-align: left }</style><table><tr><td><p align=\"right\">1</p></td><td align=center><p>2</p></td></tr></table>").unwrap();
    assert_eq!((look(&t, 0, 0).h, look(&t, 0, 1).h), (HAlign::Right, HAlign::Center));
    // mehr als eine Tabelle, Text daneben oder etwas Kaputtes
    for html in ["<table><tr><td>a</table><table><tr><td>b</table>", "Text<table><tr><td>a</table>", "<table><tr><td>a</table>Text", "<table></table>", "<td>a", "", "<\u{e4}"] {
        assert!(html_table(html).is_none(), "{html}");
    }
    html_table("<table><tr><td colspan=99 rowspan=999999>a<tr><td rowspan=0>b<\u{e4}");
}

#[test]
fn pasting_uses_the_format_only_when_wanted() {
    let html = "<table><tr><td><b>a</b></td><td align=right>b</td></tr></table>";
    let paste = |format: bool| {
        let mut s = Session::new(Map::new("Plan"));
        s.execute("edit.paste", serde_json::json!({"text": "a\tb", "as": "table", "html": html, "format": format})).unwrap();
        Table::of(&s.map.nodes[s.sel]).unwrap()
    };
    assert_eq!(look(&paste(true), 0, 1).h, HAlign::Right);
    // zwei Absätze in einer Zelle sehen im Text aus wie zwei Zeilen
    let word = "<table><tr><td><p>a</p><p>b</p></td><td><p>c</p></td></tr></table>";
    assert!(is_table("a\nb\tc", Some(word)) && !is_table("a\nb\tc", None));
    assert!(!is_table("a", Some("<table><tr><td>a</td></tr></table>")));
    let plain = paste(false);
    assert!(plain.fmt.is_empty() && plain.cells == [["a", "b"]]);
}

/// Die Zwischenablage kann mitten im Text enden.
#[test]
fn a_cut_off_clipboard_does_no_harm() {
    let html = "<style>td{color:röd}.x{text-align:right}</style><table><tr bgcolor='#ä'><td class=x colspan=\"2\" style=\"background:rgb(1,2,3)\">ü&nbsp;&amp;<b>x</b></td><!-- ß --></tr></table><ä";
    for (i, _) in html.char_indices() {
        for cut in [&html[..i], &html[i..]] {
            html_table(cut);
            is_list("a", Some(&format!("<ul><li>a{cut}")));
        }
    }
    is_list("a", Some("<ul><li>a<ä"));
}

#[test]
fn borders_come_along() {
    use crate::table::{Edge, LineKind};
    let t = html_table("<style>td{border:none}.a{border-bottom:1.5pt solid #c00000}</style><table><tr><td class=a>a</td><td class=a>b</td></tr><tr><td>1</td><td>2</td></tr></table>").unwrap();
    assert!(matches!(t.fmt.edge_h(1, 1, 2, 2), Edge::Line(l) if (l.kind, l.width, l.color.as_str()) == (LineKind::Solid, 1.5, "#c00000")));
    assert!(matches!(t.fmt.edge_v(0, 1, 2, 2), Edge::None));
    // ohne eine einzige Linie, und mit dem gewöhnlichen Gitter aus Word, gilt das Design
    for style in ["border:none", "border:solid windowtext 1.0pt"] {
        let t = html_table(&format!("<table><tr><td style='{style}'>a</td><td style='{style}'>b</td></tr></table>")).unwrap();
        assert!(t.fmt.lines_h.is_empty() && t.fmt.lines_v.is_empty(), "{style}");
    }
}
