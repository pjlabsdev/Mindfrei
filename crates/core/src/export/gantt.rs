//! Darstellung des Gantt-Diagramms beim Export: Zeitskala, Sammelbalken und Hervorhebungen.

use crate::engine::Result;
use serde_json::Value as Json;

/// Zeitskala des Diagramms.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GanttScale {
    /// der ganze Plan passt in die Breite
    Fit,
    Days,
    Weeks,
    Months,
}

impl GanttScale {
    pub const ALL: [(GanttScale, &'static str); 4] = [(GanttScale::Fit, "fit"), (GanttScale::Days, "days"), (GanttScale::Weeks, "weeks"), (GanttScale::Months, "months")];
}

/// Balken über zusammengehörigen Aufgaben.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GanttSummary {
    None,
    Line,
    Slim,
    Bold,
}

impl GanttSummary {
    pub const ALL: [(GanttSummary, &'static str); 4] = [(GanttSummary::None, "none"), (GanttSummary::Line, "line"), (GanttSummary::Slim, "slim"), (GanttSummary::Bold, "bold")];
}

/// Gewünschte Darstellung; `None` = wie in der Gantt-Ansicht eingestellt (ohne App: Standard).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct GanttLook {
    pub scale: Option<GanttScale>,
    /// „KW“ vor der Wochenzahl
    pub week_label: Option<bool>,
    /// kritischen Pfad hervorheben
    pub critical: Option<bool>,
    /// festgehaltenen Plan unter den Balken zeigen
    pub baseline: Option<bool>,
    /// überfällige Aufgaben rot zeigen
    pub overdue: Option<bool>,
    pub summary: Option<GanttSummary>,
    /// Sammelbalken grau statt in der Farbe des Astes
    pub summary_grey: Option<bool>,
    /// erledigten Teil der Sammelbalken dunkler zeigen
    pub summary_progress: Option<bool>,
}

impl GanttLook {
    /// Liest den Parameter `gantt` von `file.export`.
    pub fn from_json(v: Option<&Json>) -> Result<GanttLook> {
        let mut look = GanttLook::default();
        let o = match v {
            None | Some(Json::Null) => return Ok(look),
            Some(Json::Object(o)) => o,
            Some(_) => return Err("`gantt`: Objekt erwartet, z. B. {\"critical\": true}".into()),
        };
        for (k, v) in o.iter().filter(|(_, v)| !v.is_null()) {
            let slot = match k.as_str() {
                "scale" => {
                    look.scale = Some(choice(k, v, &GanttScale::ALL)?);
                    continue;
                }
                "summary" => {
                    look.summary = Some(choice(k, v, &GanttSummary::ALL)?);
                    continue;
                }
                "weekLabel" => &mut look.week_label,
                "critical" => &mut look.critical,
                "baseline" => &mut look.baseline,
                "overdue" => &mut look.overdue,
                "summaryGrey" => &mut look.summary_grey,
                "summaryProgress" => &mut look.summary_progress,
                _ => return Err(format!("`gantt`: unbekannte Angabe „{k}“ (scale, weekLabel, critical, baseline, overdue, summary, summaryGrey, summaryProgress)")),
            };
            *slot = Some(v.as_bool().ok_or_else(|| format!("`gantt.{k}`: true/false erwartet"))?);
        }
        Ok(look)
    }
}

fn choice<T: Copy>(key: &str, v: &Json, all: &[(T, &str)]) -> Result<T> {
    v.as_str().and_then(|t| all.iter().find(|a| a.1 == t)).map(|a| a.0).ok_or_else(|| format!("`gantt.{key}`: {} erwartet", all.iter().map(|a| a.1).collect::<Vec<_>>().join(", ")))
}
