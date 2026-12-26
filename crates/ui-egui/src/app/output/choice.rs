//! Was der Benutzer unter Datei › Exportieren bzw. Drucken gewählt hat.

use super::*;
use crate::export::{Part, SheetPick, Timeline, View as Shown};

/// Ansichten, die in Excel ein eigenes Blatt haben, und „Alles“.
pub(crate) const IN_EXCEL: [Shown; 5] = [Shown::All, Shown::Map, Shown::Gantt, Shown::Kanban, Shown::Brainstorm];

/// Seiten einer Datei mit mehreren Seiten.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum PagePick {
    #[default]
    Current,
    All,
    /// einzeln angekreuzt (0-basiert)
    Some(Vec<usize>),
}

/// Welche Blätter gedruckt oder exportiert werden.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum SheetChoice {
    #[default]
    All,
    Odd,
    Even,
    /// wie im Feld daneben eingetragen
    Own,
}

impl SheetChoice {
    pub const ALL: [(SheetChoice, &'static str); 4] =
        [(SheetChoice::All, "Alle Blätter"), (SheetChoice::Odd, "Nur ungerade Blätter"), (SheetChoice::Even, "Nur gerade Blätter"), (SheetChoice::Own, "Bestimmte Blätter")];
    pub fn name(self) -> &'static str {
        SheetChoice::ALL.iter().find(|c| c.0 == self).map_or("", |c| c.1)
    }
}

/// Auswahl auf den Seiten Exportieren und Drucken. Offene Angaben folgen der Arbeitsfläche.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ExportChoice {
    /// `None` = die Ansicht, die gerade zu sehen ist
    pub view: Option<Shown>,
    /// bei „Alles“: abgewählte Ansichten
    pub skip: Vec<Shown>,
    pub only_selected: bool,
    pub pages: PagePick,
    pub levels: Option<usize>,
    pub unfold: bool,
    pub omit: Vec<Part>,
    /// nachverfolgte Änderungen als Ergebnis ausgeben statt so, wie die Mindmap sie gerade zeigt
    pub no_markup: bool,
    pub from: String,
    pub to: String,
    /// `None` = wie in der Gantt-Ansicht eingestellt
    pub timeline: Option<Timeline>,
    pub sheets: SheetChoice,
    /// Blätter bei [`SheetChoice::Own`], z. B. „1-3, 5“
    pub sheet_list: String,
    /// Seiten je Blatt (0 = eine)
    pub per_sheet: u8,
    /// Bilder als ganzes Blatt mit Rahmen und Schriftkopf
    pub on_sheet: bool,
    /// jede Seite der Map mit ihrer eigenen Seiteneinrichtung statt der gezeigten
    pub own_setup: bool,
}

impl ExportChoice {
    /// Andere Ansicht wählen. „Alles“ nimmt gleich alle Seiten, Ebenen und Bestandteile, auch
    /// Eingeklapptes; was davon weg soll, lässt sich danach abwählen.
    pub fn pick(&mut self, v: Shown) {
        let was_all = self.view == Some(Shown::All);
        // was das Blatt betrifft, hängt nicht am Inhalt
        let fresh = ExportChoice { timeline: self.timeline, per_sheet: self.per_sheet, on_sheet: self.on_sheet, own_setup: self.own_setup, no_markup: self.no_markup, ..Default::default() };
        if v == Shown::All {
            *self = ExportChoice { pages: PagePick::All, unfold: true, ..fresh };
        } else if was_all {
            *self = fresh;
        }
        self.view = Some(v);
    }
}

impl Mindfrei {
    /// Ansicht der Arbeitsfläche, wie sie exportiert wird.
    pub(crate) fn shown_view(&self) -> Shown {
        match self.view {
            View::Gantt => Shown::Gantt,
            View::Outline => Shown::Outline,
            View::Kanban => Shown::Kanban,
            View::Brainstorm => Shown::Brainstorm,
            View::Map => Shown::Map,
        }
    }

    /// Ausgewählte Äste; leer, wenn nichts oder das zentrale Thema ausgewählt ist.
    pub(crate) fn chosen_branches(&self) -> Vec<NodeId> {
        let mut v: Vec<NodeId> = if self.deselected == Some(self.s.sel) { Vec::new() } else { vec![self.s.sel] };
        v.extend(self.multi.iter().copied().filter(|&i| i != self.s.sel));
        v.sort_unstable();
        if v.contains(&self.s.map.root) { Vec::new() } else { v }
    }

    /// Auswahl für das Format `kind`. Dokumente kennen nur alle Punkte oder Aufgaben mit Datum, eine
    /// vorher gewählte Gliederung oder Kanban-Tafel gilt für sie nicht. Excel hat eigene Blätter für
    /// Gantt-Diagramm und Tafeln.
    pub(crate) fn selection_for(&self, kind: &str) -> Result<Selection, String> {
        let mut sel = self.export_selection()?;
        if !export::RENDERED.contains(&kind) && !matches!(sel.view, Shown::Map | Shown::Gantt) && !(kind == "xlsx" && IN_EXCEL.contains(&sel.view)) {
            sel.view = Shown::Map;
        }
        // Dokumente haben keinen Platz für Markierungen: immer das Ergebnis, .mm behält alles
        if !export::RENDERED.contains(&kind) {
            sel.markup = None;
        }
        Ok(sel)
    }

    /// Auswahl für den nächsten Export oder Druck. Auf den Seiten Exportieren und Drucken gilt, was
    /// dort eingestellt ist; bei Tastenkürzeln und Menüs das, was gerade zu sehen ist.
    pub(crate) fn export_selection(&self) -> Result<Selection, String> {
        let on_page = matches!(self.backstage, Some(backstage::Page::Export | backstage::Page::Print));
        let c = if on_page { self.export_choice.clone() } else { ExportChoice::default() };
        let view = c.view.unwrap_or_else(|| self.shown_view());
        // bei „Alles“ gelten Zeitraum und Zeitachse für das Gantt-Diagramm darin
        let gantt = view == Shown::Gantt || (view == Shown::All && !c.skip.contains(&Shown::Gantt));
        let views: Vec<Shown> = if view == Shown::All && !c.skip.is_empty() { Shown::SINGLE.into_iter().filter(|v| !c.skip.contains(v)).collect() } else { Vec::new() };
        if view == Shown::All && !c.skip.is_empty() && views.is_empty() {
            return Err(crate::i18n::tr("Keine Ansicht gewählt").into());
        }
        let (from, to) = if gantt {
            crate::model::complete_range(&c.from, &c.to, crate::model::today_day()).map_err(|t| crate::i18n::trf("„{}“ ist kein Datum", &[&t]))?
        } else {
            (None, None)
        };
        let mut sel = Selection {
            view,
            views,
            levels: c.levels,
            unfold: c.unfold,
            omit: c.omit,
            markup: (!c.no_markup).then_some(self.review.markup),
            from,
            to,
            same_setup: on_page && !c.only_selected && c.pages != PagePick::Current && self.s.map.page_count() > 1 && !c.own_setup,
            on_sheet: c.on_sheet,
            sheets: match c.sheets {
                SheetChoice::All => SheetPick::All,
                SheetChoice::Odd => SheetPick::Odd,
                SheetChoice::Even => SheetPick::Even,
                SheetChoice::Own => SheetPick::parse(&c.sheet_list).ok_or_else(|| crate::i18n::tr("Blätter bitte als Zahlen angeben, z. B. 1-3, 5"))?,
            },
            per_sheet: c.per_sheet,
            timeline: c.timeline.unwrap_or(Timeline { today: self.gantt.today, year: self.gantt.year, weeks: self.gantt.weeks }),
            ..Default::default()
        };
        if let (Some(a), Some(b)) = (&sel.from, &sel.to) {
            if a > b {
                return Err(crate::i18n::tr("Der Zeitraum endet vor seinem Beginn").into());
            }
        }
        if c.only_selected {
            // Äste gehören zur aktuellen Seite
            sel.branches = self.chosen_branches();
        } else {
            match c.pages {
                PagePick::Current => {}
                PagePick::All => sel.scope = export::Scope::All,
                PagePick::Some(v) => {
                    let v: Vec<usize> = v.into_iter().filter(|&i| i < self.s.map.page_count()).collect();
                    if v.is_empty() {
                        return Err(crate::i18n::tr("Keine Seite gewählt").into());
                    }
                    sel.pages = Some(v);
                }
            }
        }
        Ok(sel)
    }
}
