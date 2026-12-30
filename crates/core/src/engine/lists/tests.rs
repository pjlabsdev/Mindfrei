use super::*;
use crate::engine::clip::parse_outline;
use crate::engine::Session;
use serde_json::json;

/// Gliederung mit einem Punkt je Ebene vor dem Text.
fn shape(maps: &[Map]) -> Vec<String> {
    maps.iter().flat_map(|m| m.preorder().into_iter().map(|i| ".".repeat(m.depth(i)) + &m.nodes[i].text)).collect()
}

fn text(t: &str) -> Vec<String> {
    shape(&parse_outline(t))
}

fn html(t: &str) -> Vec<String> {
    shape(&grow(from_html(t).expect("keine Liste")))
}

#[test]
fn text_of_a_word_list_keeps_its_levels() {
    assert_eq!(text("•\tEins\no\tZwei\n§\tDrei\no\tVier\n•\tFünf"), ["Eins", ".Zwei", "..Drei", ".Vier", "Fünf"]);
    assert_eq!(text("1.\tEins\na.\tZwei\ni.\tDrei\nii.\tVier\nb.\tFünf\n2.\tSechs"), ["Eins", ".Zwei", "..Drei", "..Vier", ".Fünf", "Sechs"]);
    assert_eq!(text("1.\tEins\n1.1.\tZwei\n1.1.1.\tDrei\n1.2\tVier\n2.\tFünf"), ["Eins", ".Zwei", "..Drei", ".Vier", "Fünf"]);
    assert_eq!(text("h)\tacht\ni)\tneun\nj)\tzehn"), ["acht", "neun", "zehn"], "i folgt auf h");
    assert_eq!(text("\u{b7}\tEins\n\u{f0a7}\tZwei"), ["Eins", ".Zwei"], "Zeichen aus Symbolschriften");
}

#[test]
fn text_around_a_list_and_own_indents_stay() {
    assert_eq!(text("Einkauf\n•\tMilch\no\tfrisch\nFertig\n•\tBrot"), ["Einkauf", "Milch", ".frisch", "Fertig", "Brot"]);
    assert_eq!(text("•\tEins\n    •\tZwei\n•\tDrei"), ["Eins", ".Zwei", "Drei"]);
    assert_eq!(text("•\tEins\n•\t\n•\tDrei"), ["Eins", "Drei"], "leere Punkte entfallen");
}

#[test]
fn other_text_is_no_list() {
    for t in ["1.5\t2.5\n3.5\t4.5", "Name\tAlter\nAnna\t5", "Plan\n\tA\n\t\tB", "a\tb\nc\td", "1\t2", "o\t3\nx\t4", "•\tx\ty\n•\tz\tw", "usw.\tEnde", "o nein", ""] {
        assert_eq!(from_text(t), None, "{t:?}");
    }
    assert_eq!(text("Ziele\n  Umsatz\n- Risiken"), ["Ziele", ".Umsatz", "Risiken"]);
}

/// So legt Word unter Windows eine Liste in die Zwischenablage (gekürzt).
const WORD: &str = "<html xmlns:o=\"urn:schemas-microsoft-com:office:office\"><head><title>x</title><style><!-- /* Font > */ p.MsoNormal {margin:0} --></style></head><body lang=DE>\r\n<!--StartFragment-->\r\n\
<p class=MsoListParagraphCxSpFirst style='text-indent:-18.0pt;mso-list:l0 level1 lfo1'><![if !supportLists]><span style='font-family:Symbol'><span style='mso-list:Ignore'>·<span>&nbsp;&nbsp;&nbsp; </span></span></span><![endif]>Eins mit <b>fettem</b>\r\nWort<o:p></o:p></p>\r\n\
<p class=MsoListParagraphCxSpMiddle style='margin-left:72.0pt;mso-list:l0 level2 lfo1'><![if !supportLists]><span><span style='mso-list:Ignore'>o<span>&nbsp; </span></span></span><![endif]>Zwei &amp; mehr<o:p></o:p></p>\r\n\
<p class=MsoListParagraphCxSpMiddle style='mso-list:l0 level3 lfo1'><!--[if !supportLists]--><span>§</span><!--[endif]-->Drei</p>\r\n\
<p class=MsoListParagraphCxSpLast style='mso-list:l0 level1 lfo1'><![if !supportLists]>·<![endif]><a href=\"https://example.org/?a=1&amp;b=2\">Vier</a></p>\r\n<p class=MsoNormal><o:p>&nbsp;</o:p></p><!--EndFragment--></body></html>";

#[test]
fn html_from_word() {
    assert_eq!(html(WORD), ["Eins mit fettem Wort", ".Zwei & mehr", "..Drei", "Vier"]);
    assert_eq!(from_html(WORD).unwrap()[3].link.as_deref(), Some("https://example.org/?a=1&b=2"));
}

#[test]
fn html_from_other_programs() {
    // Google Docs setzt die innere Liste neben den Punkt, LibreOffice in ihn hinein
    assert_eq!(html("<ul><li><p>Eins</p></li><ul><li><p>Zwei</p></li></ul><li><p>Drei</p></li></ul>"), ["Eins", ".Zwei", "Drei"]);
    assert_eq!(html("<ol><li><p>Eins</p>\n<ol><li><p>Zwei</p></li></ol></li><li><p>Drei</p><p>zweiter Absatz</p></li></ol>"), ["Eins", ".Zwei", "Drei\nzweiter Absatz"]);
    assert_eq!(html("<h1>Titel</h1><p>Satz</p><h2>Teil</h2><ul><li>a<br>b<ul><li>c</ul></ul>"), ["Titel", ".Satz", ".Teil", "..a\nb", "...c"]);
    assert_eq!(html("<h2>A</h2><p>a</p><h4>B</h4><p>b</p><h2>C</h2>"), ["A", ".a", ".B", "..b", "C"]);
    let own = crate::engine::outline_html(&[crate::engine::Clip::copy(parse_outline("A\n  B\n    C").remove(0))]).unwrap();
    assert_eq!(html(&own), ["A", ".B", "..C"]);
}

#[test]
fn html_without_a_list_is_left_to_the_text() {
    for t in ["<p>nur</p><p>Absätze</p>", "<table><tr><td>1</td></tr></table>", "<ul><li><table><td>x</td></table></li></ul>", "", "<", "<!--", "<li", "<ul></ul>", "<li>"] {
        assert_eq!(from_html(t), None, "{t:?}");
    }
    // unvollständige und tiefe Marken
    assert!(from_html(&"<ul><li>x".repeat(3000)).unwrap().iter().all(|l| l.indent < DEEPEST));
    assert!(from_html("<li>ä<a href=>b</li><p style='mso-list:l0 level'>ü").is_some());
}

#[test]
fn pasting_takes_the_levels_from_html() {
    let mut s = Session::new(Map::new("Plan"));
    let text = "·\tEins\n·\tZwei";
    s.execute("edit.paste", json!({"text": text, "html": "<ul><li>Eins<ul><li>Zwei</ul></ul>"})).unwrap();
    assert_eq!(shape(std::slice::from_ref(&s.map)), ["Plan", ".Eins", "..Zwei"]);
    s.execute("edit.undo", json!({})).unwrap();
    s.execute("edit.paste", json!({"text": text, "html": "<p>ohne Liste</p>"})).unwrap();
    assert_eq!(shape(std::slice::from_ref(&s.map)), ["Plan", ".Eins", ".Zwei"]);
}

#[test]
fn invisible_signs_make_no_topic() {
    let lines = from_html("\u{feff}<ul><li>Eins</li>\u{200b}</ul></html>\0").unwrap();
    assert_eq!(lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["Eins"]);
}

#[test]
fn a_numbered_list_is_no_table() {
    assert!(is_list("1.\tEins\n2.\tZwei", None));
    assert!(!is_list("1.\tEins\n2.\tZwei", Some("<TABLE><tr><td>1.</td></tr></TABLE>")));
    assert!(!is_list("Name\tPreis\n1.\tApfel", None));
}

/// So legt Word eine Liste und Absätze ab: Fett, Farbe und Größe gelten für das Thema, wenn die ganze
/// Zeile so ist.
#[test]
fn formatting_from_word_is_kept() {
    use crate::look::{underline, Underline};
    let html = "<html xmlns:o=\"urn:schemas-microsoft-com:office:office\"><head><style><!-- p.MsoNormal, li.MsoNormal {margin:0cm; font-size:12.0pt; font-family:\"Aptos\",sans-serif;} --></style></head><body>\
<p class=MsoNormal><b><span style='color:red'>Alles rot</span></b></p>\
<p class=MsoNormal>Nur ein <b>Wort</b> fett</p>\
<p class=MsoNormal><u style='text-underline:double'><i>Doppelt</i></u></p>\
<p class=MsoNormal><span style='font-size:18.0pt;font-family:\"Arial\",sans-serif;color:black'>Gro\u{df}</span></p>\
<p class=MsoNormal><s><span style='background:yellow;mso-highlight:yellow'>Weg</span></s><o:p></o:p></p>\
<p class=MsoNormal><span style='font-variant:small-caps'><s style='text-line-through:double'>Klein</s></span></p>\
<p class=MsoNormal><span style='text-transform:uppercase'>Alle</span></p></body></html>";
    let text = "Alles rot\r\nNur ein Wort fett\r\nDoppelt\r\nGroß\r\nWeg\r\nKlein\r\nAlle";
    let mut s = Session::new(Map::new("Plan"));
    s.execute("edit.paste", json!({"text": text, "html": html})).unwrap();
    let ids = s.map.nodes[s.map.root].children.clone();
    assert_eq!(ids.len(), 7);
    let n = |i: usize| &s.map.nodes[ids[i]];
    assert!(n(0).bold && n(0).text_color.as_deref() == Some("#ff0000"));
    assert!(!n(1).bold && n(1).text == "Nur ein Wort fett");
    assert!(n(2).italic && underline(n(2)) == Some(Underline::Double));
    assert_eq!((n(3).font_scale, n(3).font.as_deref(), n(3).text_color.as_deref()), (Some(1.5), Some("Arial"), None));
    assert!(n(4).strike && n(4).background.as_deref() == Some("#ffff00") && !n(4).bold);
    use crate::look::{caps, strike, Caps, Strike};
    assert_eq!([4, 5, 6].map(|i| (caps(n(i)), strike(n(i)))), [(None, Some(Strike::Single)), (Some(Caps::Small), Some(Strike::Double)), (Some(Caps::All), None)]);
}

#[test]
fn formatting_from_a_list_and_a_web_page() {
    let one = |html: &str| {
        let r = grow_html("", html, true);
        r.iter().flat_map(|m| m.preorder().into_iter().map(|i| m.nodes[i].clone()).collect::<Vec<_>>()).collect::<Vec<_>>()
    };
    // Schrift und Größe des Grundtexts stehen im Browser an jeder Stelle und sind keine Einstellung
    let span = |t: &str, more: &str| format!("<li style=\"font-family: Arial, sans-serif; font-size: 16px; color: rgb(32, 33, 34); {more}\">{t}</li>");
    let v = one(&format!("<ul>{}{}{}</ul>", span("Eins", ""), span("Zwei", "font-weight: 700"), span("Drei", "color: rgb(200, 30, 30); font-size: 24px")));
    assert!(v.iter().all(|n| n.font.is_none()));
    assert!(v[0] == Map::new("Eins").nodes[0] || v[0].font_scale.is_none() && v[0].text_color.is_none() && !v[0].bold);
    assert!(v[1].bold && !v[2].bold);
    assert_eq!((v[2].text_color.as_deref(), v[2].font_scale), (Some("#c81e1e"), Some(1.5)));
    // Links sind blau und unterstrichen, Überschriften fett: das macht die Map selbst
    let v = one("<h1 style='font-weight:bold;font-size:32px'>Titel</h1><ul><li><a href='https://example.org' style='color:blue'><u>Link</u></a><li><b>fett<li>nicht mehr</ul>");
    assert!(!v[0].bold && v[0].font_scale.is_none());
    assert!(v[1].link.is_some() && v[1].text_color.is_none());
    assert!(v[2].bold && !v[3].bold, "ein Punkt ohne Schlussmarke endet mit dem nächsten");
}

/// Passt das HTML nicht zum Text, gilt der Text.
#[test]
fn formatting_never_changes_the_text() {
    for html in ["<p><b>Eins</b></p>", "<b>", "<p style='color:#zz;font-size:-3pt;font-weight:'>Eins</p><p>Zwei</p>", "<p style=\"color:rgb(1)\">Eins<p>Zwei", "<p style='color:#é1;'>Eins"] {
        let r = grow_html("Eins\nZwei", html, true);
        assert_eq!(r.iter().map(|m| m.nodes[0].text.as_str()).collect::<Vec<_>>(), ["Eins", "Zwei"], "{html}");
        assert!(r.iter().all(|m| m.nodes[0].text_color.is_none() && !m.nodes[0].bold), "{html}");
    }
}

/// Eine einzelne Zeile: Schrift und Größe zählen nur, wenn Word sie von „Standard“ abhebt.
#[test]
fn one_line_keeps_what_differs_from_the_normal_style() {
    let html = |size: &str, font: &str| format!("<html xmlns:o=\"urn:schemas-microsoft-com:office:office\"><head><style>p.MsoNormal, li.MsoNormal {{font-size:12.0pt;font-family:\"Arial\",sans-serif;}}</style></head><body><!--StartFragment--><b><span style='font-size:{size};font-family:\"{font}\",serif'>Eins</span></b><!--EndFragment--></body></html>");
    let one = |h: &str, format| grow_html("Eins", h, format).remove(0).nodes[0].clone();
    let n = one(&html("12.0pt", "Arial"), true);
    assert!(n.bold && n.font.is_none() && n.font_scale.is_none());
    let n = one(&html("24.0pt", "Times New Roman"), true);
    assert_eq!((n.font.as_deref(), n.font_scale), (Some("Times New Roman"), Some(2.0)));
    assert!(!one(&html("24.0pt", "Arial"), false).bold, "ohne Formatierung");
    // im Browser ist die Größe die der Webseite
    let n = one("<meta charset='utf-8'><span style=\"font-size: 14px; font-family: Arial; font-style: italic\">Eins</span>", true);
    assert!(n.italic && n.font.is_none() && n.font_scale.is_none());
}

/// Kopierte Punkte bringen Farben, Schrift und Größe mit, und sie lassen sich genauso wieder lesen.
#[test]
fn copied_topics_carry_colors_font_and_size() {
    let mut m = parse_outline("A\n  B\n    C\n  D").remove(0);
    let at = |m: &Map, t: &str| m.nodes.iter().position(|n| n.text == t).unwrap();
    let (b, c, d) = (at(&m, "B"), at(&m, "C"), at(&m, "D"));
    m.nodes[b].text_color = Some("#c00000".into());
    m.nodes[b].font = Some("Lato".into());
    m.nodes[b].font_scale = Some(1.5);
    m.nodes[c].background = Some("#1f3a93".into());
    m.nodes[d].text_color = Some("#ffffff".into());
    let html = crate::engine::outline_html(&[crate::engine::Clip::copy(m)]).unwrap();
    assert!(html.contains("<span style=\"color:#C00000;font-family:'Lato',sans-serif;font-size:18pt\">B</span>"), "{html}");
    // auf dunkler Füllung ist die Schrift hell, Weiß auf Weiß gibt es nicht
    assert!(html.contains("<span style=\"color:#FFFFFF;background:#1F3A93\">C</span>") && html.contains("<li>D</li>"), "{html}");
    let back = grow(from_html(&html).unwrap()).remove(0);
    let n = &back.nodes[at(&back, "B")];
    assert_eq!((n.text_color.as_deref(), n.font.as_deref(), n.font_scale), (Some("#c00000"), Some("Lato"), Some(1.5)));
    assert_eq!(back.nodes[at(&back, "C")].background.as_deref(), Some("#1f3a93"));
}
