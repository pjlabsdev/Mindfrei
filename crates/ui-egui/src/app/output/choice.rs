//! Was der Benutzer unter Datei › Exportieren bzw. Drucken gewählt hat.

use super::*;
use crate::export::{Part, Timeline, View as Shown};

/// Seiten einer Datei mit mehreren Seiten.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum PagePick {
    #[default]
    Current,
    All,
    /// einzeln angekreuzt (0-basiert)
    Some(Vec<usize>),
}

/// Auswahl auf den Seiten Exportieren und Drucken. Offene Angaben folgen der Arbeitsfläche.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ExportChoice {
    /// `None` = die Ansicht, die gerade zu sehen ist
    pub view: Option<Shown>,
    pub only_selected: bool,
    pub pages: PagePick,
    pub levels: Option<usize>,
    pub unfold: bool,
    pub omit: Vec<Part>,
    pub from: String,
    pub to: String,
    /// `None` = wie in der Gantt-Ansicht eingestellt
    pub timeline: Option<Timeline>,
}

impl Mindfrei {
    /// Ansicht der Arbeitsfläche, wie sie exportiert wird.
    pub(crate) fn shown_view(&self) -> Shown {
        match self.view {
            View::Gantt => Shown::Gantt,
            View::Outline => Shown::Outline,
            View::Kanban => Shown::Kanban,
            View::Map | View::Brainstorm => Shown::Map,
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
    /// vorher gewählte Gliederung oder Kanban-Tafel gilt für sie nicht.
    pub(crate) fn selection_for(&self, kind: &str) -> Result<Selection, String> {
        let mut sel = self.export_selection()?;
        if !export::RENDERED.contains(&kind) && matches!(sel.view, Shown::Outline | Shown::Kanban) {
            sel.view = Shown::Map;
        }
        Ok(sel)
    }

    /// Auswahl für den nächsten Export oder Druck. Auf den Seiten Exportieren und Drucken gilt, was
    /// dort eingestellt ist; bei Tastenkürzeln und Menüs das, was gerade zu sehen ist.
    pub(crate) fn export_selection(&self) -> Result<Selection, String> {
        let on_page = matches!(self.backstage, Some(backstage::Page::Export | backstage::Page::Print));
        let c = if on_page { self.export_choice.clone() } else { ExportChoice::default() };
        let view = c.view.unwrap_or_else(|| self.shown_view());
        let date = |t: &str| match t.trim() {
            "" => Ok(None),
            t => crate::model::normalize_date(t).map(Some).ok_or_else(|| crate::i18n::trf("„{}“ ist kein Datum", &[&t])),
        };
        let gantt = view == Shown::Gantt;
        let mut sel = Selection {
            view,
            levels: c.levels,
            unfold: c.unfold,
            omit: c.omit,
            from: if gantt { date(&c.from)? } else { None },
            to: if gantt { date(&c.to)? } else { None },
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
