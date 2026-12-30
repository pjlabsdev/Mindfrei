//! Knopf nach dem Einfügen wie in Word: Er steht am eingefügten Punkt und wählt nachträglich, ob
//! Text mit Format, ohne oder als Tabelle kommt. Er verschwindet mit der nächsten Änderung.

use super::*;
use crate::app::icons::Icon;
use crate::app::syslook::{self, icon_item, Tips as _};
use crate::i18n::tr;

pub(super) const ID: &str = "edit.pasteOptions";
pub(super) const NOTHING: &str = "Dafür zuerst etwas einfügen";
const SIZE: f32 = 26.0;

/// Was eingefügt wurde.
#[derive(Clone)]
pub(super) enum What {
    /// eigene Themen
    Own,
    /// fremder Text mit seinem HTML
    Text(String, Option<String>),
}

/// Letztes Einfügen, solange danach nichts geändert wurde.
pub(super) struct Done {
    what: What,
    /// jetzige Art, siehe [`choices`]
    how: String,
    /// Punkt, in den eingefügt wurde
    into: NodeId,
    at: (u32, (u64, u64)),
}

/// Arten mit Symbol und Name.
fn choices(what: &What, cells: bool) -> Vec<(&'static str, Icon, &'static str)> {
    match what {
        What::Own => vec![
            ("all", Icon::Paste, "Alles beibehalten"),
            ("target", Icon::Brush, "Format des Ziels"),
            ("text", Icon::TextColor, "Nur Text"),
            ("topic", Icon::MainBranch, "Ohne Unterpunkte"),
        ],
        What::Text(..) => {
            let mut v = vec![("outline", Icon::Outline, "Als Gliederung"), ("one", Icon::Paste, "Als ein Punkt"), ("plain", Icon::TextColor, "Nur Text, ohne Links")];
            if cells {
                v.insert(0, ("table", Icon::Table, "Als Tabelle"));
            }
            v
        }
    }
}

impl Mindfrei {
    /// Nach dem Einfügen merken, womit es sich ändern lässt.
    pub(super) fn note_paste(&mut self, what: What, how: &str, into: NodeId) {
        self.pasted = Some(Done { what, how: how.into(), into, at: (self.document, self.s.revision()) });
    }

    pub(super) fn can_change_paste(&self) -> bool {
        self.pasted.as_ref().is_some_and(|d| d.at == (self.document, self.s.revision()))
    }

    /// Das letzte Einfügen zurücknehmen und in anderer Art wiederholen: Im Verlauf bleibt ein Schritt.
    pub(super) fn paste_again(&mut self, how: &str) {
        let Some(d) = self.pasted.take().filter(|d| d.at == (self.document, self.s.revision())) else { return self.refuse(gates::name_of(ID), NOTHING) };
        if d.how == how {
            self.pasted = Some(d);
            return;
        }
        self.exec("edit.undo", json!({}));
        if !self.s.map.nodes.get(d.into).is_some_and(|n| n.alive) {
            return;
        }
        self.multi.clear();
        self.s.sel = d.into;
        match d.what {
            What::Own => self.paste_own(how),
            What::Text(t, html) => {
                self.clip.html = html.filter(|_| how != "plain");
                let links = self.beh.paste_links && how != "plain";
                self.paste_foreign(t, how, links);
            }
        }
    }

    fn paste_choices(&self) -> Vec<(&'static str, Icon, &'static str)> {
        self.pasted.as_ref().map(|d| choices(&d.what, matches!(&d.what, What::Text(t, html) if mindfrei_core::table::is_cells(t) || mindfrei_core::engine::is_table(t, html.as_deref())))).unwrap_or_default()
    }

    /// Der Knopf rechts unter dem Punkt `node`.
    pub(super) fn paste_button(&mut self, ctx: &egui::Context, node: Rect, area: Rect) {
        if !self.can_change_paste() {
            self.pasted = None;
            return;
        }
        if !self.beh.paste_button || !area.contains(node.center()) {
            return;
        }
        let k = ribbon::Tok::of(self.theme());
        let room = area.shrink(4.0);
        let pos = pos2((node.right() + 4.0).min(room.right() - 2.0 * SIZE), (node.bottom() + 4.0).min(room.bottom() - SIZE));
        let mut chosen = None;
        egui::Area::new(egui::Id::unique("pj_paste_button")).order(egui::Order::Middle).fixed_pos(pos).show(ctx, |ui| {
            let (r, resp) = ui.allocate_exact_size(vec2(SIZE + 14.0, SIZE), Sense::click());
            let p = ui.painter();
            p.rect(r.shrink(0.5), 5.0, if resp.hovered() { k.hover } else { k.menu_bg }, Stroke::new(1.0, k.border), StrokeKind::Inside);
            icons::paint(p, Rect::from_center_size(pos2(r.left() + SIZE / 2.0 + 1.0, r.center().y), Vec2::splat(18.0)), Icon::Paste, k.text, k.accent);
            syslook::chevron(p, pos2(r.right() - 9.0, r.center().y), k.dim);
            let resp = resp.tip_icon(tr("Einfügeoptionen: wie der Inhalt eingefügt wird"));
            if std::mem::take(&mut self.paste_menu_due) {
                egui::Popup::open_id(ui.ctx(), egui::Popup::default_response_id(&resp));
            }
            let now = self.pasted.as_ref().map(|d| d.how.clone()).unwrap_or_default();
            syslook::popup(&resp).show(|ui| {
                syslook::menu_head(ui, tr("Einfügeoptionen"));
                for (id, icon, name) in self.paste_choices() {
                    if icon_item(ui, icon, name, gate(id != now, "So ist es schon eingefügt")).clicked() {
                        chosen = Some(id);
                        ui.close();
                    }
                }
            });
        });
        if let Some(how) = chosen {
            self.paste_again(how);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_way_of_pasting_can_change_afterwards() {
        let mut p = surfaces::start(|_| {});
        let root = p.app.s.map.root;
        let n = p.app.s.map.count();
        p.app.s.sel = root;
        p.app.paste_text(Some("Eins\n  Zwei\nwww.beispiel.de".into()));
        p.frames(vec![], 3);
        assert!(p.app.s.map.count() == n + 3 && p.app.can_change_paste());
        let steps = p.app.s.undo.len();
        p.app.paste_again("one");
        assert!(p.app.s.map.count() == n + 1 && p.app.s.undo.len() == steps);
        p.app.paste_again("plain");
        assert!(p.app.s.map.count() == n + 3 && p.app.s.map.nodes.iter().filter(|x| x.alive).all(|x| x.link.as_deref() != Some("https://www.beispiel.de")));
        p.app.exec("node.addChild", json!({"text": "Neu"}));
        p.frames(vec![], 2);
        assert!(!p.app.can_change_paste() && !p.app.gate(ID).open());
    }

    #[test]
    fn own_topics_change_to_plain_text() {
        let mut p = surfaces::start(|_| {});
        p.app.exec("node.font", json!({"id": 3, "bold": true}));
        p.app.s.sel = 3;
        p.app.copy(None);
        p.app.s.sel = 1;
        let text = p.app.last_copy.clone();
        p.app.paste_text(Some(text));
        assert!(p.app.s.map.nodes[p.app.s.sel].bold);
        p.app.paste_again("text");
        assert!(!p.app.s.map.nodes[p.app.s.sel].bold && p.app.s.map.nodes[p.app.s.sel].parent == Some(1));
    }
}
