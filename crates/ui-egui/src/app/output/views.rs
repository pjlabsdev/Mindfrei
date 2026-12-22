//! Gantt, Gliederung und Kanban auf Papier: Die Ansicht zeichnet sich in einem Fenster ohne
//! Bildschirm, daraus wird SVG, bei PDF und Druck auf Blätter verteilt.

use super::*;
use crate::export::{Selection, View as Shown};
use crate::page::{Orientation, PageSetup, Sheets};

/// Eine Ansicht wird gerade für Export oder Druck gezeichnet. Sie lässt dann Knöpfe, Auswahl und
/// Hervorhebungen weg und meldet, was sie gezeichnet hat.
#[derive(Clone, Default)]
pub(crate) struct PaperView {
    /// Zeitraum des Gantt-Diagramms (Tagnummern, einschließlich)
    pub from: Option<i64>,
    pub to: Option<i64>,
    /// Rückmeldung: belegte Fläche
    pub area: Option<Rect>,
    /// Rückmeldung: Unterkante des Kopfs, der auf jedem Blatt wiederkehrt
    pub head: Option<f32>,
    /// Rückmeldung: Oberkanten der Zeilen; nur dort wird umgebrochen
    pub breaks: Vec<f32>,
}

thread_local! {
    static ON_PAPER: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Zeichnet dieser Thread gerade für Papier? Dann gelten immer die hellen Farben.
pub(crate) fn on_paper() -> bool {
    ON_PAPER.with(|c| c.get())
}

/// Gezeichnete Ansicht: SVG-Stücke mit ihrer Fläche.
struct Captured {
    shapes: Vec<(Rect, String)>,
    area: Rect,
    /// Höhe des Kopfs ab Oberkante
    head: f32,
    breaks: Vec<f32>,
}

/// Breite einer Ansicht für Bilder (Punkte)
const IMAGE_WIDTH: f32 = 1500.0;
const IMAGE_MARGIN: f32 = 24.0;

/// Verkleinerung auf Papier bei Maßstab 1:1, damit die Schrift etwa 8–10 pt groß ist.
fn paper_scale(v: Shown) -> f32 {
    match v {
        Shown::Outline => 0.75,
        _ => 0.65,
    }
}

impl Mindfrei {
    fn capture(&mut self, sel: &Selection, width: f32) -> Captured {
        let ctx = self.ctx.clone().unwrap_or_default();
        // feiner setzen als am Bildschirm, damit die Lage der Buchstaben kaum gerundet ist
        ctx.set_pixels_per_point(2.0);
        let day = |d: &Option<String>| d.as_deref().and_then(crate::more::day_number);
        let mut size = vec2(width, 2000.0);
        self.gantt = GanttShow { today: sel.timeline.today, year: sel.timeline.year, weeks: sel.timeline.weeks, ..self.gantt };
        self.outline_narrow = false;
        let before = ON_PAPER.with(|c| c.replace(true));
        self.apply_style(&ctx);
        let mut done = PaperView::default();
        let mut drawn = Vec::new();
        // passt die Ansicht nicht ins Fenster, noch einmal mit genug Platz
        for _ in 0..3 {
            for _ in 0..2 {
                self.paper = Some(PaperView { from: day(&sel.from), to: day(&sel.to), ..Default::default() });
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), ..Default::default() };
                let mut out = ctx.run_ui(input, |ui| {
                    egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| match sel.view {
                        Shown::Map => {}
                        Shown::Gantt => self.gantt_view(ui),
                        Shown::Outline => self.outline_view(ui),
                        Shown::Kanban => self.kanban_view(ui),
                    });
                });
                out.textures_delta.clear();
                drawn = out.shapes;
            }
            done = self.paper.take().unwrap_or_default();
            let need = done.area.map_or(Vec2::ZERO, |a| a.max.to_vec2() + vec2(40.0, 40.0));
            if need.x <= size.x + 0.5 && need.y <= size.y + 0.5 {
                break;
            }
            size = size.max(need);
        }
        ON_PAPER.with(|c| c.set(before));
        let area = done.area.unwrap_or(Rect::from_min_size(Pos2::ZERO, vec2(100.0, 40.0)));
        let mut shapes = Vec::new();
        for c in &drawn {
            // Flächen hinter der ganzen Ansicht sind Oberfläche, nicht Inhalt
            let r = c.shape.visual_bounding_rect();
            if r.is_finite() && r.width() >= size.x - 40.0 && r.height() >= size.y - 40.0 {
                continue;
            }
            shapes::push(&c.shape, &mut shapes);
        }
        shapes.retain(|(r, _)| r.intersects(area));
        Captured { shapes, area, head: done.head.map_or(0.0, |y| y - area.top()), breaks: done.breaks }
    }

    /// Hat die aktuelle Seite etwas für diese Ansicht?
    fn shows_something(&self, sel: &Selection) -> bool {
        sel.view != Shown::Gantt || self.s.map.preorder().into_iter().any(|id| sel.in_range(&self.s.map, id))
    }

    /// Die gewählte Ansicht jeder Seite als SVG: `paged` auf Blättern, sonst ein Bild je Seite.
    pub(super) fn view_svgs(&mut self, sel: &Selection, scope: export::Scope, paged: bool) -> Result<Vec<(String, Option<Sheets>)>, String> {
        let list: Vec<usize> = if scope == export::Scope::All { (0..self.s.map.page_count()).collect() } else { vec![self.s.map.page_index.min(self.s.map.pages.len())] };
        let mut out = Vec::new();
        for j in list {
            self.s.map.switch_page(j)?;
            self.s.sel = self.s.map.root;
            if !self.shows_something(sel) {
                continue;
            }
            if paged {
                out.extend(self.view_sheets(sel).into_iter().map(|(s, sh)| (s, Some(sh))));
            } else {
                let c = self.capture(sel, IMAGE_WIDTH);
                let (w, h) = (c.area.width() + 2.0 * IMAGE_MARGIN, c.area.height() + 2.0 * IMAGE_MARGIN);
                out.push((
                    format!(
                        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w:.0}\" height=\"{h:.0}\" viewBox=\"0 0 {w:.2} {h:.2}\">\n<rect width=\"100%\" height=\"100%\" fill=\"#ffffff\"/>\n{}</svg>\n",
                        band(&c, 0, c.area.top(), c.area.bottom(), pos2(IMAGE_MARGIN, IMAGE_MARGIN), 1.0)
                    ),
                    None,
                ));
            }
        }
        if out.is_empty() {
            return Err(crate::i18n::tr("Keine Aufgaben mit Datum in dieser Auswahl").into());
        }
        Ok(out)
    }

    /// Ansicht auf Blättern: in die Breite eingepasst, in der Höhe nach ganzen Zeilen umgebrochen;
    /// der Kopf der Zeitachse steht auf jedem Blatt.
    fn view_sheets(&mut self, sel: &Selection) -> Vec<(String, Sheets)> {
        let mut setup = self.s.map.style.page.as_deref().map(PageSetup::decode).unwrap_or_default();
        // die Ansicht liegt auf weißem Papier, nicht auf dem Hintergrund der Map
        setup.background = false;
        if setup.orientation == Orientation::Auto && setup.paper != "custom" {
            setup.orientation = if sel.view == Shown::Outline { Orientation::Portrait } else { Orientation::Landscape };
        }
        let page = setup.page_pt(1.0, 1.0);
        let [l, t, r, b] = setup.insets();
        let reserve = setup.title_reserve(page);
        let top = t + if setup.title_block.corner.bottom() { 0.0 } else { reserve };
        let (aw, ah) = ((page.0 - l - r).max(20.0), (page.1 - t - b - reserve).max(20.0));
        let wish = paper_scale(sel.view) * setup.scale();
        let c = self.capture(sel, aw / wish);
        let mut z = wish.min(aw / c.area.width());
        let one = setup.fit_one || c.breaks.is_empty();
        if one {
            z = z.min(ah / c.area.height());
        }
        // Blätter: erste und letzte Kante der Zeilen
        let mut cuts = Vec::new();
        if one {
            cuts.push((c.area.top() + c.head, c.area.bottom()));
        } else {
            let room = ah / z - c.head;
            let end = |i: usize| c.breaks.get(i + 1).copied().unwrap_or(c.area.bottom());
            let mut from = c.breaks[0];
            for (i, &y) in c.breaks.iter().enumerate() {
                if end(i) - from > room && y > from {
                    cuts.push((from, y));
                    from = y;
                }
            }
            cuts.push((from, c.area.bottom()));
        }
        let total = cuts.len() as u32;
        let theme = self.view_theme();
        let mut out = Vec::new();
        for (i, (y0, y1)) in cuts.into_iter().enumerate() {
            let n = i as u32 + 1;
            let mut ps = setup.clone();
            ps.title_block.on = setup.title_block.on_page(n, total);
            ps.title_block.pages = crate::page::TbPages::All;
            let sheets = Sheets { page, cols: 1, rows: 1, scale: z, origin: (0.0, 0.0) };
            let vars = |_: u32| {
                let mut v = self.page_vars(&ps, &sheets, n);
                v.pages = total;
                // eine Ansicht hat keinen Zeichnungsmaßstab
                v.scale = "–".into();
                v
            };
            let build = |_: (f32, f32), _: Pos2, _: f32| {
                let mut s = String::new();
                if c.head > 0.0 {
                    s.push_str(&band(&c, 2 * i, c.area.top(), c.area.top() + c.head, pos2(l, top), z));
                }
                // sehr hohe Zeilen am Blattende abschneiden statt in den Rand zu laufen
                let y1 = y1.min(y0 + ah / z - c.head + 0.5);
                s.push_str(&band(&c, 2 * i + 1, y0, y1, pos2(l, top + c.head * z), z));
                s
            };
            out.push((draw::svg_page(&build, &|_, _, _| String::new(), &theme, &ps, &sheets, false, &vars), sheets));
        }
        out
    }
}

/// Waagrechter Streifen `y0..y1` der Ansicht, links oben bei `at`, mit Maßstab `z`.
fn band(c: &Captured, id: usize, y0: f32, y1: f32, at: Pos2, z: f32) -> String {
    let r = Rect::from_min_max(pos2(c.area.left(), y0), pos2(c.area.right(), y1));
    let body: String = c.shapes.iter().filter(|(b, _)| b.bottom() >= y0 && b.top() <= y1).map(|x| x.1.as_str()).collect();
    format!(
        "<clipPath id=\"b{id}\"><rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\"/></clipPath>\n<g transform=\"translate({:.3} {:.3}) scale({z:.5})\"><g clip-path=\"url(#b{id})\">\n{body}</g></g>\n",
        r.left(),
        r.top(),
        r.width(),
        r.height().max(0.0),
        at.x - r.left() * z,
        at.y - r.top() * z
    )
}
