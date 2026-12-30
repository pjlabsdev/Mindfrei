//! Tabelle als HTML und als Word-Tabelle, mit Vorlage, Rahmen, Farben und Schrift.

use super::*;
use crate::mm::escape;

impl Table {
    pub fn html(&self) -> String {
        self.html_of(Merge { row: 0, col: 0, rows: self.rows(), cols: self.cols() })
    }

    /// Nur diese Zellen, so wie sie in der ganzen Tabelle aussehen.
    pub fn html_of(&self, a: Merge) -> String {
        let (rows, cols) = (self.rows(), self.cols());
        let (px, py) = self.fmt.padding();
        let css = |side: &str, e: Edge| match e {
            Edge::Theme => format!(";border-{side}:1px solid #ccc"),
            Edge::None => format!(";border-{side}:none"),
            Edge::Line(l) => format!(";border-{side}:{:.2}px {} {}", if l.kind == LineKind::Double { l.width.max(3.0) } else { l.width * 4.0 / 3.0 }, l.kind.id(), l.color),
        };
        let mut s = String::from("<table class=\"leaf\" style=\"border-collapse:collapse\">");
        for (r, row) in self.cells.iter().enumerate().skip(a.row).take(a.rows) {
            match self.fmt.height(r) {
                Some(h) => s.push_str(&format!("<tr style=\"height:{h}px\">")),
                None => s.push_str("<tr>"),
            }
            for (c, text) in row.iter().enumerate().skip(a.col).take(a.cols) {
                // verdeckte Zellen verbundener Bereiche fallen weg
                let Some((rs, cs)) = self.fmt.span(r, c) else { continue };
                let l = self.fmt.look(r, c, rows, cols);
                let tag = if r == 0 && self.fmt.options.header { "th" } else { "td" };
                let mut a = String::new();
                if rs > 1 {
                    a.push_str(&format!(" rowspan=\"{rs}\""));
                }
                if cs > 1 {
                    a.push_str(&format!(" colspan=\"{cs}\""));
                }
                let mut st = format!("padding:{py}px {px}px;text-align:{};vertical-align:{}", l.h.id(), l.v.id());
                st.push_str(&css("top", self.fmt.edge_h(r, c, rows, cols)));
                st.push_str(&css("bottom", self.fmt.edge_h(r + rs, c, rows, cols)));
                st.push_str(&css("left", self.fmt.edge_v(r, c, rows, cols)));
                st.push_str(&css("right", self.fmt.edge_v(r, c + cs, rows, cols)));
                st.push_str(if l.bold { ";font-weight:600" } else { ";font-weight:normal" });
                if l.italic {
                    st.push_str(";font-style:italic");
                }
                if l.underline || l.strike {
                    st.push_str(&format!(";text-decoration:{}", [(l.underline, "underline"), (l.strike, "line-through")].iter().filter(|x| x.0).map(|x| x.1).collect::<Vec<_>>().join(" ")));
                }
                if let Some(f) = l.fill {
                    st.push_str(&format!(";background:{}", hex(f)));
                }
                if let Some(f) = l.color {
                    st.push_str(&format!(";color:{}", hex(f)));
                }
                if let Some(z) = l.size {
                    st.push_str(&format!(";font-size:{z}pt"));
                }
                if l.turn != 0 {
                    st.push_str(if l.turn == 90 { ";writing-mode:vertical-rl" } else { ";writing-mode:sideways-lr" });
                }
                if let Some(w) = self.fmt.width(c).filter(|_| cs == 1) {
                    st.push_str(&format!(";width:{w}px"));
                }
                s.push_str(&format!("<{tag}{a} style=\"{st}\">{}</{tag}>", escape(text).replace("&#xa;", "<br>")));
            }
            s.push_str("</tr>");
        }
        s.push_str("</table>");
        s
    }

    /// Word-Tabelle (`w:tbl`) mit verbundenen Zellen, Schattierung, Rahmen und Ausrichtung. `indent`: Einzug in Zwanzigstel Punkt.
    pub fn docx(&self, indent: usize) -> String {
        let (rows, cols) = (self.rows(), self.cols());
        // Pixel in Zwanzigstel Punkt
        let twips = |px: f32| (px * 15.0).round() as i32;
        let side = |name: &str, e: Edge| match e {
            Edge::Theme => format!("<w:{name} w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"auto\"/>"),
            Edge::None => format!("<w:{name} w:val=\"nil\"/>"),
            Edge::Line(l) => {
                let kind = if l.kind == LineKind::Solid { "single" } else { l.kind.id() };
                format!("<w:{name} w:val=\"{kind}\" w:sz=\"{}\" w:space=\"0\" w:color=\"{}\"/>", (l.width * 8.0).round().clamp(2.0, 96.0) as u32, &l.color[1..])
            }
        };
        let (px, py) = self.fmt.padding();
        let mut s = String::from("<w:tbl><w:tblPr><w:tblW w:w=\"0\" w:type=\"auto\"/>");
        if let Some(a) = self.fmt.align {
            s.push_str(&format!("<w:jc w:val=\"{}\"/>", a.id()));
        }
        if indent > 0 {
            s.push_str(&format!("<w:tblInd w:w=\"{indent}\" w:type=\"dxa\"/>"));
        }
        s.push_str(&format!("<w:tblCellMar><w:top w:w=\"{0}\" w:type=\"dxa\"/><w:left w:w=\"{1}\" w:type=\"dxa\"/><w:bottom w:w=\"{0}\" w:type=\"dxa\"/><w:right w:w=\"{1}\" w:type=\"dxa\"/></w:tblCellMar></w:tblPr><w:tblGrid>", twips(py), twips(px)));
        for c in 0..cols {
            s.push_str(&format!("<w:gridCol w:w=\"{}\"/>", twips(self.fmt.width(c).unwrap_or((600.0 - indent as f32 / 15.0).max(60.0) / cols as f32))));
        }
        s.push_str("</w:tblGrid>");
        for r in 0..rows {
            s.push_str("<w:tr>");
            let mut pr = String::new();
            if let Some(h) = self.fmt.height(r) {
                pr.push_str(&format!("<w:trHeight w:val=\"{}\"/>", twips(h)));
            }
            if r == 0 && self.fmt.options.header {
                pr.push_str("<w:tblHeader/>");
            }
            if !pr.is_empty() {
                s.push_str(&format!("<w:trPr>{pr}</w:trPr>"));
            }
            let mut c = 0;
            while c < cols {
                let m = self.fmt.merge_at(r, c).unwrap_or(Merge { row: r, col: c, rows: 1, cols: 1 });
                let l = self.fmt.look(m.row, m.col, rows, cols);
                s.push_str("<w:tc><w:tcPr>");
                match self.fmt.width(c).filter(|_| m.cols == 1) {
                    Some(w) => s.push_str(&format!("<w:tcW w:w=\"{}\" w:type=\"dxa\"/>", twips(w))),
                    None => s.push_str("<w:tcW w:w=\"0\" w:type=\"auto\"/>"),
                }
                if m.cols > 1 {
                    s.push_str(&format!("<w:gridSpan w:val=\"{}\"/>", m.cols));
                }
                if m.rows > 1 {
                    s.push_str(if r == m.row { "<w:vMerge w:val=\"restart\"/>" } else { "<w:vMerge/>" });
                }
                s.push_str("<w:tcBorders>");
                if r == m.row {
                    s.push_str(&side("top", self.fmt.edge_h(r, c, rows, cols)));
                }
                s.push_str(&side("left", self.fmt.edge_v(r, c, rows, cols)));
                if r + 1 == m.row + m.rows {
                    s.push_str(&side("bottom", self.fmt.edge_h(r + 1, c, rows, cols)));
                }
                s.push_str(&side("right", self.fmt.edge_v(r, m.col + m.cols, rows, cols)));
                s.push_str("</w:tcBorders>");
                if let Some(f) = l.fill {
                    s.push_str(&format!("<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"{}\"/>", &hex(f)[1..]));
                }
                if l.turn != 0 {
                    s.push_str(&format!("<w:textDirection w:val=\"{}\"/>", if l.turn == 90 { "tbRl" } else { "btLr" }));
                }
                s.push_str(&format!("<w:vAlign w:val=\"{}\"/></w:tcPr>", if l.v == VAlign::Middle { "center" } else { l.v.id() }));
                let text = if r == m.row { self.cells[m.row][m.col].as_str() } else { "" };
                let mut run = String::new();
                if !l.bold && r == 0 && self.fmt.options.header {
                    run.push_str("<w:b w:val=\"0\"/>");
                }
                for (on, tag) in [(l.bold, "<w:b/>"), (l.italic, "<w:i/>"), (l.strike, "<w:strike/>")] {
                    if on {
                        run.push_str(tag);
                    }
                }
                if let Some(f) = l.color {
                    run.push_str(&format!("<w:color w:val=\"{}\"/>", &hex(f)[1..]));
                }
                if let Some(z) = l.size {
                    run.push_str(&format!("<w:sz w:val=\"{}\"/>", (z * 2.0).round() as u32));
                }
                if l.underline {
                    run.push_str("<w:u w:val=\"single\"/>");
                }
                for line in text.split('\n') {
                    s.push_str(&format!("<w:p><w:pPr><w:spacing w:after=\"0\"/><w:jc w:val=\"{}\"/></w:pPr><w:r><w:rPr>{run}</w:rPr><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>", l.h.id(), escape(line)));
                }
                s.push_str("</w:tc>");
                c = m.col + m.cols;
            }
            s.push_str("</w:tr>");
        }
        s.push_str("</w:tbl>");
        s
    }
}
