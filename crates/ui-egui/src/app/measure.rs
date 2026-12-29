//! Textumbruch und Anordnung mit Zwischenspeicher.

use super::*;
use mindfrei_core::track::Markup;

impl Mindfrei {
    /// Umbrochene Zeilen jedes sichtbaren Punkts (zwischengespeichert).
    pub(super) fn compute_lines(&mut self, painter: &egui::Painter) -> Lines {
        mindfrei_core::watch::step("Textumbruch", || self.wrapped_lines(painter))
    }

    fn wrapped_lines(&mut self, painter: &egui::Painter) -> Lines {
        let ppp = painter.ctx().pixels_per_point();
        let around = Around { style: self.s.map.style.clone(), ppp, images: self.images.entries.borrow().len(), language: crate::i18n::current().code, markup: self.review.markup };
        if self.around.0 != around {
            if self.around.0.ppp != ppp {
                self.lines_memo.clear();
            }
            self.around = (around, self.around.1 + 1);
        }
        let era = self.around.1;
        let marked = self.review.markup == Markup::All;
        let seen = self.seen_map();
        let map = seen.as_deref().unwrap_or(&self.s.map);
        if self.lines_memo.len() < map.nodes.len() {
            self.lines_memo.resize_with(map.nodes.len(), || None);
        }
        let mut out = Lines(vec![None; map.nodes.len()]);
        let root = self.view_root.unwrap_or(map.root);
        // Tiefe beim Absteigen mitzählen statt für jeden Punkt die Elternkette abzulaufen
        let mut stack = vec![(root, self.depth_rel(root))];
        while let Some((id, d)) = stack.pop() {
            let n = &map.nodes[id];
            if !n.folded {
                stack.extend(n.children.iter().map(|&c| (c, d + 1)));
            }
            // beim Bearbeiten wächst der Punkt mit dem getippten Text mit
            let typed = self.edit.as_ref().filter(|e| e.id == id).map(|e| e.text.as_str());
            let own = typed.is_none() && !map.style.numbering;
            let memo = &mut self.lines_memo[id];
            // derselbe Punkt in derselben Umgebung: nichts davon muss noch einmal angesehen werden
            if let (true, Some(m), Some(now)) = (own, memo.as_ref(), map.nodes.shared(id)) {
                if m.era == era && m.depth == d && m.node.as_ref().is_some_and(|was| std::sync::Arc::ptr_eq(was, now)) {
                    out.0[id] = Some(m.lines.clone());
                    continue;
                }
            }
            let bold = draw::is_bold(map, id, d);
            let fs = draw::node_font(map, id, d);
            let wrap = draw::wrap_width(map, id, d);
            // mit allen Markierungen steht der alte Text durchgestrichen neben dem neuen
            let both = if marked && typed.is_none() && !n.changes.is_empty() { draw::marked_text(map, id) } else { None };
            let raw = typed.or(both.as_deref()).unwrap_or(&n.text);
            // Nummerierung setzt etwas vor den Text; sonst ohne Kopie vergleichen
            let numbered = if map.style.numbering { map.number(id).map(|n| format!("{n}  {raw}")) } else { None };
            let text = numbered.as_deref().unwrap_or(raw);
            let font = draw::node_font_family(map, id);
            let spacing = draw::node_spacing(map, id, d);
            let _spaced = draw::Spaced::new(spacing);
            let node = map.nodes.shared(id).filter(|_| own).cloned();
            match memo {
                Some(m) if m.text == text && m.font == font && m.size == fs.to_bits() && m.bold == bold && m.spacing == spacing && m.wrap == wrap.to_bits() => (m.node, m.depth, m.era) = (node, d, era),
                _ => {
                    let widths = &self.widths;
                    let width = |s: &str| widths.width_in(painter, font, s, fs, bold);
                    let lines = Rc::new(draw::wrap_text(text, wrap, &width));
                    *memo = Some(LineMemo { node, depth: d, era, text: text.to_string(), font, size: fs.to_bits(), bold, spacing, wrap: wrap.to_bits(), lines });
                }
            }
            out.0[id] = memo.as_ref().map(|m| m.lines.clone());
        }
        out
    }

    /// Zeilen und Anordnung der Ansicht, aus dem Zwischenspeicher, solange sich nichts geändert hat.
    /// Verschieben, Zoomen und Zeigen kosten so kein neues Anordnen der ganzen Map.
    pub(super) fn cached_layout(&mut self, painter: &egui::Painter, root: NodeId) -> (Rc<Lines>, Rc<Layout>) {
        let ppp = painter.ctx().pixels_per_point();
        let now = painter.ctx().input(|i| i.time);
        let images = self.images.entries.borrow().len();
        // Map unverändert (z. B. beim Tippen ändert sich nur der Bearbeitungstext): Kopie behalten
        let mut same_map = false;
        let markup = self.review.markup;
        let seen = self.seen_map();
        if let Some(c) = self.layout_cache.as_mut().filter(|c| c.markup == markup) {
            let m = seen.as_deref().unwrap_or(&self.s.map);
            // nur wer nicht mehr geteilt ist, kann sich geändert haben. Biegungen dabei übernehmen: so
            // reicht ein Durchgang, um „gleich“ und „nur Linien gebogen“ zu unterscheiden
            let mut bent = false;
            let mut equal = c.map.root == m.root && c.map.style == m.style && c.map.nodes.len() == m.nodes.len() && c.map.arrows.len() == m.arrows.len();
            for id in 0..if equal { m.nodes.len() } else { 0 } {
                if c.map.nodes.shared_with(&m.nodes, id) {
                    continue;
                }
                if c.map.nodes[id].bend != m.nodes[id].bend {
                    c.map.nodes[id].bend = m.nodes[id].bend;
                    bent = true;
                }
                if c.map.nodes[id] != m.nodes[id] {
                    equal = false;
                    break;
                }
                c.map.nodes.share(&m.nodes, id);
            }
            if equal {
                for (old, new) in c.map.arrows.iter_mut().zip(&m.arrows) {
                    if old.bend != new.bend {
                        old.bend = new.bend;
                        bent = true;
                    }
                }
                equal = c.map.arrows == m.arrows;
            }
            same_map = equal && !bent;
            let editing = self.edit.as_ref().map(|e| (e.id, e.text.as_str()));
            if c.root == root
                && c.view_root == self.view_root
                && c.edit.as_ref().map(|(i, t)| (*i, t.as_str())) == editing
                && c.ppp == ppp
                && c.images == images
                && c.map.root == m.root
                && c.map.style == m.style
            {
                if same_map {
                    // vorläufig geführte Linien (schnelle Folge von Änderungen): genau führen, sobald Ruhe ist
                    if c.layout.provisional {
                        let quiet = now - c.changed_at;
                        if quiet >= QUIET_ROUTING {
                            if exact_routing(&mut self.routing, self.routing_wait, painter.ctx(), &c.layout, m) {
                                layout::reroute(Rc::make_mut(&mut c.layout), m);
                            }
                        } else {
                            painter.ctx().request_repaint_after(std::time::Duration::from_secs_f64(QUIET_ROUTING - quiet));
                        }
                    }
                    return (c.lines.clone(), c.layout.clone());
                }
                // nur Linien gebogen (Ziehpunkt ziehen): Anordnung behalten, nur Linien neu führen
                {
                    if equal {
                        // ohne Kopie, wenn das letzte Bild seine Anordnung schon losgelassen hat
                        let layout = Rc::make_mut(&mut c.layout);
                        let was = route::set_quick(true);
                        layout::reroute(layout, m);
                        route::set_quick(was);
                        c.changed_at = now;
                        if layout.provisional {
                            painter.ctx().request_repaint_after(std::time::Duration::from_secs_f64(QUIET_ROUTING));
                        }
                        return (c.lines.clone(), c.layout.clone());
                    }
                }
            }
        }
        let relayout = self.layout_cache.as_ref().is_some_and(|c| c.map.style.layout != self.s.map.style.layout || c.markup != markup);
        let kept = if same_map { self.layout_cache.take().map(|c| c.map) } else { None };
        let lines = Rc::new(self.compute_lines(painter));
        // Änderungen gehen sofort auf den Bildschirm; Umwege der Linien folgen, sobald Ruhe ist.
        // Bei anderer Anordnung gleich genau: alte Wege passen dort nicht einmal vorläufig.
        if relayout {
            route::forget();
            self.routing = None;
        }
        let was = route::set_quick(true);
        let mut layout = Rc::new(self.make_layout(painter, &lines, root));
        route::set_quick(was);
        if relayout && layout.provisional && exact_routing(&mut self.routing, self.routing_wait, painter.ctx(), &layout, seen.as_deref().unwrap_or(&self.s.map)) {
            layout::reroute(Rc::make_mut(&mut layout), seen.as_deref().unwrap_or(&self.s.map));
        }
        if layout.provisional {
            painter.ctx().request_repaint_after(std::time::Duration::from_secs_f64(QUIET_ROUTING));
        }
        // Bilder werden beim ersten Messen geladen; danach zählt der geladene Stand
        let images = self.images.entries.borrow().len();
        let m = seen.as_deref().unwrap_or(&self.s.map);
        let map = kept.unwrap_or_else(|| Map { nodes: m.nodes.clone(), root: m.root, arrows: m.arrows.clone(), style: m.style.clone(), page_title: String::new(), pages: Vec::new(), page_index: 0 });
        let edit = self.edit.as_ref().map(|e| (e.id, e.text.clone()));
        // was eben noch zu sehen war, blendet die Bewegung aus
        self.flow.before = if motion::on() { self.layout_cache.take() } else { None };
        self.layout_cache = Some(LayoutCache { map, markup, edit, root, view_root: self.view_root, ppp, images, lines: lines.clone(), layout: layout.clone(), changed_at: now });
        (lines, layout)
    }

    /// Layout der aktuellen Ansicht (ganze Map oder Fokus).
    pub(super) fn make_layout(&self, painter: &egui::Painter, lines: &Lines, root: NodeId) -> Layout {
        let seen = self.seen_map();
        let map = seen.as_deref().unwrap_or(&self.s.map);
        let tw = |s: &str, size: f32, bold: bool| self.widths.width(painter, s, size, bold);
        let empty = Vec::new();
        let era = self.around.1;
        let measure = |id: NodeId, d: usize| {
            let Some(l) = lines.get(&id) else { return draw::measure(map, id, d, &empty, &tw, &self.images) };
            let node = map.nodes.shared(id);
            if let (Some(Some(m)), Some(node)) = (self.sizes.borrow().get(id), node) {
                if m.era == era && m.depth == d && Rc::ptr_eq(&m.lines, l) && std::sync::Arc::ptr_eq(&m.node, node) {
                    return m.size;
                }
            }
            let size = draw::measure(map, id, d, l, &tw, &self.images);
            let mut sizes = self.sizes.borrow_mut();
            if sizes.len() <= id {
                sizes.resize(id + 1, None);
            }
            sizes[id] = node.map(|node| SizeMemo { node: node.clone(), depth: d, era, lines: l.clone(), size });
            size
        };
        let callout_w = |s: &str| tw(s, 12.5, false);
        layout::compute_measured(map, root, map.style.layout, &measure, &callout_w)
    }
}

/// Zeilen je Punkt, geteilt mit dem Zwischenspeicher des Umbruchs (keine Kopie je Bild).
#[derive(Default)]
pub(super) struct Lines(Vec<Option<Rc<Vec<String>>>>);

impl Lines {
    pub(super) fn get(&self, id: &NodeId) -> Option<&Rc<Vec<String>>> {
        self.0.get(*id)?.as_ref()
    }
}

/// Was außer dem Punkt selbst in Umbruch und Größe eingeht. Ändert es sich, beginnt eine neue Ära:
/// Gemerktes aus einer früheren wird neu geprüft.
#[derive(Default, PartialEq)]
pub(super) struct Around {
    style: crate::model::MapStyle,
    ppp: f32,
    /// geladene Bilder: ihre Größe steht erst danach fest
    images: usize,
    language: &'static str,
    markup: Markup,
}

/// Umbruch eines Punkts und wovon er abhängt.
pub(super) struct LineMemo {
    /// Punkt, Tiefe und Ära, für die der Umbruch ohne weitere Prüfung gilt; ohne Punkt, solange er
    /// getippten Text oder eine Nummer zeigt
    pub(super) node: Option<std::sync::Arc<crate::model::Node>>,
    pub(super) depth: usize,
    pub(super) era: u32,
    pub(super) text: String,
    pub(super) font: Option<&'static str>,
    pub(super) size: u32,
    pub(super) bold: bool,
    /// Zeichenabstand als Anteil der Schriftgröße
    pub(super) spacing: f32,
    pub(super) wrap: u32,
    pub(super) lines: Rc<Vec<String>>,
}

/// Zwischengespeicherte Anordnung mit dem Stand, aus dem sie entstand.
pub(super) struct LayoutCache {
    pub(super) map: Map,
    pub(super) markup: Markup,
    pub(super) edit: Option<(NodeId, String)>,
    pub(super) root: NodeId,
    pub(super) view_root: Option<NodeId>,
    pub(super) ppp: f32,
    pub(super) images: usize,
    pub(super) lines: Rc<Lines>,
    pub(super) layout: Rc<Layout>,
    /// Zeit der letzten Änderung (egui-Zeit in Sekunden)
    pub(super) changed_at: f64,
}

/// Gemessene Größe eines Punkts und wofür sie gilt.
#[derive(Clone)]
pub(super) struct SizeMemo {
    node: std::sync::Arc<crate::model::Node>,
    depth: usize,
    era: u32,
    lines: Rc<Vec<String>>,
    size: (f32, f32),
}

/// So lange Ruhe (Sekunden), bevor vorläufig geführte Linien genau geführt werden.
pub(super) const QUIET_ROUTING: f64 = 0.25;

/// Genaue Führung, die gerade im Hintergrund läuft.
pub(super) type Routing = std::sync::mpsc::Receiver<route::Routed>;

/// So lange wartet ein Bild höchstens auf die genaue Führung; kleine Maps sind so im selben Bild fertig.
pub(super) const ROUTING_WAIT: std::time::Duration = std::time::Duration::from_millis(if cfg!(test) { 60_000 } else { 12 });

/// Führt die Linien im Hintergrund genau: bei vielen weit gespannten Beziehungen dauert das
/// Sekunden, so lange bleibt die App bedienbar und zeigt die vorläufigen Linien. `true`, sobald
/// Wege vorliegen: `layout::reroute` ist dann sofort oder nach einem kleinen Rest fertig.
fn exact_routing(running: &mut Option<Routing>, wait: std::time::Duration, ctx: &egui::Context, layout: &Layout, map: &Map) -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (running, wait, ctx, layout, map);
        true
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::sync::mpsc::RecvTimeoutError;
        let mut fresh = false;
        let rx = running.get_or_insert_with(|| {
            fresh = true;
            start_routing(ctx, route::Job::new(layout, map))
        });
        let patience = if fresh { wait } else { std::time::Duration::ZERO };
        match rx.recv_timeout(patience) {
            Ok(routed) => {
                *running = None;
                routed.keep();
                // inzwischen geändert: der nächste Auftrag beginnt bei diesen Wegen
                fresh || route::is_exact(layout, map) || exact_routing(running, wait, ctx, layout, map)
            }
            Err(RecvTimeoutError::Timeout) => false,
            // Thread nicht gestartet oder abgebrochen: hier führen
            Err(RecvTimeoutError::Disconnected) => {
                *running = None;
                true
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn start_routing(ctx: &egui::Context, job: route::Job) -> Routing {
    let (tx, rx) = std::sync::mpsc::channel();
    let wake = windows::waker(ctx);
    let _ = std::thread::Builder::new().name("linien".into()).spawn(move || {
        let _ = tx.send(job.run());
        wake();
    });
    rx
}
