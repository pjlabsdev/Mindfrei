//! Fenster der Bedienungshilfe: links Suche und Inhaltsverzeichnis, rechts das Kapitel.

use super::content::{search, Block, Chapter};
use super::*;
use crate::app::dialog::{Dialog, Role};
use crate::app::ribbon::Tok;
use crate::i18n::tr;
use egui::text::{LayoutJob, TextFormat};
use egui::{vec2, Color32, FontFamily, FontId, RichText, Sense, Stroke, Ui};

const TOC_W: f32 = 230.0;
const BODY_W: f32 = 600.0;
const BODY_SIZE: f32 = 14.0;
/// Breite des Fließtexts im Kapitel
const TEXT_W: f32 = BODY_W - 30.0;

impl crate::app::Mindfrei {
    pub(in crate::app) fn manual_window(&mut self, ctx: &egui::Context) {
        if !self.manual.open {
            return;
        }
        let k = Tok::palette(crate::app::ribbon::UI_DARK.load(std::sync::atomic::Ordering::Relaxed));
        // Höhe des Inhalts; dazu kommen Titelleiste und Schaltflächen (etwa 110 Punkte)
        let h = (ctx.content_rect().height() - 300.0).clamp(240.0, 720.0);
        let m = &mut self.manual;
        let r = Dialog::new(tr("Bedienungshilfe")).id("bedienungshilfe").modeless().no_enter().width(TOC_W + BODY_W + 24.0).min_height(h + 110.0).button("Schließen", Role::Cancel).show(ctx, |ui| {
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(TOC_W);
                    toc(ui, &k, m, h);
                });
                // Trennlinie mit fester Höhe (ein Trenner würde mit dem Fenster mitwachsen)
                let (line, _) = ui.allocate_exact_size(vec2(9.0, h), Sense::hover());
                ui.painter().vline(line.center().x, line.y_range(), Stroke::new(1.0, k.separator));
                ui.vertical(|ui| {
                    ui.set_width(BODY_W);
                    body(ui, &k, m, h);
                });
            });
        });
        if r.cancel {
            self.manual.open = false;
        }
        // für das nächste Bild: liegt die Hilfe vorn, gehört Esc ihr und nicht der Map
        self.manual.on_top = crate::app::dialog::top_dialog(ctx).map(|l| l.id) == Some(crate::app::dialog::window_id("bedienungshilfe"));
    }
}

/// Suchfeld und Inhaltsverzeichnis.
fn toc(ui: &mut Ui, k: &Tok, m: &mut Manual, h: f32) {
    let list = chapters();
    let edit = egui::TextEdit::singleline(&mut m.query).hint_text(tr("In der Hilfe suchen …")).desired_width(TOC_W);
    let resp = ui.add(edit);
    if resp.changed() {
        m.scroll_top = true;
    }
    ui.add_space(8.0);
    egui::ScrollArea::vertical().id_salt("hilfe_inhalt").max_height(h - 34.0).auto_shrink([false, false]).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        let mut go = None;
        for (i, c) in list.iter().enumerate() {
            let on = m.query.trim().is_empty() && c.id == m.chapter;
            let g = text(ui, &format!("{}   {}", i + 1, c.title), k, 13.5, if on { k.accent } else { k.text }, "", TOC_W - 24.0);
            let (rect, r) = ui.allocate_exact_size(vec2(TOC_W - 6.0, g.size().y + 10.0), Sense::click());
            if on || r.hovered() {
                ui.painter().rect_filled(rect, 4.0, if on { k.accent_soft } else { k.hover });
            }
            if on {
                ui.painter().rect_filled(egui::Rect::from_min_size(rect.min + vec2(0.0, 5.0), vec2(3.0, rect.height() - 10.0)), 1.5, k.accent);
            }
            ui.painter().galley(rect.min + vec2(12.0, 5.0), g, k.text);
            if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                go = Some(c.id.clone());
            }
        }
        if let Some(id) = go {
            m.query.clear();
            m.go(&id, None);
        }
    });
}

/// Kapitel bzw. Suchergebnisse.
fn body(ui: &mut Ui, k: &Tok, m: &mut Manual, h: f32) {
    let list = chapters();
    let mut area = egui::ScrollArea::vertical().id_salt("hilfe_text").max_height(h).auto_shrink([false, false]);
    if std::mem::take(&mut m.scroll_top) {
        area = area.vertical_scroll_offset(0.0);
    }
    let query = m.query.trim().to_string();
    let mut go: Option<(String, Option<String>)> = None;
    area.show(ui, |ui| {
        ui.set_width(BODY_W - 14.0);
        if !query.is_empty() {
            let hits = search(list, &query);
            ui.label(RichText::new(crate::i18n::trf("{} Treffer für „{}“", &[&hits.len(), &query])).size(16.0).color(k.text));
            ui.add_space(8.0);
            if hits.is_empty() {
                ui.label(RichText::new(tr("Nichts gefunden. Andere Wörter versuchen oder im Inhaltsverzeichnis links blättern.")).color(k.dim));
            }
            for hit in hits {
                let r = ui.add(egui::Label::new(RichText::new(&hit.title).size(14.0).color(k.accent)).sense(Sense::click()));
                if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    go = Some((list[hit.chapter].id.clone(), hit.section.clone()));
                }
                ui.label(text(ui, &hit.snippet, k, 13.0, k.dim, &query, TEXT_W));
                ui.add_space(8.0);
            }
            return;
        }
        let Some(ci) = list.iter().position(|c| c.id == m.chapter) else { return };
        chapter(ui, k, &list[ci], m.scroll_to.take().as_deref());
        // Blättern
        ui.add_space(18.0);
        ui.horizontal(|ui| {
            if ci > 0 && ui.button(format!("‹ {}", list[ci - 1].title)).clicked() {
                go = Some((list[ci - 1].id.clone(), None));
            }
            if let Some(next) = list.get(ci + 1) {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(format!("{} ›", next.title)).clicked() {
                        go = Some((next.id.clone(), None));
                    }
                });
            }
        });
        ui.add_space(6.0);
    });
    if let Some((c, s)) = go {
        m.query.clear();
        m.go(&c, s);
    }
}

fn chapter(ui: &mut Ui, k: &Tok, c: &Chapter, scroll_to: Option<&str>) {
    ui.label(RichText::new(&c.title).family(FontFamily::Name("bold".into())).size(22.0).color(k.text));
    ui.add_space(6.0);
    for b in &c.blocks {
        match b {
            Block::Section(t) => {
                ui.add_space(12.0);
                let r = ui.label(RichText::new(t).family(FontFamily::Name("bold".into())).size(17.0).color(k.text));
                if scroll_to == Some(t.as_str()) {
                    r.scroll_to_me(Some(egui::Align::TOP));
                }
                ui.add_space(2.0);
            }
            Block::Sub(t) => {
                ui.add_space(6.0);
                ui.label(RichText::new(t).family(FontFamily::Name("bold".into())).size(14.5).color(k.text));
            }
            Block::Para(t) => {
                ui.label(text(ui, t, k, BODY_SIZE, k.text, "", TEXT_W));
                ui.add_space(4.0);
            }
            Block::Bullet(level, t) => {
                ui.horizontal_top(|ui| {
                    let indent = 6.0 + 18.0 * f32::from(*level);
                    ui.add_space(indent);
                    ui.add_sized([12.0, 18.0], egui::Label::new(RichText::new(if *level == 0 { "•" } else { "◦" }).size(BODY_SIZE).color(k.dim)));
                    ui.label(text(ui, t, k, BODY_SIZE, k.text, "", TEXT_W - indent - 20.0));
                });
            }
            Block::Step(n, t) => {
                ui.horizontal_top(|ui| {
                    ui.add_space(4.0);
                    ui.add_sized([20.0, 18.0], egui::Label::new(RichText::new(format!("{n}.")).size(BODY_SIZE).color(k.accent)));
                    ui.label(text(ui, t, k, BODY_SIZE, k.text, "", TEXT_W - 34.0));
                });
            }
            Block::Tip(t) => {
                ui.add_space(4.0);
                egui::Frame::new().fill(k.accent_soft).stroke(Stroke::new(1.0, k.border)).corner_radius(6).inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
                    ui.set_width(TEXT_W - 24.0);
                    ui.label(text(ui, t, k, BODY_SIZE - 0.5, k.text, "", TEXT_W - 24.0));
                });
                ui.add_space(6.0);
            }
            Block::Shortcuts => {
                egui::Grid::new("hilfe_tasten").num_columns(2).spacing(vec2(24.0, 5.0)).striped(true).show(ui, |ui| {
                    for (keys, what) in crate::app::settings::SHORTCUTS {
                        ui.label(text(ui, &format!("`{}`", crate::app::settings::keys(keys)), k, 13.0, k.text, "", 240.0));
                        ui.label(RichText::new(tr(what)).size(13.0).color(k.text));
                        ui.end_row();
                    }
                });
            }
        }
    }
}

/// Fließtext mit `**fett**`, `` `Taste` `` und hervorgehobenen Suchwörtern, umbrochen auf `width`.
fn text(ui: &Ui, src: &str, k: &Tok, size: f32, color: Color32, mark: &str, width: f32) -> std::sync::Arc<egui::Galley> {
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
            let label = crate::app::settings::keys_plain(&after[..end]);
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
