//! Fett, Kursiv und Unterstrichen zeigen wie in Word den Anfangsbuchstaben der Sprache
//! (nur Fett selbst ist fett; deutsch F K U, französisch G I S); englisch bleiben es die Symbole B I U.

use super::Icon;
use egui::{vec2, Align2, Color32, FontId, Painter, Rect, Stroke};

/// Buchstaben für Fett, Kursiv, Unterstrichen; `None` = Symboldateien.
fn letters(code: &str) -> Option<[&'static str; 3]> {
    Some(match code {
        "de" => ["F", "K", "U"],
        "fr" => ["G", "I", "S"],
        "es" => ["N", "K", "S"],
        "pt" => ["N", "I", "S"],
        _ => return None,
    })
}

/// Zeichnet den Buchstaben; `false`, wenn `icon` keiner ist oder die Symboldatei gilt.
pub(super) fn paint(p: &Painter, r: Rect, icon: Icon, c: Color32) -> bool {
    let i = match icon {
        Icon::Bold => 0,
        Icon::Italic => 1,
        Icon::Underline => 2,
        _ => return false,
    };
    let Some(l) = letters(crate::i18n::current().code) else { return false };
    let s = r.width() / 20.0;
    let format = egui::TextFormat { font_id: FontId::new(15.0 * s, if i == 0 { crate::app::draw::ui_bold() } else { egui::FontFamily::Proportional }), color: c, italics: i == 1, ..Default::default() };
    let g = p.layout_job(egui::text::LayoutJob::single_section(l[i].into(), format));
    // auf den Buchstaben selbst mitteln, nicht auf die Zeilenhöhe der Schrift
    let ink = g.mesh_bounds;
    let up = if i == 2 { 1.0 * s } else { 0.0 };
    let at = Align2::CENTER_CENTER.align_size_within_rect(ink.size(), r).min - ink.min.to_vec2() - vec2(0.0, up);
    p.galley(at, g, c);
    if i == 2 {
        let y = at.y + ink.max.y + 2.2 * s;
        p.hline((r.center().x - 5.2 * s)..=(r.center().x + 5.2 * s), y, Stroke::new(1.0 * s, c));
    }
    true
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_language_but_english_has_its_letters() {
        for l in crate::i18n::languages() {
            assert_eq!(super::letters(l.code).is_none(), l.code == "en", "{}", l.code);
        }
    }
}
