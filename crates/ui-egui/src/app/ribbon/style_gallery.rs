//! Formatvorlagen im Register Start: eine kleine Galerie wie in Word, der Pfeil zeigt alle.

use super::*;
use mindfrei_core::topic_styles::{self, TopicStyle, STYLES};

/// Kachel: Beispieltext in der Vorlage, darunter ihr Name
const TILE: Vec2 = vec2(60.0, 58.0);
/// So viele Kacheln stehen im Menüband, der Rest im Menü.
const SHOWN: usize = 2;

/// Vorlage, die für die ganze Auswahl gilt
fn current(app: &Mindfrei) -> Option<&'static TopicStyle> {
    app.common(|a, i| topic_styles::current(&a.s.map.nodes[i])).flatten()
}

pub(super) fn style_group(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    group(ui, k, "Formatvorlagen", |ui| {
        // Vorlagen gelten für ganze Punkte, nicht für einzelne Zellen
        let g = app.gate("menu.topicStyles");
        let on = g.open();
        let now = current(app).filter(|_| on);
        let mut pick = None;
        if icons_only(ui) {
            styles_button(app, ui, k, true);
            return;
        }
        ui.vertical(|ui| {
            ui.add_space(3.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                // die geltende Vorlage ist immer zu sehen, auch wenn sie sonst erst im Menü steht
                let mut shown: Vec<&TopicStyle> = STYLES.iter().take(SHOWN).collect();
                if let Some(s) = now.filter(|s| !shown.contains(s)) {
                    shown[SHOWN - 1] = s;
                }
                for s in shown {
                    let r = tile(ui, k, s, now == Some(s), &g);
                    quick::named(ui, &format!("format.style.{}", s.id), r.rect);
                    if r.hovered() && on {
                        app.offer_sel("format.style", serde_json::json!({"style": s.id}));
                    }
                    if r.clicked() {
                        pick = Some(s.id);
                    }
                }
                let (r, more) = ui.allocate_exact_size(vec2(16.0, TILE.y), if on { Sense::click() } else { Sense::hover() });
                paint_fill(ui, r, 4.0, &more, k, false, on);
                syslook::chevron(ui.painter(), r.center(), if on { k.text } else { k.disabled });
                let tip = crate::i18n::tr("Alle Formatvorlagen: Schrift, Größe, Farben und Rahmen mit einem Klick");
                let more = syslook::explain(more, &g, syslook::button_name("", tip), tip, false);
                quick::named(ui, "menu.topicStyles", r);
                crate::app::syslook::popup(&more).show(|ui| all_styles(app, ui, k, now));
            });
        });
        if let Some(id) = pick {
            app.exec_sel("format.style", serde_json::json!({"style": id}));
        }
    });
}

fn tile(ui: &mut Ui, k: &Tok, s: &TopicStyle, on: bool, gate: &Gate) -> egui::Response {
    let enabled = gate.open();
    let (r, resp) = ui.allocate_exact_size(TILE, if enabled { Sense::click() } else { Sense::hover() });
    paint_fill(ui, r, 4.0, &resp, k, on, enabled);
    let fade = |c: Color32| if enabled { c } else { c.gamma_multiply(0.4) };
    let p = ui.painter();
    p.rect_stroke(r, 4.0, Stroke::new(1.0, if on { k.accent } else { k.border }), StrokeKind::Inside);
    let hex = |c: &str| crate::theme::parse_hex(c).unwrap_or(k.text);
    let card = Rect::from_center_size(pos2(r.center().x, r.top() + 21.0), vec2(TILE.x - 12.0, 26.0));
    if let Some(f) = s.fill {
        p.rect_filled(card, 5.0, fade(hex(f)));
    }
    if let Some(b) = s.border {
        let b = crate::more::kv(Some(b));
        p.rect_stroke(card, 5.0, Stroke::new(1.5, fade(crate::more::kv_get(&b, "color").map_or(k.text, hex))), StrokeKind::Inside);
    }
    let ink = fade(match (s.text, s.fill) {
        (Some(c), _) => hex(c),
        (None, Some(f)) => draw::on(hex(f)),
        _ => k.text,
    });
    let line = Stroke::new(1.0, ink);
    let format = egui::TextFormat {
        font_id: FontId::new(14.0 * s.scale.unwrap_or(1.0).min(1.45), draw::family(s.bold)),
        color: ink,
        italics: s.italic,
        strikethrough: if s.strike { line } else { Stroke::NONE },
        ..Default::default()
    };
    let g = p.layout_job(egui::text::LayoutJob::single_section("AaBb".into(), format));
    p.galley(card.center() - g.size() / 2.0, g, ink);
    let mut job = egui::text::LayoutJob::simple_singleline(crate::i18n::trc("Formatvorlage", s.name).into(), FontId::proportional(11.0), fade(k.text));
    job.wrap = egui::text::TextWrapping::truncate_at_width(TILE.x - 4.0);
    let g = p.layout_job(job);
    p.galley(pos2(r.center().x - g.size().x / 2.0, r.bottom() - 4.0 - g.size().y), g, k.text);
    let name = crate::i18n::trc("Formatvorlage", s.name);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, name));
    syslook::explain(resp, gate, Some(name.to_string()), name, false)
}

/// Alle Formatvorlagen als Menü.
fn all_styles(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, now: Option<&TopicStyle>) {
    ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
    for row in STYLES.chunks(5) {
        ui.horizontal(|ui| {
            for s in row {
                let r = tile(ui, k, s, now == Some(s), &Gate::OPEN);
                if r.hovered() {
                    app.offer_sel("format.style", serde_json::json!({"style": s.id}));
                }
                if r.clicked() {
                    app.exec_sel("format.style", serde_json::json!({"style": s.id}));
                    ui.close();
                }
            }
        });
    }
    ui.separator();
    if syslook::icon_item(ui, Icon::ClearFormat, "Alle Formatierungen löschen", true).clicked() {
        app.exec_sel("format.clear", serde_json::json!({}));
    }
}

pub(in crate::app) fn styles_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, large: bool) {
    let button = if large { big_menu } else { small_menu };
    let b = button(ui, k, Icon::TextColor, "Formatvorlagen", "Alle Formatvorlagen: Schrift, Größe, Farben und Rahmen mit einem Klick", false, app.gate("menu.topicStyles"));
    let now = current(app);
    crate::app::syslook::popup(&b).show(|ui| all_styles(app, ui, k, now));
}
