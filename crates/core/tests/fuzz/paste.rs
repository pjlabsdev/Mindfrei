//! Zufälliges HTML aus der Zwischenablage, wie es Word, Excel, LibreOffice und Browser schreiben:
//! Jedes Wort kommt an, und beschädigtes HTML bringt nichts zum Absturz.

use super::*;

/// Inhalt als HTML und als Text, wie ihn ein Programm nebeneinander anbietet.
struct Made {
    html: String,
    text: String,
    words: Vec<String>,
}

impl Made {
    fn word(&mut self, r: &mut R) -> String {
        let w = format!("wort{}", self.words.len());
        self.words.push(w.clone());
        let t = [format!("{w} &amp; mehr"), format!("<b>{w}</b>"), format!("<span style='color:#c00000;mso-list:Ignore'>{w}</span>"), format!("<a href=\"https://a.b/?x=1&amp;y=2\">{w}</a>"), format!("{w}<br>zweite"), format!("<font color=red size=5>{w}</font>"), format!("<o:p>{w}</o:p>"), format!("&nbsp;{w}&#160;"), w.clone()][r.u(9)].clone();
        t
    }

    fn plain(&mut self, level: usize, cell: bool) {
        let w = self.words.last().cloned().unwrap_or_default();
        self.text.push_str(&if cell { format!("{w}\t") } else { format!("{}{w}\n", "\t".repeat(level)) });
    }

    fn list(&mut self, r: &mut R, level: usize) {
        let tag = ["ul", "ol"][r.u(2)];
        self.html.push_str(&format!("<{tag}>"));
        for _ in 0..1 + r.u(3) {
            let w = self.word(r);
            let p = r.u(3) == 0;
            self.html.push_str(&if p { format!("<li><p>{w}</p>") } else { format!("<li class=x data-level='1'>{w}") });
            self.plain(level, false);
            if level < 4 && r.u(3) == 0 {
                self.list(r, level + 1);
            }
            if r.u(4) > 0 {
                self.html.push_str("</li>\r\n");
            }
        }
        self.html.push_str(&format!("</{tag}>"));
    }

    fn table(&mut self, r: &mut R) {
        self.html.push_str("<table border=0 cellpadding=0><col width=64 span=3>");
        for _ in 0..1 + r.u(4) {
            self.html.push_str("<tr height=20>");
            for _ in 0..1 + r.u(3) {
                let w = self.word(r);
                let span = ["", " colspan=2", " rowspan=2", " colspan=\"0\"", " rowspan=99999"][r.u(5)];
                self.html.push_str(&format!("<td{span} class=xl65 style='background:#ffff00'>{w}</td>"));
                self.plain(0, true);
            }
            self.html.push_str("</tr>");
            self.text.push('\n');
        }
        self.html.push_str("</table>");
    }
}

fn made(r: &mut R, tables: bool) -> Made {
    let mut m = Made { html: String::new(), text: String::new(), words: Vec::new() };
    m.html.push_str(["", "<html xmlns:o=\"urn:x\"><head><style><!-- p {color:red} --></style></head><body lang=DE>\r\n<!--StartFragment-->", "<meta charset='utf-8'>"][r.u(3)]);
    for _ in 0..1 + r.u(5) {
        match r.u(5) {
            0 => m.list(r, 0),
            1 => {
                let h = 1 + r.u(6);
                let w = m.word(r);
                m.html.push_str(&format!("<h{h}>{w}</h{h}>"));
                m.plain(0, false);
            }
            2 => {
                let w = m.word(r);
                m.html.push_str(&format!("<p class=MsoListParagraph style='text-indent:-18.0pt;mso-list:l0 level{} lfo1'><![if !supportLists]><span>·&nbsp;</span><![endif]>{w}</p>", 1 + r.u(4)));
                m.plain(0, false);
            }
            3 if tables => m.table(r),
            _ => {
                let w = m.word(r);
                m.html.push_str(&format!("<div>{w}</div>"));
                m.plain(0, false);
            }
        }
    }
    m
}

fn paste(text: &str, html: &str, as_: Option<&str>) -> Option<String> {
    let mut s = Session::default();
    let root = s.map.root;
    let before = format!("{:?}", s.map.nodes[root].children);
    let mut p = json!({"id": root, "text": text, "html": html, "format": true});
    if let Some(a) = as_ {
        p["as"] = json!(a);
    }
    s.execute("edit.paste", p).ok()?;
    let all = format!("{:?}", s.map.nodes);
    s.map.check_depth().unwrap();
    s.execute("edit.undo", json!({})).unwrap();
    assert_eq!(format!("{:?}", s.map.nodes[root].children), before);
    Some(all)
}

#[test]
fn pasted_html_keeps_every_word() {
    let (first, count) = (setting("FUZZ_SEED", 1), setting("FUZZ_COUNT", 400));
    let mut bad = Vec::new();
    for seed in first..first + count {
        let mut r = R(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let m = made(&mut r, seed % 2 == 0);
        for as_ in [None, Some("outline"), Some("one"), Some("table")] {
            let Some(all) = paste(&m.text, &m.html, as_) else { continue };
            let lost: Vec<&String> = m.words.iter().filter(|w| !all.split(|c: char| !c.is_alphanumeric()).any(|t| t.trim_start_matches(['n', 't']) == w.as_str() || t == w.as_str())).collect();
            if !lost.is_empty() {
                bad.push(format!("{seed} {as_:?}: {lost:?} fehlen\n  {:?}\n  {:?}", m.html, m.text));
            }
        }
        // beschädigt: etwas fehlt, steht doppelt oder bricht mitten in einer Marke ab
        let mut h: Vec<char> = m.html.chars().collect();
        for _ in 0..1 + r.u(6) {
            let (a, n) = (r.u(h.len()), r.u(12));
            match r.u(4) {
                0 => drop(h.drain(a..(a + n).min(h.len()))),
                1 => h.truncate(a.max(1)),
                2 => h.insert(a, ['<', '>', '"', '\'', '&', ';', 'ß', '\u{0}'][r.u(8)]),
                _ => {
                    let part: Vec<char> = h[a..(a + n * 4).min(h.len())].to_vec();
                    h.splice(a..a, part);
                }
            }
        }
        let h: String = h.into_iter().collect();
        for as_ in [None, Some("table")] {
            paste(&m.text, &h, as_);
        }
    }
    assert!(bad.is_empty(), "{} Funde:\n{}", bad.len(), bad.iter().take(6).cloned().collect::<Vec<_>>().join("\n"));
}
