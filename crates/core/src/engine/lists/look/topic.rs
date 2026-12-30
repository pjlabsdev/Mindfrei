//! Aussehen eines Themas aus XMind und MindManager. Dort gilt jede Angabe für genau dieses Thema.

use super::*;
use crate::model::{Map, NodeId};

/// Deckende Farbe als `#rrggbb`: „#C00000“, „#c00000ff“; durchsichtig oder „none“ = keine.
fn solid(v: &str) -> Option<String> {
    let h = v.trim().strip_prefix('#')?.to_ascii_lowercase();
    let h = if h.len() == 8 && h.is_ascii() { h.strip_suffix("ff")? } else { &h };
    (h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit())).then(|| format!("#{h}"))
}

impl Look {
    /// Aus Angaben mit den Namen, die CSS dafür hat.
    pub(crate) fn topic<'a>(pairs: impl IntoIterator<Item = (&'a str, String)>) -> Look {
        let mut look = Look::default();
        for (key, v) in pairs {
            match key {
                // eine Füllung hat jemand gewählt, auch eine graue
                "background" => look.fill = solid(&v),
                "color" => look.color = solid(&v).as_deref().and_then(color),
                _ => look.css(key, &v),
            }
            if key == "font-weight" {
                look.light = !look.bold;
            }
        }
        look
    }

    /// An ein Thema; `base`: seine übliche Größe in Punkt.
    pub(crate) fn put(&self, m: &mut Map, id: NodeId, base: f32) {
        self.apply(&mut m.nodes[id], base);
        if self.light {
            m.set_bold(id, false);
        }
    }
}
