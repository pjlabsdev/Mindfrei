//! Aussehen der Auswahl für Menüs und Formatbereich: Sie zeigen wie in Word nur, was alle
//! ausgewählten Punkte gemeinsam haben. Worin sie sich unterscheiden, bleibt leer, nichts ist dann
//! hervorgehoben, und eine Wahl gilt für alle.

use super::*;
use crate::model::{P_BORDER, P_FILL, P_HEIGHT, P_LINE, P_MOTIF, P_PADDING, P_SHAPE, P_WIDTH};
use crate::more::{kv, kv_get};
use mindfrei_core::effects::{Glow, Shadow};

/// Steht für einen Wert, in dem sich die Auswahl unterscheidet. Keine Farbe, Zahl oder Kennung heißt so.
pub(super) const MIXED: &str = "?";

/// Eine Eigenschaft ist gesetzt, und zwar überall gleich.
pub(super) fn given(v: Option<&str>) -> bool {
    v.is_some_and(|v| v != MIXED)
}

/// Zahl aus einer k=v-Eigenschaft; NaN, wenn die Auswahl sich unterscheidet: Das Feld bleibt leer.
pub(super) fn number_in(look: &[(String, String)], key: &str, default: f32) -> f32 {
    match kv_get(look, key) {
        Some(MIXED) => f32::NAN,
        v => v.and_then(|v| v.parse().ok()).unwrap_or(default),
    }
}

/// Der gemeinsame Wert, sonst [`MIXED`].
fn shared(own: Option<Option<String>>) -> Option<String> {
    own.unwrap_or_else(|| Some(MIXED.into()))
}

impl Mindfrei {
    /// Der ausgewählte Punkt, bei mehreren nur mit dem, was sie an Farben, Form und Größe gemeinsam
    /// haben; das Übrige ist [`MIXED`]. In einer Tabelle zählen die markierten Zellen.
    pub(super) fn shared_node(&self) -> crate::model::Node {
        let mut n = self.format_node();
        if self.cell_cursor().is_some() {
            if self.cell_common(|l| l.fill).is_none() {
                n.background = Some(MIXED.into());
            }
            if self.cell_common(|l| l.color).is_none() {
                n.text_color = Some(MIXED.into());
            }
            return n;
        }
        if self.multi.is_empty() {
            return n;
        }
        n.text_color = shared(self.common(|a, i| a.s.map.nodes[i].text_color.clone()));
        n.background = shared(self.common(|a, i| a.s.map.nodes[i].background.clone()));
        for p in [P_SHAPE, P_MOTIF, P_WIDTH, P_HEIGHT, P_PADDING] {
            let v = shared(self.common(|a, i| a.s.map.nodes[i].prop(p).map(String::from)));
            n.set_prop(p, v.as_deref());
        }
        for p in [P_FILL, P_BORDER, P_LINE] {
            let looks: Vec<_> = self.targets().into_iter().map(|i| kv(self.s.map.nodes[i].prop(p))).collect();
            let mut keys: Vec<&str> = looks.iter().flatten().map(|(k, _)| k.as_str()).collect();
            keys.sort_unstable();
            keys.dedup();
            let same = |k: &str| {
                let first = looks.first().and_then(|l| kv_get(l, k));
                if looks.iter().all(|l| kv_get(l, k) == first) { first.unwrap_or(MIXED) } else { MIXED }
            };
            let text: Vec<String> = keys.iter().map(|k| format!("{k}={}", same(k))).collect();
            n.set_prop(p, Some(&text.join(";")));
        }
        n
    }

    /// Schatten der Auswahl: außen `None`, wenn ihn nur manche haben. Unterschiede sind NaN bzw. [`MIXED`].
    pub(super) fn shared_shadow(&self) -> Option<Option<Shadow>> {
        let of = |a: &Self, i: NodeId| Shadow::of(&a.s.map.nodes[i]);
        if !self.common(|a, i| of(a, i).is_some())? {
            return Some(None);
        }
        let num = |f: fn(&Shadow) -> f32| self.common(|a, i| of(a, i).map(|s| f(&s))).flatten().unwrap_or(f32::NAN);
        Some(Some(Shadow {
            color: self.common(|a, i| of(a, i).map(|s| s.color)).flatten().unwrap_or_else(|| MIXED.into()),
            transparency: num(|s| s.transparency),
            blur: num(|s| s.blur),
            distance: num(|s| s.distance),
            angle: num(|s| s.angle),
        }))
    }

    /// Leuchten der Auswahl, wie [`Self::shared_shadow`].
    pub(super) fn shared_glow(&self) -> Option<Option<Glow>> {
        let of = |a: &Self, i: NodeId| Glow::of(&a.s.map.nodes[i]);
        if !self.common(|a, i| of(a, i).is_some())? {
            return Some(None);
        }
        let num = |f: fn(&Glow) -> f32| self.common(|a, i| of(a, i).map(|s| f(&s))).flatten().unwrap_or(f32::NAN);
        Some(Some(Glow { color: shared(self.common(|a, i| of(a, i).and_then(|g| g.color))), transparency: num(|g| g.transparency), size: num(|g| g.size) }))
    }

    /// Eigene Farbe der Äste, zu denen die Auswahl gehört.
    pub(super) fn shared_branch_color(&self) -> Option<String> {
        shared(self.common(|a, i| a.s.map.nodes[a.s.map.branch_of(i).unwrap_or(i)].color.clone()))
    }

    /// Zeilenabstand der Auswahl; NaN bei verschiedenen.
    pub(super) fn shared_spacing(&self) -> f32 {
        self.common(|a, i| mindfrei_core::look::line_spacing(&a.s.map.nodes[i])).unwrap_or(f32::NAN)
    }
}
