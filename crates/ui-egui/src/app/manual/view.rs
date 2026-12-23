//! Hilfebereich rechts im Fenster wie in Word und Excel: Kopfzeile mit Schließen, Zurück und
//! Startseite, Suchfeld, Startseite mit Themen, Artikel und Suchergebnisse.

use crate::app::syslook::{self, gate, Gate};
use super::article::{article, bold, text};
use super::content::search;
use super::*;
use crate::app::icons::{paint, Icon};
use crate::app::ribbon::Tok;
use crate::i18n::tr;
use egui::{vec2, Color32, Rect, RichText, Sense, Stroke, Ui};

/// Themen, die auf der Startseite oben als Kacheln stehen
const FEATURED: [&str; 4] = ["start", "bearbeiten", "dateien", "tasten"];

type Go = Option<(String, Option<String>)>;

/// Symbol je Kapitel (Kennung aus der Hilfedatei)
fn icon(id: &str) -> Icon {
    match id {
        "start" => Icon::Home,
        "oberflaeche" => Icon::Panel,
        "bearbeiten" => Icon::Edit,
        "ansicht" => Icon::ZoomIn,
        "inhalte" => Icon::Note,
        "verbindungen" => Icon::Relation,
        "format" => Icon::Bold,
        "gestalten" => Icon::LayoutMind,
        "design" => Icon::Design,
        "ansichten" => Icon::Outline,
        "folien" => Icon::Present,
        "seiten" => Icon::New,
        "schriftkopf" => Icon::Frame,
        "dateien" => Icon::Save,
        "suchen" => Icon::Search,
        "einstellungen" => Icon::Settings,
        "tasten" => Icon::Keyboard,
        "kommandozeile" => Icon::Command,
        _ => Icon::Info,
    }
}

impl crate::app::Mindfrei {
    /// Zeigt den Hilfebereich als Seitenleiste; vor der Mittelfläche aufrufen.
    pub(in crate::app) fn manual_pane(&mut self, root: &mut Ui) {
        let k = Tok::palette(crate::app::ribbon::UI_DARK.load(std::sync::atomic::Ordering::Relaxed));
        let m = &mut self.manual;
        let (mut hovered, mut open) = (false, m.open);
        egui::Panel::right("hilfebereich")
            .drag_to_open(false)
            .default_size(400.0)
            .size_range(320.0..=680.0)
            .resizable(true)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(k.window).inner_margin(egui::Margin { left: 6, right: 8, top: 0, bottom: 4 }))
            .show_collapsible(root, &mut open, |ui| {
                hovered = ui.rect_contains_pointer(ui.max_rect());
                egui::Frame::new().fill(k.card).stroke(Stroke::new(1.0, k.border)).corner_radius(10).show(ui, |ui| {
                    ui.set_min_height(ui.available_height());
                    ui.set_width(ui.available_width());
                    pane(ui, &k, m);
                });
            });
        let focus = root.ctx().memory(|mem| mem.focused()) == Some(egui::Id::unique("hilfe_suche"));
        self.manual.on_top = self.manual.open && (hovered || focus);
    }
}

fn pane(ui: &mut Ui, k: &Tok, m: &mut Manual) {
    let w = ui.available_width();
    // Kopfzeile: Titel links, Schließen rechts
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.add_space(16.0);
        ui.label(RichText::new(tr("Hilfe")).family(bold()).size(16.0).color(k.text));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(10.0);
            if tool(ui, k, Icon::Close, "Hilfe schließen", true).clicked() {
                m.open = false;
            }
        });
    });
    // Zurück und Startseite
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        if tool(ui, k, Icon::Back, "Zurück", gate(!m.history.is_empty(), "Davor war keine andere Seite offen")).clicked() {
            m.back();
        }
        if tool(ui, k, Icon::Home, "Startseite", gate(!m.chapter.is_empty() || !m.query.is_empty(), "Das ist schon die Startseite")).clicked() {
            m.home();
        }
    });
    ui.add_space(6.0);
    search_box(ui, k, m, w - 32.0);
    ui.add_space(10.0);
    let line = ui.allocate_exact_size(vec2(w, 1.0), Sense::hover()).0;
    ui.painter().hline(line.x_range(), line.center().y, Stroke::new(1.0, k.separator));

    let mut area = egui::ScrollArea::vertical().id_salt("hilfe_text").auto_shrink([false, false]);
    if std::mem::take(&mut m.scroll_top) {
        area = area.vertical_scroll_offset(0.0);
    }
    let list = chapters();
    let query = m.query.trim().to_string();
    let mut go: Go = None;
    area.show(ui, |ui| {
        egui::Frame::new().inner_margin(egui::Margin { left: 18, right: 18, top: 14, bottom: 18 }).show(ui, |ui| {
            ui.set_width(w - 36.0);
            if !query.is_empty() {
                results(ui, k, &query, &mut go);
            } else if let Some(ci) = list.iter().position(|c| c.id == m.chapter) {
                if let Some(s) = article(ui, k, &list[ci], m.scroll_to.take().as_deref()) {
                    m.scroll_to = Some(s);
                }
                ui.add_space(22.0);
                prev_next(ui, k, ci, &mut go);
            } else {
                home(ui, k, &mut go);
            }
        });
    });
    if let Some((c, s)) = go {
        m.query.clear();
        m.go(&c, s);
    }
}

/// Suchfeld mit Lupe und Löschen-Kreuz, abgerundet wie in Office.
fn search_box(ui: &mut Ui, k: &Tok, m: &mut Manual, width: f32) {
    ui.horizontal(|ui| {
        ui.add_space(16.0);
        let (rect, _) = ui.allocate_exact_size(vec2(width, 32.0), Sense::hover());
        let id = egui::Id::unique("hilfe_suche");
        let focused = ui.ctx().memory(|mem| mem.focused()) == Some(id);
        let stroke = if focused { Stroke::new(1.5, k.accent) } else { Stroke::new(1.0, k.input_border) };
        ui.painter().rect(rect, 6.0, k.input_bg, stroke, egui::StrokeKind::Inside);
        let lens = Rect::from_center_size(rect.left_center() + vec2(18.0, 0.0), vec2(16.0, 16.0));
        paint(ui.painter(), lens, Icon::Search, k.dim, k.accent);
        let clear = !m.query.is_empty();
        let field = Rect::from_min_max(rect.min + vec2(34.0, 7.0), rect.max - vec2(if clear { 32.0 } else { 10.0 }, 7.0));
        let edit = egui::TextEdit::singleline(&mut m.query).id(id).frame(egui::Frame::NONE).hint_text(tr("Hilfe durchsuchen")).desired_width(field.width());
        let r = ui.put(field, edit);
        if std::mem::take(&mut m.focus_search) {
            r.request_focus();
        }
        if r.changed() {
            m.scroll_top = true;
        }
        if clear {
            let x = Rect::from_center_size(rect.right_center() - vec2(17.0, 0.0), vec2(22.0, 22.0));
            let xr = ui.interact(x, id.with("leeren"), Sense::click());
            if xr.hovered() {
                ui.painter().rect_filled(x, 4.0, k.hover);
            }
            paint(ui.painter(), x.shrink(5.0), Icon::Close, k.dim, k.accent);
            if xr.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                m.query.clear();
            }
        }
    });
}

/// Kleine Symbolschaltfläche der Kopfzeile.
fn tool(ui: &mut Ui, k: &Tok, icon: Icon, tip: &str, gate: impl Into<Gate>) -> egui::Response {
    let gate = gate.into();
    let enabled = gate.open();
    let (rect, r) = ui.allocate_exact_size(vec2(30.0, 28.0), if enabled { Sense::click() } else { Sense::hover() });
    if enabled && r.hovered() {
        ui.painter().rect_filled(rect, 4.0, if r.is_pointer_button_down_on() { k.pressed } else { k.hover });
    }
    paint(ui.painter(), rect.shrink2(vec2(7.0, 6.0)), icon, if enabled { k.text } else { k.disabled }, k.accent);
    let r = if enabled { r.on_hover_cursor(egui::CursorIcon::PointingHand) } else { r };
    syslook::explain(r, &gate, syslook::button_name(tr(tip), ""), tr(tip), true)
}

/// Runder Symbolhintergrund in der Akzentfarbe.
fn badge(ui: &Ui, k: &Tok, at: egui::Pos2, i: Icon) {
    let r = Rect::from_min_size(at, vec2(32.0, 32.0));
    ui.painter().circle_filled(r.center(), 16.0, k.accent_soft);
    paint(ui.painter(), r.shrink(8.0), i, k.accent, k.accent);
}

/// Startseite: oben vier Kacheln für den Einstieg, darunter alle Themen als Liste.
fn home(ui: &mut Ui, k: &Tok, go: &mut Go) {
    let list = chapters();
    let w = ui.available_width();
    ui.label(RichText::new(tr("Erste Schritte")).family(bold()).size(18.0).color(k.text));
    ui.add_space(8.0);
    let tile_w = (w - 10.0) / 2.0;
    for row in FEATURED.chunks(2) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let tiles: Vec<_> = row.iter().filter_map(|id| list.iter().find(|c| c.id == *id)).map(|c| (c, text(ui, &c.title, k, 13.5, k.text, "", tile_w - 28.0))).collect();
            // gleich hohe Kacheln in einer Reihe
            let th = tiles.iter().map(|(_, g)| g.size().y).fold(0.0, f32::max) + 66.0;
            for (c, g) in tiles {
                let id = c.id.as_str();
                let (rect, r) = ui.allocate_exact_size(vec2(tile_w, th), Sense::click());
                let hover = r.hovered();
                ui.painter().rect(rect, 8.0, if hover { k.hover } else { k.window }, Stroke::new(1.0, if hover { k.accent } else { k.border }), egui::StrokeKind::Inside);
                badge(ui, k, rect.min + vec2(14.0, 14.0), icon(id));
                ui.painter().galley(rect.min + vec2(14.0, 54.0), g, k.text);
                if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    *go = Some((c.id.clone(), None));
                }
            }
        });
        ui.add_space(10.0);
    }
    ui.add_space(10.0);
    ui.label(RichText::new(tr("Alle Themen")).family(bold()).size(18.0).color(k.text));
    ui.add_space(6.0);
    ui.spacing_mut().item_spacing.y = 0.0;
    for c in list {
        let title = text(ui, &c.title, k, 14.0, k.text, "", w - 84.0);
        let sum = text(ui, &c.summary(), k, 12.5, k.dim, "", w - 84.0);
        let ty = title.size().y;
        let (rect, r) = ui.allocate_exact_size(vec2(w, (ty + sum.size().y + 24.0).max(56.0)), Sense::click());
        if r.hovered() {
            ui.painter().rect_filled(rect, 6.0, k.hover);
        }
        badge(ui, k, rect.min + vec2(8.0, 12.0), icon(&c.id));
        ui.painter().galley(rect.min + vec2(56.0, 10.0), title, k.text);
        ui.painter().galley(rect.min + vec2(56.0, 13.0 + ty), sum, k.dim);
        let chev = Rect::from_center_size(rect.right_center() - vec2(14.0, 0.0), vec2(12.0, 12.0));
        paint(ui.painter(), chev, Icon::Next, k.dim, k.accent);
        ui.painter().hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, k.separator));
        if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            *go = Some((c.id.clone(), None));
        }
    }
}

fn results(ui: &mut Ui, k: &Tok, query: &str, go: &mut Go) {
    let list = chapters();
    let w = ui.available_width();
    let hits = search(list, query);
    ui.label(RichText::new(crate::i18n::trf("{} Treffer für „{}“", &[&hits.len(), &query])).family(bold()).size(16.0).color(k.text));
    ui.add_space(10.0);
    if hits.is_empty() {
        ui.label(text(ui, tr("Nichts gefunden. Andere Wörter versuchen oder auf der Startseite unter „Alle Themen“ blättern."), k, 13.5, k.dim, "", w));
    }
    ui.spacing_mut().item_spacing.y = 0.0;
    for hit in hits {
        let crumb = text(ui, &list[hit.chapter].title, k, 12.0, k.dim, "", w - 20.0);
        let title = text(ui, hit.section.as_deref().unwrap_or(&list[hit.chapter].title), k, 14.5, k.accent, "", w - 20.0);
        let snip = text(ui, &hit.snippet, k, 13.0, k.text, query, w - 20.0);
        let h = crumb.size().y + title.size().y + snip.size().y + 26.0;
        let (rect, r) = ui.allocate_exact_size(vec2(w, h), Sense::click());
        if r.hovered() {
            ui.painter().rect_filled(rect, 6.0, k.hover);
        }
        let mut y = rect.top() + 9.0;
        for g in [crumb, title, snip] {
            let gh = g.size().y;
            ui.painter().galley(egui::pos2(rect.left() + 10.0, y), g, k.text);
            y += gh + 4.0;
        }
        ui.painter().hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, k.separator));
        if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            *go = Some((list[hit.chapter].id.clone(), hit.section.clone()));
        }
    }
}

/// Vorheriges und nächstes Thema als zwei Karten am Ende des Artikels.
fn prev_next(ui: &mut Ui, k: &Tok, ci: usize, go: &mut Go) {
    let list = chapters();
    let cw = (ui.available_width() - 10.0) / 2.0;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        for (label, idx, right) in [("Vorheriges Thema", ci.checked_sub(1), false), ("Nächstes Thema", Some(ci + 1), true)] {
            let Some(c) = idx.and_then(|i| list.get(i)) else {
                ui.allocate_exact_size(vec2(cw, 1.0), Sense::hover());
                continue;
            };
            let title = text(ui, &c.title, k, 13.5, k.accent, "", cw - 24.0);
            let (rect, r) = ui.allocate_exact_size(vec2(cw, title.size().y + 40.0), Sense::click());
            ui.painter().rect(rect, 6.0, if r.hovered() { k.hover } else { Color32::TRANSPARENT }, Stroke::new(1.0, k.border), egui::StrokeKind::Inside);
            let caption = if right { format!("{} ›", tr(label)) } else { format!("‹ {}", tr(label)) };
            let (align, x) = if right { (egui::Align2::RIGHT_TOP, rect.right() - 12.0) } else { (egui::Align2::LEFT_TOP, rect.left() + 12.0) };
            ui.painter().text(egui::pos2(x, rect.top() + 9.0), align, caption, egui::FontId::proportional(12.0), k.dim);
            let gx = if right { rect.right() - 12.0 - title.size().x } else { rect.left() + 12.0 };
            ui.painter().galley(egui::pos2(gx, rect.top() + 28.0), title, k.accent);
            if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                *go = Some((c.id.clone(), None));
            }
        }
    });
}
