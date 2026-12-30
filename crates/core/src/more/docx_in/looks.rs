//! Textformat der Absätze: was jemand am Text eingestellt hat. Was die Absatzvorlage bestimmt, zeigt in der
//! Map die Ebene des Themas.

use super::*;
use crate::engine::Look;

/// Ein Stück Text: Länge und Aussehen; Leerraum hat keines.
pub(super) type Run = (usize, Option<Look>);

fn val<'a>(e: &'a El, name: &str) -> Option<&'a str> {
    e.child(name)?.attr("val")
}

/// Schriftgröße in Punkt
fn size(pr: Option<&El>) -> Option<f32> {
    val(pr?, "sz")?.parse::<f32>().ok().map(|v| v / 2.0).filter(|v| (1.0..=400.0).contains(v))
}

/// Größe ohne jede Angabe: Einstellung des Dokuments, sonst 10 Punkt wie in Word.
pub(super) fn default_size(styles: Option<&El>) -> f32 {
    let defaults = styles.and_then(|s| s.children.iter().find_map(|r| r.child("docDefaults")));
    size(defaults.and_then(|d| d.child("rPrDefault")?.child("rPr"))).unwrap_or(10.0)
}

impl Doc {
    /// Vorlage und die, auf denen sie aufbaut; ein Kreis darf nicht hängen bleiben.
    pub(super) fn chain<'a>(&'a self, id: &str) -> Vec<&'a Style> {
        std::iter::successors(self.styles.get(id), |s| self.styles.get(&s.based_on)).take(12).collect()
    }

    /// Aussehen eines Textstücks mit seiner Zeichenvorlage; `look`: was darunter liegt.
    pub(super) fn look(&self, mut look: Look, run: &El) -> Look {
        let Some(pr) = run.child("rPr") else { return look };
        for s in val(pr, "rStyle").map(|id| self.chain(id)).unwrap_or_default().iter().rev() {
            // „Überschrift 1 Zchn“ ist die Absatzvorlage in anderer Gestalt
            if let Some(p) = s.look.as_ref().filter(|_| !s.linked && s.name != "hyperlink") {
                look.word(p);
            }
        }
        look.word(pr);
        look
    }

    /// Was im ganzen Absatz gilt, und die Größe seiner Vorlage. Die letzten `tail` Bytes zählen nicht.
    pub(super) fn shared(&self, p: &El, mut runs: Vec<Run>, mut tail: usize) -> (Look, f32) {
        while let Some(n) = runs.last().map(|r| r.0).filter(|&n| tail > 0 && n <= tail) {
            tail -= n;
            runs.pop();
        }
        let mut all = None;
        for look in runs.into_iter().filter_map(|r| r.1) {
            crate::engine::add_look(&mut all, look);
        }
        let ppr = p.child("pPr");
        let mut look = all.unwrap_or_default();
        if let Some(ppr) = ppr.filter(|_| look.plain_ground()) {
            look.shade(ppr);
        }
        let style = ppr.and_then(|p| val(p, "pStyle")).unwrap_or(&self.normal);
        (look, self.base(style))
    }

    /// Größe, die eine Absatzvorlage gibt
    pub(super) fn base(&self, style: &str) -> f32 {
        self.chain(style).iter().find_map(|s| size(s.look.as_ref())).unwrap_or(self.size)
    }
}

#[cfg(test)]
#[path = "looks_tests.rs"]
mod tests;
