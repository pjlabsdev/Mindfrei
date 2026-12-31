//! Angefangene Kommentare: Sie bleiben beim Wechsel zu einem anderen Punkt stehen und gehen beim
//! Schließen der Mindmap oder Seite nicht verloren, sondern werden dann abgeschickt.

use super::*;

/// Wohin ein angefangener Text gehört.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Slot {
    New,
    /// Antwort im Thread, der mit dieser Nummer beginnt
    Reply(usize),
    /// neuer Wortlaut des Kommentars mit dieser Nummer
    Edit(usize),
}

impl Slot {
    fn index(self) -> Option<usize> {
        match self {
            Slot::New => None,
            Slot::Reply(i) | Slot::Edit(i) => Some(i),
        }
    }

    fn at(self, i: usize) -> Self {
        match self {
            Slot::New => Slot::New,
            Slot::Reply(_) => Slot::Reply(i),
            Slot::Edit(_) => Slot::Edit(i),
        }
    }
}

pub struct Draft {
    pub id: NodeId,
    pub slot: Slot,
    /// Name und Datum des Kommentars, zu dem der Text gehört: Rückgängig verschiebt die Nummern
    of: (String, String),
    pub text: String,
}

fn stamp(map: &Map, id: NodeId, slot: Slot) -> (String, String) {
    slot.index().and_then(|i| map.nodes[id].comments().into_iter().nth(i)).map(|c| (c.author, c.date)).unwrap_or_default()
}

impl Review {
    pub(in crate::app) fn forget(&mut self) {
        self.drafts.clear();
        self.focus = None;
        self.balloon = None;
        self.comment = None;
        self.searched.clear();
    }

    pub(super) fn draft(&self, id: NodeId, slot: Slot) -> Option<&str> {
        self.drafts.iter().find(|d| d.id == id && d.slot == slot).map(|d| d.text.as_str())
    }

    pub(super) fn set_draft(&mut self, map: &Map, id: NodeId, slot: Slot, text: String) {
        match self.drafts.iter_mut().find(|d| d.id == id && d.slot == slot) {
            Some(d) => d.text = text,
            None => self.drafts.push(Draft { id, slot, of: stamp(map, id, slot), text }),
        }
    }

    pub(super) fn drop_draft(&mut self, id: NodeId, slot: Slot) -> Option<String> {
        let at = self.drafts.iter().position(|d| d.id == id && d.slot == slot)?;
        Some(self.drafts.remove(at).text)
    }

    /// Nummern nachziehen: ab `from` sind `added` Kommentare dazugekommen bzw. `gone` weggefallen.
    pub(super) fn shift_drafts(&mut self, id: NodeId, from: usize, added: usize, gone: usize) {
        self.drafts.retain_mut(|d| {
            let Some(i) = d.slot.index().filter(|&i| d.id == id && i >= from) else { return true };
            d.slot = d.slot.at((i + added).saturating_sub(gone));
            i >= from + gone
        });
    }

    /// Entwürfe an die Map anpassen, die sich auch durch Rückgängig oder andere Befehle ändert. Fehlt
    /// der Kommentar, zu dem ein Text gehört, wird daraus ein neuer Kommentar am selben Punkt.
    pub(super) fn tidy_drafts(&mut self, map: &Map) {
        let mut stray = Vec::new();
        self.drafts.retain_mut(|d| {
            let Some(n) = map.nodes.get(d.id).filter(|n| n.alive) else { return false };
            let Some(i) = d.slot.index() else { return true };
            let list = n.comments();
            let same = |c: &mindfrei_core::comments::Comment| c.author == d.of.0 && c.date == d.of.1;
            if list.get(i).is_some_and(same) {
                return true;
            }
            if let Some(j) = list.iter().position(same) {
                d.slot = d.slot.at(j);
                return true;
            }
            if !d.text.trim().is_empty() {
                stray.push((d.id, std::mem::take(&mut d.text)));
            }
            false
        });
        for (id, text) in stray {
            let text = match self.draft(id, Slot::New) {
                Some(old) if !old.trim().is_empty() => format!("{old}\n{text}"),
                _ => text,
            };
            self.set_draft(map, id, Slot::New, text);
        }
    }
}

impl Mindfrei {
    /// Schickt einen angefangenen Text ab.
    pub(super) fn post(&mut self, id: NodeId, slot: Slot) {
        let Some(text) = self.review.drop_draft(id, slot) else { return };
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        // ein inzwischen aufgelöster Thread nimmt nichts mehr an
        let open = |i: usize| self.s.map.threads(id).iter().any(|t| t.holds(i) && !t.resolved());
        let slot = if slot.index().is_none_or(open) { slot } else { Slot::New };
        if let Slot::Edit(index) = slot {
            if self.s.map.nodes[id].comments()[index].text != text {
                self.exec("node.commentSet", json!({"id": id, "index": index, "text": text}));
            }
            return;
        }
        let mut p = json!({"id": id, "text": text, "author": self.comment_author(), "date": content_ui::local_now()});
        if let Slot::Reply(i) = slot {
            p["replyTo"] = json!(i);
        }
        if let Some(at) = self.exec("node.comment", p).and_then(|v| v["index"].as_u64()) {
            self.review.shift_drafts(id, at as usize, 1, 0);
            self.review.comment = Some((id, at as usize));
            self.review.scroll = true;
        }
    }

    /// Vor dem Wechsel der Seite: alles Angefangene abschicken, auch aus den anderen Fenstern dieser
    /// Mindmap. Sie blättern mit, und dort stünde der Text sonst an einem anderen Punkt.
    pub(in crate::app) fn post_page_drafts(&mut self) {
        self.post_drafts();
        for theirs in windows::drafts_of_twins(self) {
            self.review.drafts = theirs;
            self.post_drafts();
        }
    }

    /// Vor dem Schließen: alles Angefangene abschicken.
    pub(in crate::app) fn post_drafts(&mut self) {
        self.review.tidy_drafts(&self.s.map);
        while let Some((id, slot)) = self.review.drafts.first().map(|d| (d.id, d.slot)) {
            self.post(id, slot);
        }
    }

    /// Name unter neuen Kommentaren (Datei › Einstellungen › Allgemein).
    pub(in crate::app) fn comment_author(&self) -> String {
        let name = self.author.trim();
        if name.is_empty() { crate::i18n::tr("Ich").into() } else { name.into() }
    }

    #[cfg(test)]
    pub(in crate::app) fn start_comment(&mut self, id: NodeId, text: &str) {
        self.review.set_draft(&self.s.map, id, Slot::New, text.into());
    }

    /// Angefangener neuer Kommentar an diesem Punkt.
    #[cfg(test)]
    pub(in crate::app) fn new_comment_text(&self, id: NodeId) -> String {
        self.review.draft(id, Slot::New).unwrap_or_default().into()
    }
}
