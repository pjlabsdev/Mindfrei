//! Alter und neuer Text in einem, Wort für Wort verglichen: So zeigt Word eine Textänderung.

/// Woher ein Stück des gemeinsamen Texts stammt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Both,
    /// nur im alten Text: gelöscht
    Old,
    /// nur im neuen Text: eingefügt
    New,
}

/// Beide Texte in einem; die Stücke reihen sich lückenlos aneinander.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Merged {
    pub text: String,
    /// Herkunft und Länge in Bytes
    pub parts: Vec<(Origin, usize)>,
}

impl Merged {
    fn push(&mut self, o: Origin, s: &str) {
        if s.is_empty() {
            return;
        }
        self.text.push_str(s);
        match self.parts.last_mut() {
            Some(p) if p.0 == o => p.1 += s.len(),
            _ => self.parts.push((o, s.len())),
        }
    }

    /// Herkunft des Zeichens, das beim Byte `at` beginnt.
    pub fn origin(&self, at: usize) -> Origin {
        let mut end = 0;
        self.parts.iter().find(|p| {
            end += p.1;
            at < end
        }).map_or(Origin::Both, |p| p.0)
    }
}

/// Mehr Vergleiche lohnen nicht: Dann steht der ganze alte vor dem ganzen neuen Text.
const MOST: usize = 250_000;

/// Wörter und, einzeln, alle Zeichen dazwischen.
fn words(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut from = 0;
    for (i, c) in s.char_indices() {
        if !c.is_alphanumeric() {
            if from < i {
                out.push(&s[from..i]);
            }
            from = i + c.len_utf8();
            out.push(&s[i..from]);
        }
    }
    if from < s.len() {
        out.push(&s[from..]);
    }
    out
}

/// Vergleicht `old` und `new` Wort für Wort. Entfallenes steht vor dem, was an seine Stelle kam.
pub fn merged(old: &str, new: &str) -> Merged {
    let (a, b) = (words(old), words(new));
    let mut out = Merged::default();
    if a.len() * b.len() > MOST {
        out.push(Origin::Old, old);
        out.push(Origin::New, new);
        return out;
    }
    // längste gemeinsame Folge ab (i, j)
    let w = b.len() + 1;
    let mut len = vec![0u32; (a.len() + 1) * w];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            len[i * w + j] = if a[i] == b[j] { len[(i + 1) * w + j + 1] + 1 } else { len[(i + 1) * w + j].max(len[i * w + j + 1]) };
        }
    }
    // Stücke sammeln: gemeinsame Lücke zwischen zwei geänderten Wörtern gehört mit zur Änderung,
    // sonst stünden alt und neu bei mehreren Wörtern hintereinander verschränkt da
    let (mut i, mut j) = (0, 0);
    let (mut gone, mut came, mut gap) = (String::new(), String::new(), String::new());
    while i < a.len() || j < b.len() {
        if i < a.len() && j < b.len() && a[i] == b[j] {
            let blank = a[i].trim().is_empty() && !a[i].contains('\n');
            if blank && !(gone.is_empty() && came.is_empty()) {
                gap.push_str(a[i]);
            } else {
                out.push(Origin::Old, &std::mem::take(&mut gone));
                out.push(Origin::New, &std::mem::take(&mut came));
                out.push(Origin::Both, &std::mem::take(&mut gap));
                out.push(Origin::Both, a[i]);
            }
            (i, j) = (i + 1, j + 1);
            continue;
        }
        if !gap.is_empty() {
            gone.push_str(&gap);
            came.push_str(&gap);
            gap.clear();
        }
        if j >= b.len() || i < a.len() && len[(i + 1) * w + j] >= len[i * w + j + 1] {
            gone.push_str(a[i]);
            i += 1;
        } else {
            came.push_str(b[j]);
            j += 1;
        }
    }
    out.push(Origin::Old, &gone);
    out.push(Origin::New, &came);
    out.push(Origin::Both, &gap);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn show(old: &str, new: &str) -> String {
        let m = merged(old, new);
        let mut at = 0;
        m.parts.iter().fold(String::new(), |mut s, (o, n)| {
            let t = &m.text[at..at + n];
            at += n;
            s.push_str(&match o {
                Origin::Both => t.to_string(),
                Origin::Old => format!("[-{t}]"),
                Origin::New => format!("[+{t}]"),
            });
            s
        })
    }

    #[test]
    fn words_are_compared() {
        assert_eq!(show("Angebot prüfen", "Angebot prüfen"), "Angebot prüfen");
        assert_eq!(show("Angebot prüfen", "Angebot freigeben"), "Angebot [-prüfen][+freigeben]");
        assert_eq!(show("das alte Haus", "das neue Büro"), "das [-alte Haus][+neue Büro]");
        assert_eq!(show("", "neu"), "[+neu]");
        assert_eq!(show("Plan", "Plan 2027"), "Plan[+ 2027]");
        assert_eq!(show("eins\nzwei", "eins\ndrei"), "eins\n[-zwei][+drei]");
    }

    /// Ohne das Neue bleibt der alte Text übrig, ohne das Alte der neue.
    #[test]
    fn both_texts_are_kept() {
        let texts = ["", "a", "a b c", "b c d", "ä ö\nü", "  x  ", "x y x y", "\u{1F642} ok", "a,b;c"];
        for old in texts {
            for new in texts {
                let m = merged(old, new);
                let only = |skip: Origin| -> String { m.text.char_indices().filter(|(i, _)| m.origin(*i) != skip).map(|c| c.1).collect() };
                assert_eq!(only(Origin::New), old);
                assert_eq!(only(Origin::Old), new);
                assert_eq!(m.parts.iter().map(|p| p.1).sum::<usize>(), m.text.len());
            }
        }
        let long = "wort ".repeat(3000);
        assert_eq!(merged(&long, "kurz").parts.len(), 2);
    }
}
