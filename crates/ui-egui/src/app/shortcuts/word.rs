//! Weitere Tastenkürzel aus Word: Datei-Kürzel mit F2 und F12, Groß-/Kleinschreibung und die Tasten der
//! Gliederungsansicht. Sie vergleichen alle Zusatztasten genau.

use super::*;

/// Zusatztasten der Gliederung: Alt+Umschalt, in Word für Mac ⌃⇧ (dort schreibt ⌥⇧ Sonderzeichen).
const OUTLINE: Modifiers = if cfg!(target_os = "macos") { Modifiers { ctrl: true, shift: true, ..Modifiers::NONE } } else { Modifiers { alt: true, shift: true, ..Modifiers::NONE } };

const DIGITS: [Key; 9] = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9];

/// Taste mit genau diesen Zusatztasten verbrauchen.
fn exact(ctx: &egui::Context, m: Modifiers, k: Key) -> bool {
    ctx.input_mut(|i| i.modifiers.matches_exact(m) && i.consume_key(m, k))
}

/// Ziffer der Reihe oben, auch wenn Umschalt daraus ein Zeichen macht („!“ statt 1).
fn digit(ctx: &egui::Context) -> Option<usize> {
    ctx.input_mut(|i| {
        if !i.modifiers.matches_exact(OUTLINE) {
            return None;
        }
        let mut hit = None;
        i.events.retain(|e| match e {
            egui::Event::Key { key, physical_key, pressed: true, .. } => {
                let at = DIGITS.iter().position(|d| d == key || Some(*d) == *physical_key);
                hit = hit.or(at);
                at.is_none()
            }
            _ => true,
        });
        hit.map(|at| at + 1)
    })
}

/// Nächste Schreibweise wie mit Umschalt+F3 in Word: klein, Anfang groß, GROSS, wieder klein.
fn next_case(text: &str) -> &'static str {
    let mut letters = text.chars().filter(|c| c.is_alphabetic());
    let upper = |c: char| c.is_uppercase();
    match letters.next() {
        Some(first) if !upper(first) => "title",
        Some(_) if text.chars().filter(|c| c.is_alphabetic()).count() > 1 && letters.all(upper) => "lower",
        _ => "upper",
    }
}

impl Mindfrei {
    /// Kürzel für Datei und Druck. Vor F12 allein prüfen, denn egui übersieht beim Vergleich die Umschalttaste.
    pub(super) fn word_file_keys(&mut self, ctx: &egui::Context) {
        let cmd = Modifiers::COMMAND;
        if exact(ctx, cmd | Modifiers::SHIFT, Key::F12) || exact(ctx, cmd, Key::F2) {
            self.run("file.print");
        }
        if exact(ctx, Modifiers::SHIFT, Key::F12) {
            self.save(false);
        }
        if exact(ctx, cmd, Key::F12) {
            self.request(Pending::Open);
        }
    }

    /// Kürzel für die gewählten Punkte; nur aufrufen, wenn nicht geschrieben wird.
    pub(super) fn word_topic_keys(&mut self, ctx: &egui::Context) {
        if exact(ctx, Modifiers::SHIFT, Key::F3) {
            let mode = next_case(&self.s.map.nodes[self.s.sel].text);
            self.run(&format!("node.case.{mode}"));
        }
        for (k, id) in [
            (Key::ArrowLeft, "node.outdent"),
            (Key::ArrowRight, "node.indent"),
            (Key::ArrowUp, "node.up"),
            (Key::ArrowDown, "node.down"),
        ] {
            if exact(ctx, OUTLINE, k) {
                self.run(id);
            }
        }
        if exact(ctx, OUTLINE, Key::A) {
            let folded = self.s.map.nodes.iter().any(|n| n.alive && n.folded);
            self.run(if folded { "view.expandAll" } else { "view.collapseAll" });
        }
        if let Some(level) = digit(ctx) {
            self.exec("view.showLevel", json!({"level": level}));
            self.fit_next = true;
        }
    }
}

#[cfg(test)]
mod tests;
