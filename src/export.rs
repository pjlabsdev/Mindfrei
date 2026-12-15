//! Export nach Markdown, OPML und SVG.

use crate::layout::{Dir, Layout};
use crate::mm::escape;
use crate::model::{Map, NodeId};
use crate::theme::{to_hex, Theme};

pub fn markdown(map: &Map) -> String {
    let mut s = format!("# {}\n\n", map.nodes[map.root].text.replace('\n', " "));
    fn walk(map: &Map, id: NodeId, level: usize, s: &mut String) {
        for &c in &map.nodes[id].children {
            let n = &map.nodes[c];
            let text = n.text.replace('\n', " ");
            let text = match &n.link {
                Some(l) => format!("[{text}]({l})"),
                None => text,
            };
            if level == 0 {
                s.push_str(&format!("## {text}\n\n"));
            } else {
                s.push_str(&"  ".repeat(level - 1));
                s.push_str(&format!("- {text}\n"));
            }
            if !n.note.is_empty() {
                let pad = if level == 0 { String::new() } else { "  ".repeat(level) };
                for l in n.note.lines() {
                    s.push_str(&format!("{pad}> {l}\n"));
                }
            }
            walk(map, c, level + 1, s);
            if level == 0 {
                s.push('\n');
            }
        }
    }
    walk(map, map.root, 0, &mut s);
    s
}

pub fn opml(map: &Map) -> String {
    let mut s = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<opml version=\"2.0\">\n<head><title>");
    s.push_str(&escape(&map.nodes[map.root].text));
    s.push_str("</title></head>\n<body>\n");
    fn walk(map: &Map, id: NodeId, d: usize, s: &mut String) {
        let n = &map.nodes[id];
        s.push_str(&"  ".repeat(d + 1));
        s.push_str(&format!("<outline text=\"{}\"", escape(&n.text)));
        if !n.note.is_empty() {
            s.push_str(&format!(" _note=\"{}\"", escape(&n.note)));
        }
        if n.children.is_empty() {
            s.push_str("/>\n");
        } else {
            s.push_str(">\n");
            for &c in &n.children {
                walk(map, c, d + 1, s);
            }
            s.push_str(&"  ".repeat(d + 1));
            s.push_str("</outline>\n");
        }
    }
    walk(map, map.root, 0, &mut s);
    s.push_str("</body>\n</opml>\n");
    s
}

/// SVG aus einem berechneten Layout. `lines` liefert die umbrochenen Textzeilen je Knoten.
pub fn svg(
    map: &Map,
    layout: &Layout,
    theme: &Theme,
    branch_color: &dyn Fn(NodeId) -> egui::Color32,
    lines: &dyn Fn(NodeId) -> Vec<String>,
    font_size: &dyn Fn(usize) -> f32,
) -> String {
    let m = 40.0;
    let b = layout.bounds;
    let (w, h) = (b.w + 2.0 * m, b.h + 2.0 * m);
    let ox = -b.x + m;
    let oy = -b.y + m;
    let mut s = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w:.0}\" height=\"{h:.0}\" viewBox=\"0 0 {w:.0} {h:.0}\" font-family=\"Helvetica, Arial, sans-serif\">\n"
    );
    s.push_str(&format!("<rect width=\"100%\" height=\"100%\" fill=\"{}\"/>\n", to_hex(theme.background)));

    // Kanten
    for p in &layout.placed {
        let Some(parent) = map.nodes[p.id].parent else { continue };
        let Some(pp) = layout.get(parent) else { continue };
        let (a, c) = crate::app::edge_points(pp, p);
        let col = to_hex(branch_color(p.id));
        let width = match p.depth {
            1 => 3.5,
            2 => 2.0,
            _ => 1.2,
        };
        let (x0, y0, x1, y1) = (a.0 + ox, a.1 + oy, c.0 + ox, c.1 + oy);
        let d = if p.dir == Dir::Down {
            let my = (y0 + y1) / 2.0;
            format!("M{x0:.1},{y0:.1} C{x0:.1},{my:.1} {x1:.1},{my:.1} {x1:.1},{y1:.1}")
        } else {
            let mx = (x0 + x1) / 2.0;
            format!("M{x0:.1},{y0:.1} C{mx:.1},{y0:.1} {mx:.1},{y1:.1} {x1:.1},{y1:.1}")
        };
        s.push_str(&format!(
            "<path d=\"{d}\" fill=\"none\" stroke=\"{col}\" stroke-width=\"{width}\" stroke-linecap=\"round\"/>\n"
        ));
    }

    // Knoten
    for p in &layout.placed {
        let n = &map.nodes[p.id];
        let r = p.rect;
        let (x, y) = (r.x + ox, r.y + oy);
        let fs = font_size(p.depth);
        let col = branch_color(p.id);
        let (fill, text_col, weight) = match p.depth {
            0 => (Some(theme.root_fill), theme.root_text, "bold"),
            1 => (Some(col), egui::Color32::WHITE, "bold"),
            _ => (n.background.as_deref().and_then(crate::theme::parse_hex), theme.text, if n.bold { "bold" } else { "normal" }),
        };
        if let Some(f) = fill {
            let rad = if p.depth == 0 { r.h / 2.0 } else { 8.0 };
            s.push_str(&format!(
                "<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{:.1}\" height=\"{:.1}\" rx=\"{rad:.1}\" fill=\"{}\"/>\n",
                r.w,
                r.h,
                to_hex(f)
            ));
        }
        if p.depth >= 2 {
            s.push_str(&format!(
                "<line x1=\"{x:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"{}\" stroke-width=\"1.2\"/>\n",
                y + r.h,
                x + r.w,
                y + r.h,
                to_hex(col)
            ));
        }
        let ls = lines(p.id);
        let lh = fs * 1.3;
        let total = lh * ls.len() as f32;
        let mut ty = y + (r.h - total) / 2.0 + fs;
        let (anchor, tx) = if p.depth <= 1 || p.dir == Dir::Down {
            ("middle", x + r.w / 2.0)
        } else if p.dir == Dir::Left {
            ("end", x + r.w - 6.0)
        } else {
            ("start", x + 6.0)
        };
        let tcol = if n.link.is_some() && p.depth >= 2 { theme.link } else { text_col };
        for l in ls {
            let t = escape(&l);
            let inner = match (&n.link, p.depth >= 2) {
                (Some(link), true) => format!("<a href=\"{}\">{t}</a>", escape(link)),
                _ => t,
            };
            s.push_str(&format!(
                "<text x=\"{tx:.1}\" y=\"{ty:.1}\" font-size=\"{fs:.1}\" font-weight=\"{weight}\" text-anchor=\"{anchor}\" fill=\"{}\">{inner}</text>\n",
                to_hex(tcol)
            ));
            ty += lh;
        }
    }
    s.push_str("</svg>\n");
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_outline() {
        let mut m = Map::new("Root");
        let a = m.add_child(m.root, "A");
        let a1 = m.add_child(a, "A1");
        m.nodes[a1].link = Some("https://x.y".into());
        m.add_child(a1, "A1a");
        let md = markdown(&m);
        assert!(md.contains("# Root"));
        assert!(md.contains("## A"));
        assert!(md.contains("- [A1](https://x.y)"));
        assert!(md.contains("  - A1a"));
        assert!(opml(&m).contains("<outline text=\"A1a\"/>"));
    }
}
