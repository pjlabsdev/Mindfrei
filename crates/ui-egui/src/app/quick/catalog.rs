//! Alle Befehle mit Namen und Register, sortiert in die Auswahlen des Fensters „Weitere Befehle“.

use super::*;
use crate::app::chrome::COMMANDS;

/// Deutscher Name eines Befehls oder eines Menüs
pub fn label_of(id: &str) -> Option<&'static str> {
    crate::app::chrome::label_of(id).or_else(|| menu_of(id).map(|m| m.0))
}

/// Alles, was in der Symbolleiste stehen kann: Menüs und Befehle
pub(super) fn everything() -> impl Iterator<Item = &'static str> {
    MENUS.iter().map(|m| m.1).chain(COMMANDS.iter().map(|c| c.1))
}

/// Name in Symbolleiste, Menü und Listen (übersetzt); kürzer, wo die Befehlssuche mehr erklärt.
pub fn name_of(id: &str) -> String {
    let short = match id {
        "file.autosave" => "AutoSpeichern",
        "file.backstage" => "Startseite",
        "view.present" => "Präsentation",
        "file.exportPage" => "Exportieren …",
        _ => match label_of(id) {
            Some(l) => return crate::app::chrome::command_name(l),
            None => return id.to_string(),
        },
    };
    crate::i18n::tr(short).to_string()
}

/// Einträge des Menüs „⋯“ (in Word: Automatisch speichern, Neu, Öffnen, Speichern … Wiederholen).
pub const MENU: [&str; 15] = [
    "file.autosave", "file.backstage", "file.new", "file.open", "file.recent", "file.save", "file.quickPrint", "file.print", "file.printPage", "spell.dialog", "edit.undo", "edit.redo", "table.insertDialog", "view.fit", "view.present",
];

/// „Häufig verwendete Befehle“
const POPULAR: &[&str] = &[
    "file.autosave", "file.backstage", "file.new", "file.open", "file.recent", "file.save", "file.saveAs", "file.quickPrint", "file.print", "file.printPage", "file.exportPage", "file.export.pdf", "edit.undo", "edit.redo", "edit.cut", "edit.copy",
    "edit.paste", "edit.pasteSpecial", "format.painter", "node.child", "node.sibling", "node.main", "node.floating", "arrow.start", "node.boundary", "node.summary", "node.note", "node.link", "node.imagePick",
    "table.insertDialog", "node.taskEdit", "node.bold", "node.italic", "node.underline", "menu.font", "menu.fontSize", "menu.fontColor", "menu.highlight", "menu.shape", "menu.icons", "menu.designs", "menu.layouts", "menu.table", "font.bigger", "font.smaller", "align.left", "align.center", "align.right", "dialog.font", "dialog.paragraph", "find",
    "find.replace", "spell.dialog", "view.fit", "view.zoom100", "view.collapseAll", "view.expandAll", "view.present", "file.options",
];

/// Auswahl links oben im Fenster („Befehle auswählen“).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    Popular,
    NotInRibbon,
    All,
    /// Register „Datei“ oder eines aus dem Menüband (deutscher Name)
    Tab(&'static str),
}

impl Source {
    pub fn all() -> Vec<Source> {
        let mut v = vec![Source::Popular, Source::NotInRibbon, Source::All, Source::Tab("Datei")];
        v.extend(ribbon::TAB_ORDER.iter().map(|&t| Source::Tab(ribbon::TABS[t])));
        v.extend(["Format", "Linienformat"].map(Source::Tab));
        v.extend(["Schriftkopf", "Papierformat", "Raster", "Gantt", "Bildformat", "Tabellenentwurf", "Tabellenlayout"].map(Source::Tab));
        v
    }

    pub fn label(self) -> String {
        use crate::i18n::{tr, trc, trf};
        match self {
            Source::Popular => tr("Häufig verwendete Befehle").into(),
            Source::NotInRibbon => tr("Befehle nicht im Menüband").into(),
            Source::All => tr("Alle Befehle").into(),
            Source::Tab(t) => trf("Registerkarte „{}“", &[&trc("Register", t)]),
        }
    }

    /// Befehle dieser Auswahl, alphabetisch in der Sprache der Oberfläche.
    pub fn commands(self) -> Vec<&'static str> {
        let mut v: Vec<&'static str> = match self {
            Source::Popular => POPULAR.to_vec(),
            Source::NotInRibbon => everything().filter(|id| tab_of(id).is_none()).collect(),
            Source::All => everything().collect(),
            Source::Tab(t) => everything().filter(|id| tab_of(id) == Some(t)).collect(),
        };
        v.sort_by_cached_key(|id| mindfrei_core::sorting::key(&name_of(id)));
        v.dedup();
        v
    }
}

/// Register, in dem der Befehl zuerst zu finden ist; `None` = nicht im Menüband.
pub fn tab_of(id: &str) -> Option<&'static str> {
    let any = |list: &[&str]| list.iter().any(|p| id.starts_with(p));
    if let Some(m) = menu_of(id) {
        return Some(m.2);
    }
    Some(match id {
        "view.presentFrom" | "view.present" | "view.presentTraverse" | "view.slides" | "file.export.pptx" => "Folien",
        "view.titleBlock" | "node.tagsEdit" | "node.taskEdit" | "node.before" | "node.parent" | "node.child" | "node.sibling" | "node.main" | "node.makeMain" | "node.floating" | "node.sticky" | "node.boundary" | "node.summary"
        | "node.callout" | "node.note" | "node.link" | "node.linkPick" | "node.linkBoth" | "node.imagePick" | "node.screenshot" | "node.commentEdit" | "node.attachment" | "node.remindEdit" | "node.formulaEdit"
        | "table.insertDialog" | "table.fromTextDialog" | "edit.addMultiple" | "arrow.start" | "paper.headerDefault" | "paper.headerNone" | "paper.footerDefault" | "paper.footerNone" | "paper.pageNumber" | "paper.pageNumberNone" => "Einfügen",
        "view.filter" | "view.save" | "view.rules" | "dialog.sums" | "sums.clear" | "rules.clear" | "node.valueEdit" | "edit.series" | "review.duplicates" | "review.backlinks" | "view.back" | "view.sources" => "Daten",
        _ if any(&["filter.", "source."]) => "Daten",
        "words.count" | "review.synonyms" | "review.access" | "review.others" | "review.compare" | "file.inspect" | "speech.toggle" | "node.lock" | "view.comments" | "view.changes" | "file.versions" | "file.mergeVersions" | "file.backup" | "file.protect" => "Überprüfen",
        _ if id.starts_with("arrow.") && id != "arrow.start" => "Linienformat",
        "node.clearIcons" | "node.shadow" | "dialog.topic" => "Format",
        "layout.balance" | "layout.freeMove" | "node.resetPosition" | "line.reset" | "dialog.mapLook" => "Gestalten",
        "style.bgImage" | "dialog.fillEffects" | "dialog.watermark" | "font.allBigger" | "font.allSmaller" | "style.numbering" | "style.default" | "style.defaultReset" | "view.designImport" | "view.designExport" => "Layout",
        "node.up" | "node.down" | "node.indent" | "node.outdent" | "node.bold" | "node.italic" | "node.underline" | "node.strike" | "node.delete" | "node.moveTop"
        | "node.moveBottom" | "node.copyInto" | "node.split" | "node.merge" | "font.bigger" | "font.smaller" | "format.painter" | "format.painterMulti" | "format.default" | "format.defaultReset" | "format.clearChar" | "dialog.font" | "dialog.paragraph"
        | "find" | "find.replace" => "Start",
        "view.sheetManager" | "view.sheetFields" | "view.sheetSave" | "view.sheetImport" | "view.sheetExport" => "Schriftkopf",
        "view.collapseAll" | "view.expandAll" | "node.fold" | "view.paperLight" | "view.paperDark" | "view.paperUi" | "style.grid" | "view.map" | "view.outline" | "view.gantt" | "view.brainstorm" | "view.kanban" | "view.focus" | "view.zen" | "view.ribbon" | "view.darkMode" | "view.minimap" | "view.miniBar" | "view.miniBarFold" | "view.miniBarHome" | "view.panel"
        | "window.new" | "window.twin" | "window.sideBySide" | "window.syncScroll" | "window.next" | "window.prev" | "view.zoom100" | "view.fit" | "view.selection" | "view.lastEdit" | "view.zoomIn" | "view.zoomOut" | "dialog.zoom" => "Ansicht",
        "edit.duplicate" | "edit.cut" | "edit.copy" | "edit.paste" | "edit.pasteSpecial" | "edit.undo" | "edit.redo" | "edit.repeat" | "edit.selectAll" => "Start",
        // steht in der Titelleiste
        "file.autosave" | "help.palette" => return None,
        "node.sortChildren" | "node.sortChildren.desc" | "node.underline.words" => "Start",
        "node.attach" | "node.detach" => "Einfügen",
        "style.coloredLines" | "style.rainbow" => "Gestalten",
        "style.handDrawn" => "Layout",
        _ if any(&["format.lineSpacing.", "node.case.", "format.style."]) => "Start",
        _ if any(&["format.marker.", "node.icon."]) => "Format",
        _ if any(&["node.clipart."]) => "Einfügen",
        _ if any(&["style.shape.", "style.line.", "style.spacing.", "node.alignFree."]) => "Gestalten",
        _ if any(&["palette.", "style.texture.", "style.watermark."]) => "Layout",
        _ if any(&["page.fitOne", "page.fitWidth", "page.printColor", "page.guide.", "page.close", "page.scale.", "page.margins.", "page.number."]) => "Papierformat",
        _ if any(&["titleBlock."]) => "Schriftkopf",
        _ if any(&["view.level."]) => "Ansicht",
        _ if any(&["table.option.", "table.border."]) => "Tabellenentwurf",
        _ if any(&["table.quick."]) => "Einfügen",
        "dialog.gantt" | "dialog.ganttBars" | "task.milestone" | "task.unlink" | "task.keepPlan" | "task.dropPlan" | "file.exportTasks" => "Gantt",
        _ if any(&["view.gantt"]) => "Gantt",
        "help.manual" | "help.keys" | "help.about" | "help.update" | "dev.mode" | "dev.log" | "dev.file" | "dev.mail" => "Hilfe",
        "view.pageTools" => "Papierformat",
        "view.gridSettings" => "Ansicht",
        "style.gridSnap" => "Raster",
        "table.draw" => "Tabellenentwurf",
        _ if any(&["track."]) => "Überprüfen",
        _ if any(&["slide."]) => "Folien",
        _ if any(&["macro."]) => "Ansicht",
        _ if any(&["table."]) => "Tabellenlayout",
        _ if any(&["grid."]) => "Raster",
        _ if any(&["image."]) => "Bildformat",
        _ if any(&["paper.tb.", "paper.frame."]) => "Schriftkopf",
        _ if any(&["paper.", "design."]) => "Layout",
        _ if any(&["layout.", "direction."]) => "Gestalten",
        _ if any(&["node.shape."]) => "Format",
        _ if any(&["spell.", "comment."]) => "Überprüfen",
        _ if any(&["select.", "align.", "format.script."]) => "Start",
        _ if any(&["file."]) => "Datei",
        _ if any(&["tags."]) => "Einfügen",
        _ => return None,
    })
}
