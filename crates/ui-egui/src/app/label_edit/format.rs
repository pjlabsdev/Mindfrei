//! Schrift einer Beschriftung über Menüband und Tasten: Wer in einem Callout oder einer Zusammenfassung
//! schreibt, meint mit „Fett“ wie in einem Textfeld von Word diesen Text, nicht den Punkt dahinter.

use super::*;
use mindfrei_core::model::FONT_SIZES;

const KEYS: [(&str, &str); 3] = [("node.bold", "bold"), ("node.italic", "italic"), ("node.underline", "underline")];

impl Mindfrei {
    /// Die Beschriftung, an der gerade geschrieben wird, auch solange ein Menü des Menübands offen ist.
    pub(in crate::app) fn written_label(&self) -> Option<(NodeId, LabelKind)> {
        let open = self.label_edit.as_ref().map(|e| (e.id, e.kind));
        open.or_else(|| self.paused_label()).filter(|l| self.alive(l.0))
    }

    fn label_fmt(&self) -> Option<(TextFmt, f32)> {
        let (id, kind) = self.written_label()?;
        let n = &self.s.map.nodes[id];
        Some(match kind {
            LabelKind::Summary => (textfmt::summary(n), textfmt::SUMMARY_PT),
            LabelKind::Callout => (textfmt::callout(n), textfmt::CALLOUT_PT),
        })
    }

    pub(in crate::app) fn label_size(&self) -> Option<f32> {
        self.label_fmt().map(|(f, default)| f.pt(default))
    }

    /// Ist die Schaltfläche für die Beschriftung eingerastet? `None`: betrifft sie nicht.
    pub(in crate::app) fn label_is_on(&self, id: &str) -> Option<bool> {
        let (f, _) = self.label_fmt()?;
        match id {
            "node.bold" => Some(f.bold),
            "node.italic" => Some(f.italic),
            "node.underline" => Some(f.underline),
            _ => None,
        }
    }

    pub(in crate::app) fn set_label_size(&mut self, pt: f32) -> bool {
        self.format_label(json!({"size": pt}))
    }

    /// Führt `id` an der Beschriftung aus; `false`: Der Befehl gilt dem Punkt.
    pub(in crate::app) fn run_on_label(&mut self, id: &str) -> bool {
        if let Some((_, key)) = KEYS.iter().find(|k| k.0 == id) {
            let Some(on) = self.label_is_on(id) else { return false };
            return self.format_label(json!({ *key: !on }));
        }
        let Some(pt) = self.label_size() else { return false };
        let to = match id {
            "font.bigger" => FONT_SIZES.into_iter().find(|s| *s > pt + 0.05).unwrap_or(pt + 10.0),
            "font.smaller" => FONT_SIZES.into_iter().rev().find(|s| *s < pt - 0.05).unwrap_or(pt - 1.0),
            "font.biggerPt" => pt + 1.0,
            "font.smallerPt" => pt - 1.0,
            _ => return false,
        };
        if !(mindfrei_core::model::FONT_PT_MIN..=mindfrei_core::model::FONT_PT_MAX).contains(&to) {
            self.refuse(gates::name_of(id), if to > pt { gates::BIGGEST } else { gates::SMALLEST });
            return true;
        }
        self.set_label_size(to)
    }

    fn format_label(&mut self, mut p: serde_json::Value) -> bool {
        let Some((id, kind)) = self.written_label() else { return false };
        // ein Klick ins Menüband beendet das Schreiben ohnehin; so nimmt Rückgängig zuerst die Schrift zurück
        if self.paused_label().is_some() {
            self.commit_label_edit();
        }
        p["part"] = json!(if kind == LabelKind::Summary { "summary" } else { "callout" });
        p["id"] = json!(id);
        self.exec("text.format", p);
        true
    }

    /// Die Tasten für die Schrift, während an der Beschriftung geschrieben wird.
    pub(in crate::app) fn label_keys(&mut self, ctx: &egui::Context) {
        for (m, k, id) in writing::KEYS {
            let font = KEYS.iter().any(|f| f.0 == id) || id.starts_with("font.");
            if font && ctx.input_mut(|i| exact::take(i, m, k)) {
                self.run(id);
            }
        }
    }
}
