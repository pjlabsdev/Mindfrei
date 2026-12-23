//! Ein Hilfeartikel im Stil der Office-Hilfe: großer Titel, „In diesem Artikel“, Abschnitte,
//! nummerierte Schritte in Kreisen, Tipp-Kästen und Tasten als Tastenkappen.

use super::content::{Block, Chapter};
use crate::app::ribbon::Tok;
use crate::i18n::tr;
use egui::text::{LayoutJob, TextFormat};
use egui::{vec2, Color32, FontFamily, FontId, Rect, RichText, Sense, Stroke, Ui};

pub(super) const BODY_SIZE: f32 = 14.0;

pub(super) fn bold() -> FontFamily {
    FontFamily::Name("bold".into())
}

/// Artikel; gibt den angeklickten Abschnitt aus „In diesem Artikel“ zurück.
pub(super) fn article(ui: &mut Ui, k: &Tok, c: &Chapter, scroll_to: Option<&str>) -> Option<String> {
    let w = ui.available_width();
    let mut jump = None;
    ui.label(RichText::new(&c.title).family(bold()).size(24.0).color(k.text));
    ui.add_space(10.0);
    // Inhaltsübersicht wie auf den Office-Hilfeseiten
    let sections: Vec<&str> = c.blocks.iter().filter_map(|b| if let Block::Section(t) = b { Some(t.as_str()) } else { None }).collect();
    if sections.len() >= 3 {
        egui::Frame::new().fill(k.window).corner_radius(6).inner_margin(egui::Margin::symmetric(14, 10)).show(ui, |ui| {
            ui.set_width(w - 28.0);
            ui.label(RichText::new(tr("In diesem Artikel")).family(bold()).size(13.0).color(k.dim));
            ui.add_space(4.0);
            for s in &sections {
                let r = ui.add(egui::Label::new(RichText::new(*s).size(13.5).color(k.accent)).sense(Sense::click()));
                let r = r.on_hover_cursor(egui::CursorIcon::PointingHand);
                if r.hovered() {
                    ui.painter().hline(r.rect.x_range(), r.rect.bottom(), Stroke::new(1.0, k.accent));
                }
                if r.clicked() {
                    jump = Some(s.to_string());
                }
            }
        });
        ui.add_space(6.0);
    }
    for b in &c.blocks {
        match b {
            Block::Section(t) => {
                ui.add_space(16.0);
                let r = ui.label(RichText::new(t).family(bold()).size(18.0).color(k.text));
                if scroll_to == Some(t.as_str()) {
                    r.scroll_to_me(Some(egui::Align::TOP));
                }
                ui.add_space(4.0);
            }
            Block::Sub(t) => {
                ui.add_space(8.0);
                ui.label(RichText::new(t).family(bold()).size(15.0).color(k.text));
                ui.add_space(2.0);
            }
            Block::Para(t) => {
                ui.label(text(ui, t, k, BODY_SIZE, k.text, "", w));
                ui.add_space(6.0);
            }
            Block::Bullet(level, t) => {
                let indent = 4.0 + 18.0 * f32::from(*level);
                ui.horizontal_top(|ui| {
                    ui.add_space(indent);
                    let (dot, _) = ui.allocate_exact_size(vec2(14.0, BODY_SIZE + 4.0), Sense::hover());
                    let c = dot.left_center() + vec2(4.0, 0.0);
                    if *level == 0 {
                        ui.painter().circle_filled(c, 2.6, k.text);
                    } else {
                        ui.painter().circle_stroke(c, 2.4, Stroke::new(1.0, k.text));
                    }
                    ui.label(text(ui, t, k, BODY_SIZE, k.text, "", w - indent - 22.0));
                });
                ui.add_space(2.0);
            }
            Block::Step(n, t) => {
                ui.add_space(2.0);
                ui.horizontal_top(|ui| {
                    // Schrittnummer im Kreis in der Akzentfarbe
                    let (r, _) = ui.allocate_exact_size(vec2(26.0, 22.0), Sense::hover());
                    let c = r.left_center() + vec2(11.0, 0.0);
                    ui.painter().circle_filled(c, 10.5, k.accent);
                    ui.painter().text(c, egui::Align2::CENTER_CENTER, n.to_string(), FontId::new(12.0, bold()), k.on_accent);
                    ui.label(text(ui, t, k, BODY_SIZE, k.text, "", w - 34.0));
                });
                ui.add_space(4.0);
            }
            Block::Tip(t) => {
                ui.add_space(6.0);
                let frame = egui::Frame::new().fill(k.accent_soft).corner_radius(4).inner_margin(egui::Margin { left: 16, right: 12, top: 10, bottom: 10 });
                let r = frame.show(ui, |ui| {
                    ui.set_width(w - 28.0);
                    ui.horizontal(|ui| {
                        let (i, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                        crate::app::icons::paint(ui.painter(), i, crate::app::icons::Icon::Info, k.accent, k.accent);
                        ui.label(RichText::new(tr("Tipp")).family(bold()).size(13.5).color(k.accent));
                    });
                    ui.add_space(2.0);
                    ui.label(text(ui, t, k, BODY_SIZE - 0.5, k.text, "", w - 28.0));
                });
                // Akzentstreifen links wie bei den Hinweisen in der Office-Hilfe
                let bar = Rect::from_min_size(r.response.rect.min, vec2(4.0, r.response.rect.height()));
                ui.painter().rect_filled(bar, egui::CornerRadius { nw: 4, sw: 4, ne: 0, se: 0 }, k.accent);
                ui.add_space(6.0);
            }
            Block::Shortcuts => {
                egui::Grid::new("hilfe_tasten").num_columns(2).spacing(vec2(18.0, 6.0)).striped(true).show(ui, |ui| {
                    for (keys, what) in crate::app::settings::shortcuts() {
                        ui.label(text(ui, &format!("`{}`", crate::app::settings::keys(keys)), k, 13.0, k.text, "", (w * 0.42).max(120.0)));
                        ui.label(text(ui, &crate::app::settings::shortcut_text(what), k, 13.0, k.text, "", (w * 0.52).max(120.0)));
                        ui.end_row();
                    }
                });
            }
        }
    }
    jump
}

/// Fließtext mit `**fett**`, `` `Taste` `` und hervorgehobenen Suchwörtern, umbrochen auf `width`.
pub(super) fn text(ui: &Ui, src: &str, k: &Tok, size: f32, color: Color32, mark: &str, width: f32) -> std::sync::Arc<egui::Galley> {
    let job = job(src, k, size, color, mark, width);
    ui.ctx().fonts_mut(|f| f.layout_job(job))
}

fn job(src: &str, k: &Tok, size: f32, color: Color32, mark: &str, width: f32) -> LayoutJob {
    let mut job = LayoutJob { wrap: egui::text::TextWrapping { max_width: width, ..Default::default() }, ..Default::default() };
    let normal = TextFormat { font_id: FontId::proportional(size), color, ..Default::default() };
    let bold = TextFormat { font_id: FontId::new(size, FontFamily::Name("bold".into())), color, ..Default::default() };
    let key_bg = if k.dark { Color32::from_gray(64) } else { Color32::from_gray(232) };
    let key = TextFormat { font_id: FontId::new(size - 1.0, FontFamily::Name("bold".into())), color, background: key_bg, ..Default::default() };
    let hl = Color32::from_rgba_unmultiplied(255, 214, 0, if k.dark { 90 } else { 140 });
    let mut fmt = normal.clone();
    let mut in_bold = false;
    let mut rest = src;
    while !rest.is_empty() {
        let next = [rest.find("**"), rest.find('`')].into_iter().flatten().min();
        let Some(at) = next else {
            push(&mut job, rest, &fmt, mark, hl);
            break;
        };
        push(&mut job, &rest[..at], &fmt, mark, hl);
        if rest[at..].starts_with("**") {
            in_bold = !in_bold;
            fmt = if in_bold { bold.clone() } else { normal.clone() };
            rest = &rest[at + 2..];
        } else {
            let after = &rest[at + 1..];
            let end = after.find('`').unwrap_or(after.len());
            // „⌘“ allein erklärt die Mac-Taste und bleibt überall stehen
            let label = if &after[..end] == "⌘" { "⌘".to_string() } else { crate::app::settings::keys_plain(&after[..end]) };
            job.append("\u{2009}", 0.0, key.clone());
            job.append(&label, 0.0, key.clone());
            job.append("\u{2009}", 0.0, key.clone());
            rest = after.get(end + 1..).unwrap_or_default();
        }
    }
    job
}

/// Text anhängen, Vorkommen von `mark` (ohne Groß-/Kleinschreibung) farbig hinterlegt.
fn push(job: &mut LayoutJob, text: &str, fmt: &TextFormat, mark: &str, hl: Color32) {
    if text.is_empty() {
        return;
    }
    let words: Vec<String> = mark.split_whitespace().map(str::to_lowercase).collect();
    let low = text.to_lowercase();
    // Nur hervorheben, wenn Kleinschreibung die Länge nicht ändert (Byte-Grenzen bleiben gleich)
    if words.is_empty() || low.len() != text.len() {
        job.append(text, 0.0, fmt.clone());
        return;
    }
    let mut i = 0;
    while i < text.len() {
        let found = words.iter().filter_map(|w| low.get(i..)?.find(w.as_str()).map(|p| (i + p, w.len()))).min();
        let parts = found.filter(|(_, n)| *n > 0).and_then(|(p, n)| Some((text.get(i..p)?, text.get(p..p + n)?, p + n)));
        match parts {
            Some((before, hit, end)) => {
                job.append(before, 0.0, fmt.clone());
                let mut f = fmt.clone();
                f.background = hl;
                job.append(hit, 0.0, f);
                i = end;
            }
            None => {
                job.append(text.get(i..).unwrap_or_default(), 0.0, fmt.clone());
                break;
            }
        }
    }
}
