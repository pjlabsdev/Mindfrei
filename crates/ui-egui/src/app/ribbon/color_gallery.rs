//! „Farben“: genauso aufgebaut wie „Alle Designs“ – Karten mit Vorschau der Map in jedem Farbschema (Formen und
//! Linien bleiben), in denselben Gruppen, mit Favoriten ganz oben und den Farben der eigenen Designs.

use super::*;
use crate::app::syslook::{self, SysUi as _, Tips as _};
use crate::i18n::{tr, trf};
use crate::model::MapStyle;
use mindfrei_core::{design_groups as groups_of, designs::OwnDesign, edraw};
use serde_json::{json, Value};

const FAVORITES: &str = "Favoriten";
const THEMES: &str = "Farbthemen";

enum Item {
    Pal(&'static edraw::Pal),
    Theme(&'static str),
}

/// Nur die Farben eines eigenen Designs: der Befehl dafür und wie die Map dann aussieht. `None`, wenn es
/// keine mitbringt, die zum Design der Map passen (Farbthemen gelten nur ohne Design).
pub(in crate::app) fn colors_of(now: &MapStyle, own: &OwnDesign) -> Option<(&'static str, Value, MapStyle)> {
    let mut st = now.clone();
    if let Some(p) = own.style.palette.or_else(|| own.style.design.and_then(edraw::design).map(|d| d.palette)).and_then(edraw::palette) {
        st.palette = Some(p.id);
        return Some(("style.palette", json!({"name": p.name}), st));
    }
    let theme = own.style.theme.clone().filter(|_| now.design.is_none() && now.palette.is_none())?;
    st.theme = Some(theme.clone());
    Some(("style.set", json!({"theme": theme}), st))
}

pub(super) fn color_gallery(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let st = app.s.map.style.clone();
    let design = st.design.and_then(edraw::design);
    ui.set_width(GALLERY_W);
    syslook::menu_head(ui, tr("Farben"));
    syslook::menu_body(ui, |ui| {
        ui.label(RichText::new(tr("Nur die Farben wechseln – Formen und Linien bleiben")).small().color(k.dim));
        ui.add_space(4.0);
        let auto_label = if design.is_some() { "Farbschema des Designs" } else { "Automatisch (hell/dunkel wie die Arbeitsfläche)" };
        if ui.sys_radio(st.palette.is_none() && (design.is_some() || st.theme.is_none()), tr(auto_label)).clicked() {
            if design.is_some() {
                app.exec("style.palette", json!({"name": null}));
            } else {
                app.exec("style.set", json!({"theme": null}));
            }
            ui.close();
        }
    });
    let chosen = groups_of::load();
    design_groups::bar(app, ui, k, &chosen);

    let cur_pal = st.palette.or_else(|| design.map(|d| d.palette));
    let mut groups: Vec<(&str, Vec<Item>)> = vec![(FAVORITES, chosen.color_favorites().map(Item::Pal).collect())];
    for g in groups_of::GROUPS.into_iter().filter(|g| chosen.shown(g)) {
        groups.push((g, edraw::palettes().iter().filter(|p| groups_of::palette_group(p.id) == g).map(Item::Pal).collect()));
    }
    if design.is_none() {
        groups.push((THEMES, app.themes.iter().filter(|t| !edraw::designs().iter().any(|d| d.name == t.name)).map(|t| Item::Theme(t.name)).collect()));
    }

    let mut picked: Option<(&str, Value)> = None;
    let app = std::cell::RefCell::new(app);
    let head = |ui: &mut Ui, g: &str, count: usize| {
        if g == FAVORITES || g == THEMES {
            crate::app::sheet_ui::office::band(ui, k, tr(g));
            return true;
        }
        design_groups::head(&mut app.borrow_mut(), ui, k, &chosen, g, count)
    };
    let card = |ui: &mut Ui, it: &Item| {
        let app = &mut **app.borrow_mut();
        let mut look = st.clone();
        let (name, on, tip, cmd, arg) = match it {
            Item::Pal(p) => {
                look.palette = Some(p.id);
                let on = cur_pal == Some(p.id) && (design.is_some() || st.palette.is_some());
                (p.name, on, "Farbschema „{}“", "style.palette", json!({"name": p.name}))
            }
            Item::Theme(n) => {
                (look.theme, look.palette) = (Some(n.to_string()), None);
                (*n, st.palette.is_none() && st.theme.as_deref() == Some(n), "Farbthema „{}“", "style.set", json!({"theme": n}))
            }
        };
        let r = gallery_card(app, ui, k, name, &look, on, GALLERY_CARD).tip(trf(tip, &[&tr(name)]));
        if r.hovered() {
            app.offer_map(cmd, arg.clone());
        }
        if let Item::Pal(p) = it {
            let starred = chosen.is_color_favorite(p.name);
            if design_favorites::star(ui, k, &r, starred, if starred { "Aus den Favoriten entfernen" } else { "Als Favorit ganz oben zeigen" }).clicked() {
                app.exec("style.colorFavorite", json!({"name": p.name, "on": !starred}));
            }
        }
        if r.clicked() {
            picked = Some((cmd, arg));
        }
        r.clicked()
    };
    let room = preview_room(ui);
    egui::ScrollArea::vertical().id_salt("colors").max_height(room).min_scrolled_height(room).follow(ui, |ui| {
        crate::app::own_designs::section(&mut app.borrow_mut(), ui, k, true);
        folding_grid(ui, "colors", GALLERY_COLUMNS, &groups, head, card)
    });
    if let Some((cmd, arg)) = picked {
        app.borrow_mut().exec(cmd, arg);
        ui.close();
    }
}

#[cfg(test)]
mod tests;
