//! Seite „Neu“: Vorlagen nach Gruppen, jede mit Vorschau.

use super::*;
use crate::app::ribbon::Shot;
use std::sync::Arc;

/// Vorschau der Vorlage `i` in der Sprache der Oberfläche; angeordnet wird sie nur beim ersten Mal.
fn shot(app: &mut Mindfrei, p: &egui::Painter, i: usize) -> Arc<Shot> {
    let key = (crate::i18n::current().code, i);
    if let Some(s) = app.tpl_shots.get(&key) {
        return s.clone();
    }
    let mut m = crate::templates::template(i);
    crate::templates::localize(&mut m, |s| crate::i18n::tr(s).to_string());
    let s = Arc::new(Shot::new(app, p, m));
    app.tpl_shots.insert(key, s.clone());
    s
}

pub(super) fn templates(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, _t: &Theme, out: &mut Out, n: usize) {
    use crate::templates::CATEGORIES;
    // Kategorien als Reiter, nur auf der Seite „Neu“ (dort werden alle gezeigt)
    let all = n >= TEMPLATES.len();
    if all {
        ui.horizontal_wrapped(|ui| {
            grey_choice(ui, k);
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for (i, label) in std::iter::once("Alle").chain(CATEGORIES).enumerate() {
                if ui.selectable_label(app.tpl_cat == i, crate::i18n::tr(label)).clicked() {
                    app.tpl_cat = i;
                }
            }
        });
        ui.add_space(12.0);
    }
    if !all {
        // Startseite: die ersten paar
        return cards(app, ui, k, out, 0..n);
    }
    // „Alle“ zeigt die Gruppen untereinander, jede mit Überschrift
    let shown = CATEGORIES.iter().enumerate().filter(|(c, _)| app.tpl_cat == 0 || app.tpl_cat == c + 1).map(|(_, c)| *c);
    let heading = app.tpl_cat == 0;
    for (g, cat) in shown.collect::<Vec<_>>().into_iter().enumerate() {
        if heading {
            ui.add_space(if g == 0 { 0.0 } else { 22.0 });
            ui.label(RichText::new(crate::i18n::tr(cat)).size(15.0).strong().color(k.text));
            ui.add_space(8.0);
        }
        cards(app, ui, k, out, (0..TEMPLATES.len()).filter(|&i| TEMPLATES[i].category == cat));
    }
}

/// Karten der Vorlagen `which`: Vorschau, darunter der Name.
fn cards(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, out: &mut Out, which: impl Iterator<Item = usize>) {
    const THUMB: Vec2 = vec2(216.0, 135.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(16.0, 16.0);
        for i in which {
            let tp = &TEMPLATES[i];
            let (r, resp) = ui.allocate_exact_size(THUMB + vec2(0.0, 40.0), Sense::click());
            if !ui.is_rect_visible(r) {
                continue;
            }
            let thumb = Rect::from_min_size(r.min, THUMB);
            shot(app, ui.painter(), i).paint(app, ui.painter(), thumb, false);
            let p = ui.painter();
            // der Hintergrund eines Designs ist eckig: seine Ecken in der Farbe der Seite abdecken
            p.rect_stroke(thumb, 8.0, Stroke::new(4.0, k.card), StrokeKind::Outside);
            p.rect_stroke(
                thumb,
                8.0,
                Stroke::new(if resp.hovered() { 2.0 } else { 1.0 }, if resp.hovered() { k.accent } else { k.border }),
                StrokeKind::Inside,
            );
            // wie in Word: der Name mittig unter dem Bild, höchstens zwei Zeilen; mehr steht im Infotext
            let mut job = egui::text::LayoutJob::simple(crate::i18n::tr(tp.name).into(), FontId::proportional(13.0), k.text, r.width());
            job.halign = egui::Align::Center;
            job.wrap.max_rows = 2;
            let g = p.layout_job(job);
            p.galley(pos2(r.center().x, thumb.bottom() + 8.0), g, k.text);
            let tip = format!("{}\n{}", crate::i18n::trf("Neue Mindmap: {}", &[&crate::i18n::tr(tp.name)]), crate::i18n::tr(tp.desc));
            if resp.tip(tip).clicked() {
                app.request(Pending::Template(i));
                out.close = true;
            }
        }
    });
}
