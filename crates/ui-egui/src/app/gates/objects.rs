//! Bedingungen für Bilder, Beziehungen, Tabellen, Papier und Schriftkopf.

use super::*;
use crate::page::FrameKind;

/// Bild, das nur als Verweis auf eine Datei in der Map steht
pub(in crate::app) fn linked(key: &str) -> bool {
    !key.starts_with("data:") && !key.starts_with("clip:") && !key.contains("://")
}

impl Mindfrei {
    /// Bedingung eines Befehls zu Bild, Beziehung, Tabelle, Papier oder Schriftkopf; `None`: gehört
    /// nicht hierher.
    pub(super) fn object_gate(&self, id: &str) -> Option<Gate> {
        if let Some(what) = id.strip_prefix("arrow.").filter(|w| *w != "start") {
            return Some(self.relation_gate(what));
        }
        if let Some(what) = id.strip_prefix("image.") {
            return Some(self.picture_gate(what));
        }
        if let Some(what) = id.strip_prefix("table.") {
            return Some(self.table_gate(what));
        }
        if id.starts_with("menu.") {
            return self.menu_gate(id);
        }
        self.sheet_gate(id)
    }

    fn relation_gate(&self, what: &str) -> Gate {
        let Some(i) = self.picked_arrow() else { return Gate::closed(NO_RELATION) };
        let a = &self.s.map.arrows[i];
        match what {
            "front" => gate(ArrowLook::of(a).back, "Die Linie liegt schon im Vordergrund"),
            "back" => gate(!ArrowLook::of(a).back, "Die Linie liegt schon im Hintergrund"),
            "resetBend" => gate(a.bend.is_some() || !ArrowLook::of(a).via.is_empty(), "Die Linie ist nicht von Hand gebogen"),
            "waypointClear" => gate(!ArrowLook::of(a).via.is_empty(), "Die Linie hat keine Wegpunkte"),
            _ => Gate::OPEN,
        }
    }

    /// Bilder der Auswahl: Es genügt, wenn der Befehl für eines davon geht.
    fn picture_gate(&self, what: &str) -> Gate {
        use mindfrei_core::imaging::{scale, Frame, Fx};
        let nodes = &self.s.map.nodes;
        let pics: Vec<&crate::model::Node> = self.targets().into_iter().map(|i| &nodes[i]).filter(|n| n.image.is_some()).collect();
        let any = |f: &dyn Fn(&str) -> bool| pics.iter().any(|n| n.image.as_deref().is_some_and(f));
        let g = gate(!pics.is_empty(), NO_PICTURE);
        match what {
            "cropEdit" | "rotateRight" | "rotateLeft" | "flipH" | "flipV" | "compress" => g
                .and(any(&|k| !k.starts_with("clip:")), "Cliparts sind Zeichnungen: Das geht nur mit Bildern")
                .and(any(&mindfrei_core::media::is_embedded), "Das Bild ist nur verknüpft. „Einbetten“ übernimmt es in die Map, dann geht es."),
            "embed" => g.and(any(&linked), "Das Bild ist schon eingebettet"),
            "reset" => g.and(pics.iter().any(|n| Fx::of(n) != Fx::default() || Frame::of(n) != Frame::default() || scale(n) != 1.0), "Am Bild ist nichts geändert"),
            "size100" => g.and(pics.iter().any(|n| scale(n) != 1.0), "Das Bild hat schon seine Standardgröße"),
            "remove" | "tab" => g,
            // Position gilt auch für Cliparts
            _ if what.starts_with("at.") => g,
            _ => g.and(any(&|k| !k.starts_with("clip:")), "Cliparts sind Zeichnungen: Das geht nur mit Bildern"),
        }
    }

    fn table_gate(&self, what: &str) -> Gate {
        if ["insertDialog", "draw"].contains(&what) || what.starts_with("quick.") {
            return Gate::OPEN;
        }
        if what == "fromTextDialog" {
            let n = &self.s.map.nodes[self.s.sel];
            return gate(!self.no_topic(), NO_TOPIC).and(n.table.is_none(), "Der Punkt hat schon eine Tabelle").and(!n.text.trim().is_empty(), "Der Punkt hat keinen Text");
        }
        let Some((id, a)) = self.table_target() else { return Gate::closed(NO_TABLE) };
        let Some(t) = self.table_of(id) else { return Gate::closed(NO_TABLE) };
        let cell = self.cell_cursor().is_some();
        const CELL: &str = "Dafür zuerst eine Zelle der Tabelle anklicken";
        match what {
            "mergeCells" => gate(cell && t.fmt.span(a.0, a.1) != Some((a.2 - a.0 + 1, a.3 - a.1 + 1)), "Dafür zuerst mehrere Zellen markieren (mit der Maus ziehen)"),
            "splitDialog" => gate(cell, CELL),
            "splitHere" => gate(cell, CELL).and(a.0 > 0, "Geteilt wird über der Zeile mit der Einfügemarke. Dafür eine Zelle ab der zweiten Zeile anklicken."),
            "distributeRows" | "sortDialog" => gate(t.rows() > 1, "Die Tabelle hat nur eine Zeile"),
            "distributeCols" => gate(t.cols() > 1, "Die Tabelle hat nur eine Spalte"),
            "border.inside" => gate(a.0 < a.2 || a.1 < a.3, "Innere Linien liegen zwischen den Zellen. Dafür zuerst mehrere Zellen markieren."),
            "border.insideH" => gate(a.0 < a.2, "Diese Linie liegt zwischen zwei Zeilen. Dafür zuerst Zellen untereinander markieren."),
            "border.insideV" => gate(a.1 < a.3, "Diese Linie liegt zwischen zwei Spalten. Dafür zuerst Zellen nebeneinander markieren."),
            "recalc" => gate(t.fmt.cells.values().any(|c| c.formula.is_some()), "In der Tabelle steht noch keine Formel"),
            _ => Gate::OPEN,
        }
    }

    /// Bedingung eines Menüs: dieselbe wie die der Befehle darin.
    fn menu_gate(&self, id: &str) -> Option<Gate> {
        Some(match id {
            "menu.pictureAdjust" | "menu.pictureColor" | "menu.pictureEffects" | "menu.pictureTransparency" => self.picture_gate("adjust"),
            "menu.pictureShape" | "menu.pictureFrame" => self.picture_gate("frame"),
            "menu.pictureCompress" => self.picture_gate("compress"),
            "menu.pictureFlip" => self.picture_gate("flipH"),
            "menu.placeholder" => gate(self.tb_edit.is_some() || self.picked_field().is_some(), NO_FIELD),
            "menu.fieldWidth" => gate(self.picked_field().is_some(), NO_FIELD),
            "menu.sheetBehaviour" => gate(self.page_setup().canvas, NO_PAPER),
            "menu.markup" => self.gate("track.markup.all"),
            "menu.versions" => self.gate("file.versions"),
            "menu.allChanges" => self.gate("track.acceptAll"),
            "menu.commentDelete" => self.gate("comment.deleteAll"),
            _ => match quick::menu_of(id)?.2 {
                "Bildformat" => self.picture_gate("remove"),
                "Linienformat" => gate(self.picked_arrow().is_some(), NO_RELATION),
                "Tabellenentwurf" | "Tabellenlayout" => gate(self.table_target().is_some(), NO_TABLE),
                _ => return None,
            },
        })
    }

    /// Gewähltes Feld des Schriftkopfs
    fn picked_field(&self) -> Option<usize> {
        self.tb_sel.filter(|&i| i < self.page_setup().title_block.fields.len())
    }

    fn sheet_gate(&self, id: &str) -> Option<Gate> {
        if !["titleBlock.", "view.sheet", "page.guide.", "paper.", "style.watermark."].iter().any(|p| id.starts_with(p)) {
            return None;
        }
        let ps = self.page_setup();
        let tb = &ps.title_block;
        let n = tb.fields.len();
        let sel = self.picked_field();
        let field = gate(sel.is_some(), NO_FIELD);
        Some(match id {
            "titleBlock.fieldAdd" => gate(n < crate::page::TITLE_BLOCK_MAX, FIELDS_FULL),
            "titleBlock.fieldEdit" | "titleBlock.fieldBig" => field,
            "titleBlock.fieldRemove" => field.and(n > 1, LAST_FIELD),
            "titleBlock.fieldForward" => field.and(sel.is_some_and(|i| i > 0), FIELD_FIRST),
            "titleBlock.fieldBack" => field.and(sel.is_some_and(|i| i + 1 < n), FIELD_LAST),
            "titleBlock.auto" => gate(tb.custom_layout(), "Die Felder sind schon automatisch angeordnet"),
            "titleBlock.filing" => gate(ps.canvas && ps.frame.on(), "Der Heftrand gehört zum Rahmen. Zuerst einen Rahmen wählen."),
            "titleBlock.zones" => gate(ps.canvas && ps.frame.kind == FrameKind::Norm, NORM_ONLY),
            "view.sheetSave" => gate(n > 0, "Der Schriftkopf hat noch keine Felder"),
            "page.guide.margin" | "page.guide.breaks" | "page.guide.info" => gate(ps.canvas, NO_PAPER),
            "paper.fix" | "paper.realign" => gate(ps.canvas, NO_PAPER)
                .and(!ps.fit_one && !ps.fit_width, FITTED)
                .and(id == "paper.fix" || ps.fixed, NOT_FIXED),
            "paper.headerNone" => gate(ps.header.iter().any(|t| !t.is_empty()), "Es gibt keine Kopfzeile"),
            "paper.footerNone" => gate(ps.footer.iter().any(|t| !t.is_empty()), "Es gibt keine Fußzeile"),
            "paper.pageNumberNone" => gate(ps.header.iter().chain(&ps.footer).any(|t| t.contains("{seite}")), "Es gibt keine Seitenzahlen"),
            "paper.portrait" | "paper.landscape" | "paper.auto" => gate(!ps.canvas || ps.paper != "custom", "Beim eigenen Format bestimmen Breite und Höhe die Ausrichtung"),
            "style.watermark.none" => gate(self.s.map.style.watermark.is_some(), "Die Map hat kein Wasserzeichen"),
            _ => return None,
        })
    }
}
