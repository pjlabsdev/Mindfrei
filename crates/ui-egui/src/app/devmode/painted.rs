//! Was im letzten Bild zu lesen war. Ein Klick kann seine Schaltfläche im selben Bild verschwinden
//! lassen; ihr Name und ihre Beschriftung kommen deshalb immer aus dem Bild davor.

use super::*;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

pub(super) type Text = (egui::LayerId, Rect, Arc<egui::Galley>);

/// Alle sichtbaren Texte mit Ebene und Lage, in der Reihenfolge, in der sie gezeichnet wurden.
#[derive(Default, Clone)]
pub(in crate::app) struct Painted(Vec<Text>);

fn each_text(s: &egui::Shape, f: &mut impl FnMut(Rect, &Arc<egui::Galley>)) {
    match s {
        egui::Shape::Vec(v) => v.iter().for_each(|s| each_text(s, f)),
        egui::Shape::Text(t) => f(t.galley.rect.translate(t.pos.to_vec2()), &t.galley),
        _ => {}
    }
}

impl Painted {
    /// Am Ende eines Bilds aufrufen: Danach gibt egui das Gezeichnete an die Grafikkarte ab. `without`:
    /// das Fenster mit dem Protokoll, in dem jede neue Zeile etwas ändert.
    pub(in crate::app) fn now(ctx: &egui::Context, without: Option<egui::LayerId>) -> Self {
        let layers: Vec<egui::LayerId> = ctx.memory(|m| m.layer_ids().filter(|l| l.order != egui::Order::Tooltip && Some(*l) != without).collect());
        let mut out = Vec::new();
        ctx.graphics(|g| {
            for l in layers {
                for c in g.get(l).into_iter().flat_map(|p| p.all_entries()) {
                    each_text(&c.shape, &mut |r, t| {
                        if c.clip_rect.intersects(r) {
                            out.push((l, r, t.clone()));
                        }
                    });
                }
            }
        });
        Painted(out)
    }

    /// Prüfsumme aller Texte und ihrer Lage.
    pub(super) fn hash(&self) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for (l, r, t) in &self.0 {
            (l, r.min.x.round() as i32, r.min.y.round() as i32, t.text()).hash(&mut h);
        }
        h.finish()
    }

    /// Was in `after` anders zu lesen ist, höchstens drei Stellen: „5“ → „6“, + „neu“, − „weg“. Was
    /// nur verrutscht ist, zählt nicht. `show` macht aus einem Text das, was davon im Protokoll steht;
    /// wovon nur die Länge bleibt (`Err`), das sagt allein nichts.
    pub(super) fn changes(&self, after: &Painted, show: impl Fn(&Text) -> Result<String, String>) -> Vec<String> {
        const MOST: usize = 3;
        let near = |a: f32, b: f32| (a - b).abs() < 3.0;
        let there = |a: &Text, b: &Text| {
            let (r, q) = (a.1, b.1);
            a.0 == b.0 && near(r.center().y, q.center().y) && (near(r.left(), q.left()) || near(r.center().x, q.center().x) || near(r.right(), q.right()))
        };
        let same = |a: &Text, b: &Text| a.0 == b.0 && a.2.text() == b.2.text();
        let (mut was, mut now): (Vec<&Text>, Vec<&Text>) = (self.0.iter().collect(), after.0.iter().collect());
        let mut take = |fits: &dyn Fn(&Text, &Text) -> bool| {
            let mut pairs = Vec::new();
            now.retain(|b| match was.iter().position(|a| fits(a, b)) {
                Some(i) => {
                    pairs.push((was.remove(i), *b));
                    false
                }
                None => true,
            });
            pairs
        };
        take(&|a, b| there(a, b) && same(a, b));
        let turned = take(&there);
        take(&same);
        let turned = turned.into_iter().map(|(a, b)| (show(a), show(b))).filter(|(a, b)| a.is_ok() || b.is_ok());
        let turned = turned.map(|(a, b)| format!("„{}“ → „{}“", a.unwrap_or_else(|h| h), b.unwrap_or_else(|h| h)));
        let new = now.iter().filter_map(|t| Some(format!("+ „{}“", show(t).ok()?)));
        let gone = was.iter().filter_map(|t| Some(format!("− „{}“", show(t).ok()?)));
        let mut out: Vec<String> = turned.chain(new).chain(gone).take(MOST + 1).collect();
        if out.len() > MOST {
            out[MOST] = "…".into();
        }
        out
    }

    /// Texte auf einem Bedienelement; ein langer darf darüber hinausragen.
    pub(in crate::app) fn on(&self, w: &egui::WidgetRect) -> Vec<String> {
        let area = w.rect.expand(2.0);
        let there = |r: &Rect| area.y_range().contains(r.top()) && area.y_range().contains(r.bottom()) && shared(*r, area) > r.width() / 2.0;
        let mut out: Vec<String> = Vec::new();
        for (_, _, t) in self.0.iter().filter(|(l, r, _)| *l == w.layer_id && there(r)) {
            if !t.text().trim().is_empty() && !out.iter().any(|o| o == t.text()) {
                out.push(t.text().to_string());
            }
        }
        out
    }

    /// Beschriftung eines Felds: der nächste Text der Oberfläche links daneben, sonst direkt darüber.
    pub(super) fn label(&self, ctx: &egui::Context, w: &egui::WidgetRect) -> Option<String> {
        self.beside(w.layer_id, w.rect, &others(ctx, w))
    }

    /// Überschrift der Spalte, in der das Feld steht. In einer Tabelle haben nur die Felder der ersten
    /// Zeile eine Beschriftung, die übrigen stehen gleich groß darunter.
    pub(super) fn column(&self, ctx: &egui::Context, w: &egui::WidgetRect) -> Option<String> {
        let all = others(ctx, w);
        let mut r = w.rect;
        loop {
            let same = |o: &&Rect| (o.left() - r.left()).abs() < 1.0 && (o.right() - r.right()).abs() < 1.0;
            let above = |o: &&Rect| o.top() < r.top() && o.bottom() <= r.top() + 4.0 && r.top() - o.bottom() < 24.0;
            r = *all.iter().filter(same).filter(above).max_by(|a, b| a.bottom().total_cmp(&b.bottom()))?;
            if let Some(t) = self.beside(w.layer_id, r, &all) {
                return Some(t);
            }
        }
    }

    fn beside(&self, layer: egui::LayerId, r: Rect, others: &[Rect]) -> Option<String> {
        // was auf einem anderen Bedienelement steht, beschriftet nicht dieses; ein Rahmen um beide
        // ist kein anderes
        let free = |t: &Rect| !others.iter().any(|o| !o.contains_rect(r) && stands_on(*t, *o));
        // Erklärungen sind länger, und klein beginnen nur Einheiten und Satzteile: „10 mm“, „Karten in“
        let title = |t: &str| t.chars().count() <= 40 && !t.starts_with(char::is_lowercase) && crate::i18n::ours(t);
        let texts = || self.0.iter().filter(|(l, t, g)| *l == layer && free(t) && title(g.text().trim()));
        let left = texts()
            .filter(|(_, t, _)| t.right() <= r.left() + 4.0 && r.left() - t.right() < 260.0 && (t.center().y - r.center().y).abs() <= (r.height() / 2.0).clamp(8.0, 16.0))
            .max_by(|a, b| a.1.right().total_cmp(&b.1.right()));
        let above = || {
            texts()
                .filter(|(_, t, _)| t.bottom() <= r.top() + 4.0 && r.top() - t.bottom() < 24.0 && t.left() >= r.left() - 24.0 && t.left() <= r.right())
                .max_by(|a, b| a.1.bottom().total_cmp(&b.1.bottom()))
        };
        let t = left.or_else(above)?.2.text().trim().trim_end_matches([':', '…']).trim_end();
        Some(names::one_line(t))
    }
}

/// Steht der Text `t` auf dem Bedienelement `o`? In einem Feld ragt ein langer Text über den Rand
/// hinaus. Ein Text, der sich markieren lässt, ist selbst ein Bedienelement, genau so groß wie er.
fn stands_on(t: Rect, o: Rect) -> bool {
    o.y_range().contains(t.center().y) && shared(t, o) > t.width().min(o.width()) / 2.0 && !t.expand(1.0).contains_rect(o)
}

/// Breite, auf der beide übereinanderliegen.
fn shared(a: Rect, b: Rect) -> f32 {
    a.right().min(b.right()) - a.left().max(b.left())
}

/// Alle anderen Bedienelemente auf derselben Ebene.
fn others(ctx: &egui::Context, w: &egui::WidgetRect) -> Vec<Rect> {
    ctx.viewport(|v| v.prev_pass.widgets.get_layer(w.layer_id).filter(|o| o.id != w.id && o.sense.senses_click()).map(|o| o.rect).collect())
}
