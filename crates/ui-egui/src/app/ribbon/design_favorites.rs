//! Favoriten unter den Designs: Die drei Karten vorne im Menüband lassen sich wählen, mit dem Stern
//! in „Alle Designs“ oder per Rechtsklick. Gemerkt wird die Wahl im Kern ([`mindfrei_core::design_groups`]).

use super::*;
use crate::app::icons::{self, Icon};
use crate::app::syslook::Tips as _;
use crate::i18n::{tr, trf};
use mindfrei_core::design_groups::{self, Choice, Favorite, PLACES};
use mindfrei_core::designs::{self, OwnDesign};
use serde_json::json;

/// Seite des Sterns auf einer Karte
const STAR: f32 = 22.0;

/// Eine Karte vorne im Menüband
enum Card<'a> {
    Built(&'a crate::theme::Design),
    Own(&'a OwnDesign),
}

/// Wer auf den drei Plätzen steht: die Favoriten auf ihrem Platz, auf den freien die ersten der
/// gezeigten Gruppen. Das geltende Design nimmt den ersten freien Platz, wenn es sonst fehlte.
fn cards<'a>(chosen: &Choice, designs: &'a [crate::theme::Design], own: &'a [OwnDesign], cur: Option<&str>) -> Vec<Card<'a>> {
    let mut places: [Option<Card<'a>>; PLACES] = std::array::from_fn(|i| {
        let f = chosen.favorite(i)?;
        match f.own {
            true => own.iter().find(|d| d.name == f.name).map(Card::Own),
            false => designs.iter().find(|d| d.name == f.name).map(Card::Built),
        }
    });
    let there = |places: &[Option<Card>], name: &str| places.iter().any(|c| matches!(c, Some(Card::Built(d)) if d.name == name));
    let free: Vec<usize> = (0..PLACES).filter(|&i| places[i].is_none()).collect();
    let current = designs.iter().find(|d| cur == Some(d.name)).filter(|d| !there(&places, d.name));
    let mut rest = designs.iter().filter(|d| chosen.shown(d.group) && !there(&places, d.name));
    let mut fill: Vec<&crate::theme::Design> = rest.by_ref().take(free.len()).collect();
    if let Some(d) = current.filter(|d| !fill.iter().any(|f| f.name == d.name)) {
        match fill.first_mut() {
            Some(first) => *first = d,
            None if !free.is_empty() => fill.push(d),
            None => {}
        }
    }
    for (i, d) in free.into_iter().zip(fill) {
        places[i] = Some(Card::Built(d));
    }
    places.into_iter().flatten().collect()
}

/// Die drei Karten der Gruppe „Design“.
pub(super) fn ribbon_cards(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let designs = crate::theme::designs();
    let own = designs::list();
    let chosen = design_groups::load();
    let cur = app.current_design();
    let size = vec2(72.0, BIG_H);
    for card in cards(&chosen, &designs, &own, cur.as_deref()) {
        match card {
            Card::Built(d) => {
                let r = design_card(app, ui, k, d, cur.as_deref() == Some(d.name), size);
                quick::named(ui, &format!("design.{}", d.name), r.rect);
                if r.hovered() {
                    app.offer_map("style.design", json!({"name": d.name}));
                }
                if r.clicked() {
                    app.exec("style.design", json!({"name": d.name}));
                }
            }
            Card::Own(d) => {
                let now = OwnDesign::of("", &app.s.map);
                let on = d.style == now.style && d.image == now.image;
                let r = crate::app::own_designs::card(app, ui, k, d, on, size);
                quick::named(ui, &format!("ownDesign.{}", d.name), r.rect);
                if r.hovered() {
                    app.offer_map("style.apply", json!({"name": d.name}));
                }
                if r.clicked() {
                    app.exec("style.apply", json!({"name": d.name}));
                }
            }
        }
    }
}

/// Stellt ein Design auf einen Platz (ab 0) oder trägt es aus (`None`).
pub(in crate::app) fn set(app: &mut Mindfrei, f: &Favorite, place: Option<usize>) {
    let mut q = json!({"name": f.name, "own": f.own});
    match place {
        Some(i) => q["position"] = json!(i + 1),
        None => q["on"] = json!(false),
    }
    app.exec("style.designFavorite", q);
}

/// Für welches Design die Galerie gerade nach der Stelle fragt. Ein eigenes Menü an der Karte ginge
/// nicht: Es schlösse die Galerie.
fn asking() -> egui::Id {
    egui::Id::unique("pj_favorite_asking")
}

fn ask(ui: &Ui, f: Option<Favorite>) {
    let now = ui.ctx().cumulative_pass_nr();
    ui.data_mut(|d| match f {
        Some(f) => {
            d.insert_temp(asking(), (f.name, f.own, now));
        }
        None => {
            d.remove::<(String, bool, u64)>(asking());
        }
    });
    ui.ctx().request_repaint();
}

/// Zeile über der Galerie: sagt, wie man Favoriten wählt, oder fragt nach der Stelle.
pub(super) fn bar(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let now = ui.ctx().cumulative_pass_nr();
    let open = ui.data(|d| d.get_temp::<(String, bool, u64)>(asking()));
    // eine Frage, die beim Schließen der Galerie offen blieb, ist beim nächsten Öffnen weg
    let Some((name, own, _)) = open.filter(|(_, _, seen)| now.saturating_sub(*seen) <= 2) else {
        let hint = RichText::new(tr("Stern oder Rechtsklick: bis zu drei Favoriten stehen vorne im Menüband.")).small().color(k.dim);
        // ohne Blocksatz, den das Menü sonst auf umbrochenen Text anwendet
        syslook::menu_body(ui, |ui| ui.with_layout(Layout::top_down(Align::Min), |ui| ui.label(hint)));
        return;
    };
    let f = Favorite { name, own };
    ask(ui, Some(f.clone()));
    let at = design_groups::load().place_of(&f);
    let shown = if f.own { f.name.clone() } else { tr(&f.name).into() };
    syslook::menu_body(ui, |ui| ui.label(trf("„{}“ im Menüband zeigen an Stelle:", &[&shown])));
    let mut chosen = None;
    ui.horizontal_wrapped(|ui| {
        ui.add_space(6.0);
        for (i, label) in ["1.", "2.", "3."].into_iter().enumerate() {
            if ui.add(egui::Button::new(label).selected(at == Some(i)).min_size(vec2(36.0, 24.0))).clicked() {
                chosen = Some(Some(Some(i)));
            }
        }
        if at.is_some() && ui.button("Aus den Favoriten entfernen").clicked() {
            chosen = Some(Some(None));
        }
        if ui.button("Abbrechen").clicked() {
            chosen = Some(None);
        }
    });
    if let Some(choice) = chosen {
        ask(ui, None);
        if let Some(place) = choice {
            set(app, &f, place);
        }
    }
}

/// Zeichnet den Stern einer Karte; er steht bei Favoriten immer da, sonst unter dem Zeiger.
pub(super) fn star(ui: &mut Ui, k: &Tok, card: &egui::Response, on: bool, tip: &str) -> egui::Response {
    let at = Rect::from_min_size(pos2(card.rect.right() - STAR - 6.0, card.rect.top() + 6.0), vec2(STAR, STAR));
    let star = ui.interact(at, card.id.with("favorite"), Sense::click());
    if ui.is_rect_visible(at) && (on || card.hovered() || star.hovered()) {
        let p = ui.painter();
        p.rect_filled(at, 4.0, if star.hovered() { k.hover } else { k.menu_bg });
        let icon = if on { Icon::FavoriteOn } else { Icon::Favorite };
        icons::paint(p, at.shrink(3.0), icon, k.text, k.accent);
    }
    star.tip_icon(tr(tip))
}

/// [`star`] einer Karte in „Alle Designs“.
/// Rechtsklick (oder der Stern, wenn alle Plätze belegt sind) fragt nach der Stelle.
pub(in crate::app) fn mark(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, card: &egui::Response, name: &str, own: bool) {
    let f = Favorite { name: name.into(), own };
    let chosen = design_groups::load();
    let on = chosen.place_of(&f).is_some();
    let star = star(ui, k, card, on, if on { "Aus den Favoriten entfernen" } else { "Als Favorit vorne im Menüband zeigen" });
    if card.secondary_clicked() || star.secondary_clicked() {
        ask(ui, Some(f));
    } else if star.clicked() {
        match (on, chosen.free_place()) {
            (true, _) => set(app, &f, None),
            (false, Some(place)) => set(app, &f, Some(place)),
            (false, None) => ask(ui, Some(f)),
        }
    }
}

#[cfg(test)]
mod tests;
