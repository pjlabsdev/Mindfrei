//! KeyTips wie in Office und GridCraft (`keytips.rs`, MIT/Apache-2.0): Alt (allein gedrückt
//! und losgelassen) oder F10 blendet Buchstaben über den Registern ein; ein Buchstabe öffnet das
//! Register, die nächsten lösen den Knopf aus. Esc geht eine Stufe zurück.

use super::ribbon::{Tok, TABS};
use super::*;

/// Registerbuchstaben: Datei, Start, Einfügen, Layout, Gestalten, Überprüfen, Ansicht, Folien, Hilfe, Daten und das
/// Kontext-Register Format, Bildformat, Papierformat, Tabelle, Linienformat, Raster und Gantt.
pub const TAB_KEYS: [(&str, Option<usize>); 18] = [("D", None), ("R", Some(0)), ("F", Some(1)), ("O", Some(2)), ("G", Some(3)), ("E", Some(4)), ("W", Some(5)), ("L", Some(6)), ("H", Some(7)), ("U", Some(super::ribbon::DATA_TAB)), ("P", Some(super::ribbon::PT_TAB)), ("B", Some(super::ribbon::IM_TAB)), ("S", Some(super::ribbon::PP_TAB)), ("T", Some(super::ribbon::TD_TAB)), ("Y", Some(super::ribbon::TL_TAB)), ("V", Some(super::ribbon::LN_TAB)), ("A", Some(super::ribbon::GR_TAB)), ("N", Some(super::ribbon::GA_TAB))];

/// (Register, Folge, Befehl, Beschriftung des Knopfs im Menüband)
pub const TABLE: &[(usize, &str, &str, &str)] = &[
    (0, "V", "edit.paste", "Einfügen"),
    (0, "X", "edit.cut", "Ausschneiden"),
    (0, "C", "edit.copy", "Kopieren"),
    (0, "DU", "edit.duplicate", "Duplizieren"),
    (0, "L", "node.delete", "Löschen"),
    (0, "Z", "edit.undo", "Rück-\ngängig"),
    (0, "Y", "edit.redo", "Wieder-\nholen"),
    (0, "FO", "format.painter", "Format übertragen"),
    (0, "1", "node.bold", "Fett"),
    (0, "2", "node.italic", "Kursiv"),
    (0, "3", "node.underline", "Unterstrichen"),
    (0, "4", "node.strike", "Durchgestrichen"),
    (0, "GV", "font.bigger", "Schrift größer"),
    (0, "GK", "font.smaller", "Schrift kleiner"),
    (0, "AL", "align.left", "Linksbündig"),
    (0, "AZ", "align.center", "Zentriert"),
    (0, "AR", "align.right", "Rechtsbündig"),
    (0, "O", "node.up", "Nach oben"),
    (0, "T", "node.down", "Nach unten"),
    (0, "S", "find", "Suchen"),
    (0, "E", "find.replace", "Ersetzen"),
    (1, "U", "node.child", "Unterpunkt"),
    (1, "N", "node.sibling", "Nachbarpunkt"),
    (1, "H", "node.main", "Hauptast"),
    (1, "M", "node.makeMain", "Zum Hauptast"),
    (1, "FT", "node.floating", "Freies Thema"),
    (1, "B", "arrow.start", "Beziehung"),
    (1, "R", "node.boundary", "Umrandung"),
    (1, "Z", "node.summary", "Zusammenfassung"),
    (1, "O", "node.note", "Notiz"),
    (1, "L", "node.link", "Link"),
    (1, "A", "node.taskEdit", "Aufgabe"),
    (1, "T", "node.tagsEdit", "Tags"),
    (1, "K", "node.commentEdit", "Kommentar"),
    (1, "C", "node.callout", "Callout"),
    (3, "M", "layout.mindmap", "Mindmap"),
    (3, "R", "layout.right", "Rechts"),
    (3, "O", "layout.org", "Organi-\ngramm"),
    (3, "AG", "layout.balance", "Ausgleichen"),
    (3, "F", "layout.freeMove", "Freie Lage"),
    (3, "AK", "style.spacing.0.7", "Kompakt"),
    (3, "AN", "style.spacing.1", "Normal"),
    (3, "AW", "style.spacing.1.4", "Weit"),
    (2, "N", "style.numbering", "Nummerierung"),
    (2, "G", "font.allBigger", "Alles größer"),
    (2, "K", "font.allSmaller", "Alles kleiner"),
    (super::ribbon::PT_TAB, "A", "branch.auto", "Automatisch"),
    (super::ribbon::IM_TAB, "N", "node.imagePick", "Bild\nändern …"),
    (super::ribbon::IM_TAB, "S", "image.saveAs", "Speichern unter …"),
    (super::ribbon::IM_TAB, "K", "image.copy", "Kopieren"),
    (super::ribbon::IM_TAB, "E", "image.remove", "Entfernen"),
    (super::ribbon::IM_TAB, "U", "image.reset", "Zurücksetzen"),
    (super::ribbon::IM_TAB, "C", "image.shadow", "Schatten"),
    (super::ribbon::IM_TAB, "R", "image.rotateRight", "Rechts drehen"),
    (super::ribbon::IM_TAB, "L", "image.rotateLeft", "Links drehen"),
    (super::ribbon::IM_TAB, "Z", "image.cropEdit", "Zuschneiden"),
    (super::ribbon::LN_TAB, "V", "arrow.front", "In den Vordergrund"),
    (super::ribbon::LN_TAB, "H", "arrow.back", "In den Hintergrund"),
    (super::ribbon::PP_TAB, "H", "paper.portrait", "Hochformat"),
    (super::ribbon::PP_TAB, "Q", "paper.landscape", "Querformat"),
    (super::ribbon::PP_TAB, "A", "paper.auto", "Automatisch"),
    (2, "ST", "style.default", "Als Standard"),
    (super::ribbon::GR_TAB, "P", "grid.kind.dots", "Punktraster"),
    (super::ribbon::GR_TAB, "L", "grid.kind.lines", "Linienraster"),
    (super::ribbon::GR_TAB, "K", "grid.kind.crosses", "Kreuzraster"),
    (super::ribbon::GR_TAB, "A", "style.grid", "Raster anzeigen"),
    (super::ribbon::GR_TAB, "D", "grid.print", "Raster drucken"),
    (super::ribbon::GR_TAB, "E", "style.gridSnap", "Am Raster ausrichten"),
    (super::ribbon::GR_TAB, "S", "grid.default", "Als Standard"),
    (super::ribbon::GR_TAB, "Z", "grid.reset", "Zurücksetzen"),
    (super::ribbon::GR_TAB, "C", "grid.close", "Raster\nschließen"),
    (super::ribbon::GA_TAB, "N", "view.ganttAddTask", "Neue\nAufgabe"),
    (super::ribbon::GA_TAB, "M", "task.milestone", "Meilenstein"),
    (super::ribbon::GA_TAB, "V", "view.ganttLink", "Verknüpfen"),
    (super::ribbon::GA_TAB, "L", "task.unlink", "Verknüpfung lösen"),
    (super::ribbon::GA_TAB, "G", "view.ganttScaleFit", "Ganzer\nPlan"),
    (super::ribbon::GA_TAB, "T", "view.ganttScaleDays", "Tage"),
    (super::ribbon::GA_TAB, "W", "view.ganttScaleWeeks", "Wochen"),
    (super::ribbon::GA_TAB, "O", "view.ganttScaleMonths", "Monate"),
    (super::ribbon::GA_TAB, "H", "view.ganttGoToday", "Heute"),
    (super::ribbon::GA_TAB, "I", "view.ganttToday", "Heute-Linie"),
    (super::ribbon::GA_TAB, "J", "view.ganttYear", "Jahr"),
    (super::ribbon::GA_TAB, "K", "view.ganttWeeks", "Kalenderwochen"),
    (super::ribbon::GA_TAB, "S", "view.ganttSummary", "Sammelbalken"),
    (super::ribbon::GA_TAB, "P", "view.ganttCritical", "Kritischer Pfad"),
    (super::ribbon::GA_TAB, "R", "view.ganttOverdue", "Überfälliges rot"),
    (super::ribbon::GA_TAB, "B", "view.ganttBaseline", "Basisplan"),
    (super::ribbon::GA_TAB, "F", "task.keepPlan", "Plan festhalten"),
    (super::ribbon::GA_TAB, "X", "task.dropPlan", "Plan löschen"),
    (super::ribbon::GA_TAB, "A", "file.exportTasks", "Als\nTabelle"),
    (super::ribbon::GA_TAB, "D", "file.exportPage", "Als PDF\noder Bild"),
    (super::ribbon::DATA_TAB, "F", "view.filter", "Filter"),
    (super::ribbon::DATA_TAB, "T", "filter.select", "Treffer auswählen"),
    (super::ribbon::DATA_TAB, "X", "filter.clear", "Filter aufheben"),
    (super::ribbon::DATA_TAB, "A", "view.save", "Ansicht speichern"),
    (super::ribbon::DATA_TAB, "R", "view.rules", "Regeln"),
    (super::ribbon::DATA_TAB, "H", "dialog.sums", "Hochrechnen"),
    (super::ribbon::DATA_TAB, "W", "node.valueEdit", "Wert eintragen"),
    (super::ribbon::DATA_TAB, "E", "edit.series", "Reihe\nfortsetzen"),
    (super::ribbon::DATA_TAB, "D", "review.duplicates", "Doppelte Punkte"),
    (super::ribbon::DATA_TAB, "V", "review.backlinks", "Verweise hierher"),
    (super::ribbon::DATA_TAB, "Z", "view.back", "Zurück"),
    (super::ribbon::DATA_TAB, "Q", "view.sources", "Quellen"),
    (super::ribbon::DATA_TAB, "N", "source.add", "Neue Quelle"),
    (super::ribbon::DATA_TAB, "L", "source.bibliography", "Literaturverzeichnis"),
    #[cfg(not(target_arch = "wasm32"))]
    (super::ribbon::DATA_TAB, "O", "source.zotero", "Aus Zotero"),
    #[cfg(not(target_arch = "wasm32"))]
    (super::ribbon::DATA_TAB, "I", "source.import", "Aus Datei"),
    (4, "R", "spell.dialog", "Recht-\nschreibung"),
    (4, "C", "words.count", "Wörter zählen"),
    (4, "Y", "review.synonyms", "Synonyme"),
    (4, "F", "review.access", "Barrierefreiheit"),
    #[cfg(not(target_arch = "wasm32"))]
    (4, "M", "review.compare", "Vergleichen"),
    (4, "O", "speech.toggle", "Laut vorlesen"),
    (4, "K", "node.commentEdit", "Neuer\nKommentar"),
    (4, "E", "comment.resolve", "Auflösen"),
    (4, "Z", "comment.prev", "Vorheriger"),
    (4, "W", "comment.next", "Nächster"),
    (4, "A", "view.comments", "Alle anzeigen"),
    (4, "N", "track.set", "Änderungen\nnachverfolgen"),
    (4, "B", "view.changes", "Überarbeitungen"),
    (4, "H", "track.accept", "Annehmen"),
    (4, "L", "track.reject", "Ablehnen"),
    (4, "U", "track.prev", "Vorherige"),
    (4, "I", "track.next", "Nächste"),
    (4, "V", "file.versions", "Versionen"),
    (5, "RT", "view.gridSettings", "Raster einstellen …"),
    (5, "E", "view.fit", "Einpassen"),
    (5, "MM", "view.map", "Mindmap"),
    (5, "GL", "view.outline", "Gliederung"),
    (5, "GA", "view.gantt", "Gantt"),
    (5, "F", "view.focus", "Fokus"),
    (5, "V", "view.zoomIn", "Vergrößern"),
    (5, "K", "view.zoomOut", "Verkleinern"),
    (5, "1", "view.zoom100", "100 %"),
    (5, "AE", "view.collapseAll", "Alles einklappen"),
    (5, "AA", "view.expandAll", "Alles ausklappen"),
    (5, "AK", "node.fold", "Ast einklappen"),
    (5, "PE", "view.panel", "Eigenschaften"),
    (5, "L", "view.miniBar", "Formatleiste"),
    (5, "MB", "view.ribbon", "Menüband"),
    (5, "MA", "macro.manage", "Makros"),
    (5, "W", "window.next", "Fenster\nwechseln"),
    (6, "F", "slide.add", "Folie aus\nThema"),
    (6, "A", "slide.auto", "Automatisch erstellen"),
    (6, "L", "slide.clear", "Alle Folien löschen"),
    (6, "B", "view.present", "Von Beginn\nan"),
    (6, "K", "view.presentFrom", "Ab aktueller Folie"),
    (6, "Ü", "view.slides", "Folien-\nübersicht"),
    (6, "P", "file.export.pptx", "Power-\nPoint"),
    (7, "B", "help.manual", "Bedienungs-\nhilfe"),
    (7, "T", "help.keys", "Tasten-\nkürzel"),
    (7, "Ü", "help.about", "Über\nMindfrei"),
    (7, "U", "help.update", "Nach\nUpdates"),
];

/// Zustand: `None` aus; `Some(None, "")` Registerebene; `Some(Some(tab), prefix)` Knopfebene.
#[derive(Default)]
pub struct KeyTips {
    pub level: Option<(Option<usize>, String)>,
    alt: exact::AltTap,
}

fn rects_id() -> egui::Id {
    egui::Id::unique("pj_ribbon_rects")
}

/// Die Knöpfe melden hier, wo sie liegen (Beschriftung → Rechteck), damit die KeyTips darüber erscheinen.
pub fn register(ctx: &egui::Context, label: &str, rect: Rect) {
    let key = label.split("  ").next().unwrap_or(label).to_string();
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Vec<(String, Rect)>>(rects_id()).push((key, rect)));
}

/// Wie [`register`] für Schaltflächen ohne Beschriftung: Sie melden den Befehl, den sie ausführen.
pub fn register_icon(ctx: &egui::Context, cmd: &str, rect: Rect) {
    register(ctx, cmd, rect);
}

/// Fläche des Knopfs, der im Menüband so heißt oder diesen Befehl ausführt.
fn button_rect(rects: &[(String, Rect)], cmd: &str, label: &str) -> Option<Rect> {
    let name = crate::i18n::tr(label);
    rects.iter().find(|(l, _)| l == name || l == cmd).map(|r| r.1)
}

pub fn clear_rects(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp::<Vec<(String, Rect)>>(rects_id(), Vec::new()));
}

/// Kontext-Register gibt es nur bei passender Auswahl, die übrigen immer.
fn context_shown(app: &Mindfrei, tab: usize) -> bool {
    match tab {
        super::ribbon::PT_TAB => app.pt_tab_shown(),
        super::ribbon::IM_TAB => app.im_tab_shown(),
        super::ribbon::LN_TAB => app.line_tab_shown(),
        super::ribbon::TD_TAB | super::ribbon::TL_TAB => app.table_tabs_shown(),
        super::ribbon::PP_TAB => app.page_tools,
        super::ribbon::GR_TAB => app.grid_tab_shown(),
        super::ribbon::GA_TAB => app.view == View::Gantt,
        _ => true,
    }
}

impl KeyTips {
    pub fn clear(&mut self) {
        self.level = None;
        self.alt = Default::default();
    }

    pub fn active(&self) -> bool {
        self.level.is_some()
    }

    /// Verarbeitet Tasten, bevor die übrigen Kürzel sie sehen.
    pub fn process(app: &mut Mindfrei, ctx: &egui::Context) {
        let editing = app.edit.is_some() || ctx.memory(|m| m.focused().is_some());
        if !ctx.input(|i| i.focused) {
            app.keytips.focus_lost();
        }
        // Alt allein: beim Loslassen ohne andere Taste umschalten
        let tapped = ctx.input(|i| app.keytips.alt.tapped(i));
        if editing || app.backstage.is_some() {
            app.keytips.level = None;
            return;
        }
        if tapped {
            app.keytips.level = if app.keytips.level.is_some() { None } else { Some((None, String::new())) };
        }
        // Umschalt+F10 öffnet das Rechtsklick-Menü
        if ctx.input_mut(|i| exact::take(i, Modifiers::NONE, Key::F10)) {
            app.keytips.level = if app.keytips.level.is_some() { None } else { Some((None, String::new())) };
        }
        let Some((tab, prefix)) = app.keytips.level.clone() else { return };
        // Kontext-Register verschwunden (z. B. Beziehung gewählt): seine KeyTips nicht mehr anbieten
        if tab.is_some_and(|t| !context_shown(app, t)) {
            app.keytips.level = None;
            return;
        }

        // Buchstaben und Esc abfangen
        let typed: Vec<String> = ctx.input_mut(|i| {
            let mut out = Vec::new();
            i.events.retain(|e| match e {
                egui::Event::Text(t) => {
                    out.push(t.to_uppercase());
                    false
                }
                egui::Event::Key { key: Key::Escape, pressed: true, .. } => {
                    out.push("\u{1b}".into());
                    false
                }
                egui::Event::Key { pressed: true, modifiers, .. } if !modifiers.command => false,
                _ => true,
            });
            out
        });
        let (mut tab, mut prefix) = (tab, prefix);
        for t in typed {
            if t == "\u{1b}" {
                app.keytips.level = match &app.keytips.level {
                    Some((Some(_), p)) if !p.is_empty() => Some((tab, String::new())),
                    Some((Some(_), _)) => Some((None, String::new())),
                    _ => None,
                };
                return;
            }
            match tab {
                None => {
                    let Some((_, target)) = TAB_KEYS.iter().find(|(k, _)| *k == t) else { continue };
                    // Kontext-Register gibt es nur bei passender Auswahl
                    if target.is_some_and(|t| !context_shown(app, t)) {
                        continue;
                    }
                    match target {
                        None => {
                            app.keytips.level = None;
                            app.run("file.backstage");
                            return;
                        }
                        Some(i) => {
                            app.ribbon_tab = *i;
                            app.ribbon_collapsed = false;
                            tab = Some(*i);
                            prefix.clear();
                            app.keytips.level = Some((tab, String::new()));
                        }
                    }
                }
                Some(tab_i) => {
                    let seq = format!("{prefix}{t}");
                    let entries: Vec<_> = TABLE.iter().filter(|(ti, k, _, _)| *ti == tab_i && k.starts_with(&seq)).collect();
                    if let Some((_, _, cmd, _)) = entries.iter().find(|(_, k, _, _)| *k == seq) {
                        app.keytips.level = None;
                        let cmd = *cmd;
                        if cmd == "branch.auto" {
                            // über den Befehl: kein leerer Verlaufsschritt, wenn kein Ast gewählt ist
                            app.exec("format.branchColor", serde_json::json!({"color": null}));
                        } else {
                            app.run(cmd);
                        }
                        return;
                    } else if !entries.is_empty() {
                        prefix = seq;
                        app.keytips.level = Some((tab, prefix.clone()));
                    }
                }
            }
        }
    }

    /// Fenster verliert den Fokus (Alt+Tab): Alt nicht scharf lassen
    pub fn focus_lost(&mut self) {
        self.alt = Default::default();
    }
}



fn badge(painter: &egui::Painter, k: &Tok, text: &str, at: Pos2) {
    let g = painter.layout_no_wrap(text.into(), FontId::new(10.5, draw::ui_bold()), k.text);
    let r = Rect::from_center_size(at, g.size() + vec2(7.0, 3.0));
    painter.rect_filled(r, 2.0, k.input_bg);
    painter.rect_stroke(r, 2.0, Stroke::new(1.0, k.dim), StrokeKind::Inside);
    painter.galley(r.min + vec2(3.5, 1.5), g, k.text);
}

/// Zeichnet die KeyTips über das Menüband.
pub fn paint(app: &Mindfrei, ctx: &egui::Context, tab_rects: &[(usize, Rect)], file_rect: Option<Rect>) {
    let Some((tab, prefix)) = &app.keytips.level else { return };
    let k = Tok::of(app.theme());
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("pj_keytips")));
    match tab {
        None => {
            if let Some(r) = file_rect {
                badge(&painter, &k, "D", r.center_bottom());
            }
            for (i, r) in tab_rects {
                if let Some((key, _)) = TAB_KEYS.iter().find(|(_, t)| *t == Some(*i)) {
                    badge(&painter, &k, key, r.center_bottom());
                }
            }
        }
        Some(t) => {
            let rects: Vec<(String, Rect)> = ctx.data(|d| d.get_temp(rects_id())).unwrap_or_default();
            for (ti, seq, cmd, label) in TABLE {
                if ti != t || !seq.starts_with(prefix.as_str()) {
                    continue;
                }
                if let Some(r) = button_rect(&rects, cmd, label) {
                    let rest = &seq[prefix.len()..];
                    let at = if r.height() > 40.0 { r.center_bottom() - vec2(0.0, 4.0) } else { pos2(r.left() + 12.0, r.bottom() - 2.0) };
                    badge(&painter, &k, rest, at);
                }
            }
        }
    }
    let _ = TABS;
}

#[cfg(test)]
mod tests {
    use super::TABLE;

    /// Zu jeder Folge gibt es im Register den Knopf, über dem ihr Buchstabe erscheint.
    #[test]
    fn every_tip_finds_its_button() {
        use crate::app::buttons::Probe;
        let mut lost = Vec::new();
        for tab in crate::app::buttons::all_tabs() {
            let mut p = Probe::new(tab);
            p.app.keytips.level = Some((Some(tab), String::new()));
            p.app.ribbon_tab = tab;
            p.frames(vec![], 3);
            let rects: Vec<(String, super::Rect)> = p.ctx.data(|d| d.get_temp(super::rects_id())).unwrap_or_default();
            assert!(!rects.is_empty(), "Register {tab}");
            lost.extend(TABLE.iter().filter(|t| t.0 == tab && super::button_rect(&rects, t.2, t.3).is_none()).map(|t| (t.0, t.1, t.3)));
        }
        assert!(lost.is_empty(), "ohne Knopf: {lost:?}");
    }

    #[test]
    fn no_prefix_conflicts() {
        for (t, k, c, _) in TABLE {
            for (t2, k2, c2, _) in TABLE {
                if t == t2 && k != k2 && k2.starts_with(k) {
                    panic!("KeyTip {k} ({c}) verdeckt {k2} ({c2}) im Register {t}");
                }
            }
        }
    }
}
