//! Die vier Ansichten wie in Word: mit allen Markierungen, vereinfacht, fertig und wie zuvor.

use super::*;

/// Wie viel von den Änderungen zu sehen ist.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Markup {
    /// alle Änderungen farbig, Gelöschtes durchgestrichen
    #[default]
    All,
    /// das Ergebnis, mit einem Strich an geänderten Punkten
    Simple,
    /// das Ergebnis, als wäre alles angenommen
    None,
    /// der Stand, bevor jemand etwas geändert hat
    Original,
}

/// Alle Ansichten mit ihrem Namen, in der Reihenfolge von Word.
pub const MARKUPS: [(Markup, &str); 4] = [(Markup::Simple, "Einfaches Markup"), (Markup::All, "Alle Markups"), (Markup::None, "Kein Markup"), (Markup::Original, "Original")];

impl Markup {
    pub fn id(self) -> &'static str {
        match self {
            Markup::All => "all",
            Markup::Simple => "simple",
            Markup::None => "none",
            Markup::Original => "original",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        MARKUPS.iter().map(|m| m.0).find(|m| m.id() == s)
    }
}

impl Map {
    /// Die Seite in dieser Ansicht; `None`, wenn sie dafür bleibt, wie sie ist. Die Nummern der
    /// Punkte und Beziehungen bleiben gleich, damit man in jeder Ansicht weiterarbeiten kann.
    pub fn in_markup(&self, m: Markup) -> Option<Map> {
        if m == Markup::All || !self.has_changes() {
            return None;
        }
        let mut out = Map { pages: Vec::new(), ..self.clone() };
        if m == Markup::Original {
            out.decide_all(Verdict::Reject, &|_, _| true);
            // Abgelehntes ist nur ausgeblendet
            for id in 0..self.nodes.len() {
                if self.nodes[id].alive && !out.nodes[id].alive {
                    out.nodes[id].alive = true;
                }
            }
        } else {
            for id in 0..self.nodes.len() {
                if let Some(p) = self.nodes[id].parent.filter(|_| self.nodes[id].alive && self.nodes[id].has_change(Kind::Delete)) {
                    out.nodes[p].children.retain(|&c| c != id);
                    // vereinfacht: der Strich am Punkt darüber sagt, dass hier etwas fehlt
                    if m == Markup::Simple {
                        out.nodes[p].changes.extend(self.nodes[id].mark(Kind::Delete).cloned());
                    }
                }
            }
        }
        out.arrows.clone_from(&self.arrows);
        Some(out)
    }

    /// Entscheidet alle Änderungen auf allen Seiten: der Inhalt für Export und Weitergabe.
    pub fn settled(&self, v: Verdict) -> Map {
        let mut out = self.clone();
        let clean = |m: &mut Map| {
            if m.has_changes() {
                m.decide_all(v, &|_, _| true);
            }
        };
        clean(&mut out);
        out.pages.iter_mut().for_each(|p| clean(&mut p.map));
        out
    }
}
