//! Schriftart-Auswahl mit Suche.

use super::*;
use crate::app::fonts_rt;

/// So viele zuletzt gewählte Schriften stehen oben.
const RECENT_MAX: usize = 5;

thread_local! {
    /// Schrift unter dem Zeiger, für die Vorschau an der Map
    static OVER: std::cell::Cell<Option<&'static str>> = const { std::cell::Cell::new(None) };
    /// zuletzt gewählte Schriften, neueste zuerst; gilt für alle Fenster
    static RECENT: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

pub(in crate::app) fn recent_fonts() -> Vec<String> {
    RECENT.with_borrow(Clone::clone)
}

pub(in crate::app) fn set_recent_fonts(mut fonts: Vec<String>) {
    fonts.truncate(RECENT_MAX);
    RECENT.set(fonts);
}

fn remember(name: &str) {
    let mut fonts = recent_fonts();
    fonts.retain(|f| f != name);
    fonts.insert(0, name.into());
    set_recent_fonts(fonts);
}

/// Schrift, über der in der zuletzt gezeichneten Liste der Zeiger steht.
pub(in crate::app) fn font_over() -> Option<&'static str> {
    OVER.take()
}

/// Zeile der Liste: Überschrift einer Gruppe oder eine Schrift.
enum Row {
    Group(&'static str),
    Font(&'static str),
}

fn rows(search: &str, installed: bool) -> Vec<Row> {
    let q = search.trim().to_lowercase();
    // auch unter dem Namen der Office-Schrift zu finden, die sie ersetzt
    let hit = |name: &str| q.is_empty() || name.to_lowercase().contains(&q) || crate::fonts::SUBSTITUTES.iter().any(|s| s.1 == name && s.0.to_lowercase().contains(&q));
    let mut out = Vec::new();
    let mut group = "";
    for (name, g, _, _) in crate::fonts::FONTS.iter().filter(|f| hit(f.0)) {
        if *g != group {
            group = g;
            out.push(Row::Group(g));
        }
        out.push(Row::Font(name));
    }
    #[cfg(not(target_arch = "wasm32"))]
    if installed {
        let own: Vec<Row> = crate::fonts::system().iter().filter(|f| hit(f.name)).map(|f| Row::Font(f.name)).collect();
        if !own.is_empty() {
            out.push(Row::Group("Auf diesem Computer"));
            out.extend(own);
        }
    }
    #[cfg(target_arch = "wasm32")]
    let _ = installed;
    // wer sucht, will die Treffer sehen; sonst nur, was die Liste auch weiter unten zeigt
    if q.is_empty() {
        let there = |name: &String| out.iter().find_map(|r| matches!(r, Row::Font(f) if f == name).then(|| if let Row::Font(f) = r { *f } else { "" }));
        let recent: Vec<Row> = recent_fonts().iter().filter_map(there).map(Row::Font).collect();
        if !recent.is_empty() {
            out.splice(0..0, std::iter::once(Row::Group("Zuletzt verwendet")).chain(recent));
        }
    }
    out
}

/// Auswahlliste der Schriften, jede in ihrer eigenen Schrift; `installed`: auch die des Rechners.
/// Rückgabe: Some(None) = Standard/„wie die Map“, Some(Some(name)) = Schrift gewählt.
pub fn font_picker(ui: &mut egui::Ui, id: &str, shown: &str, inherited: bool, with_inherit: bool, installed: bool) -> Option<Option<String>> {
    let mut out = None;
    OVER.set(None);
    let label = if inherited && with_inherit { format!("{shown} ({})", crate::i18n::tr("Map")) } else { shown.to_string() };
    let face = |name: &str| fonts_rt::family_of(crate::fonts::resolve(name).unwrap_or(crate::fonts::DEFAULT), false);
    let search_id = ui.make_persistent_id((id, "search"));
    let r = crate::app::syslook::combo(id)
        // im Menüband knapp, in Fenstern so breit wie die Felder darunter
        .width(match id {
            _ if id.starts_with("pj_") => 130.0,
            // Einstellungen: bündig mit den anderen Feldern der Seite
            _ if id.starts_with("opt_") => 250.0,
            _ => 158.0,
        })
        // lange Namen enden mit „…“, statt das Feld und alles daneben zu verbreitern
        .truncate()
        .selected_text(RichText::new(label).family(face(shown)))
        .height(460.0)
        // sonst schlösse schon der Klick ins Suchfeld die Liste
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show_ui(ui, |ui| {
            ui.set_min_width(250.0);
            let opened = ui.data(|d| d.get_temp::<String>(search_id)).is_none();
            let mut search = ui.data(|d| d.get_temp::<String>(search_id)).unwrap_or_default();
            let edit = ui.add(egui::TextEdit::singleline(&mut search).hint_text(crate::i18n::tr("Schrift suchen …")).desired_width(f32::INFINITY));
            if opened {
                edit.request_focus();
            }
            let list = rows(&search, installed);
            let entered = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if entered && !search.trim().is_empty() {
                let exact = crate::fonts::choose(&search).filter(|n| list.iter().any(|r| matches!(r, Row::Font(f) if f == n)));
                let first = list.iter().find_map(|r| if let Row::Font(n) = r { Some(*n) } else { None });
                if let Some(n) = exact.or(first) {
                    out = Some(Some(n.to_string()));
                }
            }
            ui.data_mut(|d| d.insert_temp(search_id, search));
            if with_inherit && ui.selectable_label(inherited, crate::i18n::tr("Wie die Map")).clicked() {
                out = Some(None);
            }
            ui.separator();
            if list.is_empty() {
                ui.label(RichText::new(crate::i18n::tr("Keine Schrift gefunden")).weak());
            }
            // feste Zeilenhöhe: nur die sichtbaren Zeilen werden gesetzt
            let row_h = 30.0;
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.spacing_mut().button_padding.y = 1.0;
            egui::ScrollArea::vertical().max_height(300.0).min_scrolled_height(300.0).auto_shrink([false, true]).show_rows(ui, row_h, list.len(), |ui, range| {
                for row in &list[range] {
                    match row {
                        Row::Group(g) => {
                            ui.allocate_ui_with_layout(vec2(ui.available_width(), row_h), Layout::left_to_right(Align::Center), |ui| {
                                ui.set_min_height(row_h);
                                crate::app::syslook::menu_head(ui, crate::i18n::tr(g));
                            });
                        }
                        Row::Font(name) => {
                            let on = !inherited && *name == shown;
                            let office = crate::fonts::SUBSTITUTES.iter().find(|s| s.1 == *name);
                            let beside = office.map(|s| crate::i18n::trf("wie {}", &[&s.0])).unwrap_or_default();
                            let r = ui.add_sized([ui.available_width(), row_h], egui::Button::selectable(on, RichText::new(*name).size(15.0).family(face(name))).right_text(RichText::new(beside).small().weak()));
                            let r = match office {
                                Some(s) => r.tip(crate::i18n::trf("Freie Schrift im Stil von {}", &[&s.0])),
                                None => r,
                            };
                            if r.hovered() {
                                OVER.set(Some(name));
                            }
                            if r.clicked() {
                                out = Some(Some(name.to_string()));
                            }
                        }
                    }
                }
            });
            if let Some(choice) = &out {
                if let Some(name) = choice {
                    remember(name);
                }
                ui.close();
            }
        });
    if r.inner.is_none() {
        // zu: beim nächsten Öffnen wieder die ganze Liste zeigen
        ui.data_mut(|d| d.remove::<String>(search_id));
    }
    r.response.accessible_name(crate::i18n::tr("Schriftart"));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_finds_fonts_by_their_office_name() {
        let names = |q: &str| rows(q, false).into_iter().filter_map(|r| if let Row::Font(n) = r { Some(n) } else { None }).collect::<Vec<_>>();
        assert_eq!(names("calibri"), ["Carlito"]);
        assert_eq!(names("").len(), crate::fonts::FONTS.len());
        assert!(names("gibtesnicht").is_empty());
    }

    #[test]
    fn recent_fonts_come_first() {
        let all: Vec<&str> = crate::fonts::FONTS.iter().map(|f| f.0).collect();
        for n in [&all[..], &[all[3]]].concat() {
            remember(n);
        }
        set_recent_fonts([recent_fonts(), vec!["zu viel".into()]].concat());
        assert_eq!((recent_fonts().len(), recent_fonts()[0].as_str()), (RECENT_MAX, all[3]));
        let shown = |q: &str| rows(q, false).into_iter().filter_map(|r| if let Row::Font(n) = r { Some(n) } else { None }).collect::<Vec<_>>();
        assert_eq!(shown("")[0], all[3]);
        assert_eq!(shown("").len(), all.len() + RECENT_MAX);
        assert_eq!(shown(all[3]).iter().filter(|n| **n == all[3]).count(), 1, "beim Suchen nur die Treffer");
        // eine Schrift, die es hier nicht gibt, fehlt
        set_recent_fonts(vec!["Gibt es nicht".into()]);
        assert_eq!(shown("").len(), all.len());
    }
}
