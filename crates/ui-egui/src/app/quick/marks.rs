//! Verwandte Befehle teilen sich ein Symbol und unterscheiden sich durch ein Zeichen unten rechts.

use super::look::rgb;
use super::*;

/// Zeichen unten rechts am Symbol
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Badge {
    None,
    /// höchstens drei Zeichen, in jeder Sprache verständlich
    Text(&'static str),
    /// zweites Symbol, klein
    Mini(Icon),
    /// zweifarbiger Punkt
    Dot(u32, u32),
    /// klappt ein Menü auf
    Menu,
    Plus,
    Cross,
    Up,
    Down,
    Left,
    Right,
    Horizontal,
    Vertical,
    Check,
}

/// Grundform und Zeichen eines Befehls
pub fn marked(id: &'static str) -> (Icon, Badge) {
    use Badge::*;
    const TOPIC: Badge = Mini(Icon::ShapeRounded);
    const MAP: Badge = Mini(Icon::LayoutMind);
    const SET: Badge = Mini(Icon::Settings);
    // Dateiart, Maßstab, Fortschritt: der Wert selbst
    for (p, short) in [("file.export.", 4), ("page.scale.", 3), ("format.lineSpacing.", 4), ("arrow.width.", 3), ("task.progress.", 3), ("style.spacing.", 3)] {
        if let Some(v) = id.strip_prefix(p) {
            return (icon_of(id), Text(v.get(..short).unwrap_or(v)));
        }
    }
    if let Some(v) = id.strip_prefix("paper.").filter(|v| crate::page::PAPERS.iter().any(|p| p.id == *v)) {
        return (Icon::Paper, Text(match v {
            "Letter" => "US",
            "Legal" => "LG",
            "Tabloid" => "TB",
            _ => v.strip_prefix("ANSI-").unwrap_or(v.get(..2).unwrap_or(v)),
        }));
    }
    if let Some(v) = id.strip_prefix("grid.major.").filter(|v| *v != "0") {
        return (Icon::GridMajor, Text(v));
    }
    match id {
        // Datei
        "file.autosave" => (Icon::Save, Text("A")),
        "file.saveAs" => (Icon::Save, Mini(Icon::Edit)),
        "file.backup" => (Icon::Save, Mini(Icon::Recent)),
        "file.newPage" => (Icon::New, Mini(Icon::Design)),
        "page.add" => (Icon::New, Plus),
        "file.printPage" => (Icon::Print, Mini(Icon::Paper)),
        "page.printColor" => (Icon::Print, Dot(0xE0503C, 0x3F8FD9)),
        "file.merge" => (Icon::Import, MAP),
        "file.mergeVersions" => (Icon::Compare, Plus),
        "file.mergePages" => (Icon::Import, Mini(Icon::Paper)),
        "file.importFolder" => (Icon::Import, Mini(Icon::Open)),
        "file.exportBranch" => (Icon::Export, Mini(Icon::Child)),
        "file.exportCalendar" => (Icon::Export, Mini(Icon::Gantt)),
        "file.exportBatch" => (Icon::Export, Mini(Icon::Duplicate)),
        "settings.export" => (Icon::Settings, Right),
        "settings.import" => (Icon::Settings, Down),
        "dev.mode" => (Icon::Macro, Check),
        "dev.log" => (Icon::Macro, Mini(Icon::Search)),
        "dev.file" => (Icon::Macro, Mini(Icon::Open)),
        "dev.mail" => (Icon::Macro, Right),
        "help.palette" => (Icon::Search, Mini(Icon::Command)),
        "window.minimize" => (Icon::Minus, None),
        "window.new" => (Icon::Windows, Plus),
        "window.twin" => (Icon::Windows, Mini(Icon::Duplicate)),
        "window.sideBySide" => (Icon::Windows, Mini(Icon::ColsEven)),
        "window.syncScroll" => (Icon::Windows, Down),
        "window.next" => (Icon::Windows, Right),
        "window.prev" => (Icon::Windows, Left),
        "menu.windows" => (Icon::Windows, Menu),
        "quick.customize" => (Icon::Ribbon, SET),
        "quick.toggle" => (Icon::Ribbon, Check),
        "quick.below" => (Icon::Ribbon, Down),
        // Kopieren und Einfügen
        "edit.copy.text" => (Icon::Copy, Text("A")),
        "edit.copy.topic" => (Icon::Copy, TOPIC),
        "format.copy" => (Icon::Copy, Mini(Icon::Brush)),
        "node.copyInto" => (Icon::Copy, Mini(Icon::Child)),
        "image.copy" => (Icon::Copy, Mini(Icon::Image)),
        "edit.paste.text" => (Icon::Paste, Text("A")),
        "edit.paste.topic" => (Icon::Paste, TOPIC),
        "edit.paste.target" => (Icon::Paste, MAP),
        "edit.pasteSpecial" => (Icon::Paste, SET),
        "edit.pasteOptions" => (Icon::Paste, Mini(Icon::ClearFormat)),
        "rules.clear" => (Icon::Rules, Mini(Icon::Close)),
        "sums.clear" => (Icon::Sum, Mini(Icon::Close)),
        "template.save" => (Icon::Save, Mini(Icon::Paper)),
        "source.import" => (Icon::Import, Mini(Icon::Sources)),
        "file.properties" => (Icon::InspectDoc, Mini(Icon::Edit)),
        "file.protectChanges" => (Icon::Protect, Mini(Icon::Edit)),
        "file.unlock" => (Icon::Protect, Check),
        "format.paste" => (Icon::Paste, Mini(Icon::Brush)),
        "format.painterMulti" => (Icon::Brush, Plus),
        "find.next" => (Icon::Search, Down),
        "find.prev" => (Icon::Search, Up),
        // Themen
        "node.parent" => (Icon::Child, Up),
        "node.split" => (Icon::Child, Mini(Icon::Cut)),
        "node.merge" => (Icon::Child, Mini(Icon::CellMerge)),
        "edit.addMultiple" => (Icon::Child, Plus),
        "node.before" => (Icon::Sibling, Up),
        "node.attach" => (Icon::Floating, Mini(Icon::Child)),
        "node.detach" => (Icon::Floating, Mini(Icon::Cut)),
        "layout.freeMove" => (Icon::Floating, MAP),
        "node.sticky" => (Icon::Note, Mini(Icon::Floating)),
        "node.shape.sticky" => (Icon::Note, TOPIC),
        "node.home" => (Icon::LayoutMind, Mini(Icon::Focus)),
        "node.openLink" => (Icon::Link, Right),
        "node.linkRemove" => (Icon::Link, Cross),
        "edit.copy.link" => (Icon::Link, Mini(Icon::Copy)),
        "node.linkPick" => (Icon::Link, TOPIC),
        "node.linkBoth" => (Icon::Link, Horizontal),
        "node.attachment" => (Icon::Open, Mini(Icon::Link)),
        "node.shadow" => (Icon::Shadow, None),
        "menu.topicEffects" => (Icon::Shadow, TOPIC),
        "node.clearIcons" => (Icon::Smiley, Cross),
        "node.remindEdit" => (Icon::Task, Mini(Icon::Recent)),
        "tags.manage" => (Icon::Tag, SET),
        "tags.groupsEdit" => (Icon::Tag, Mini(Icon::Duplicate)),
        "node.sortChildren" => (Icon::Sort, Mini(Icon::Child)),
        "node.sortChildren.desc" => (Icon::Sort, Down),
        "comment.edit" => (Icon::Comment, Mini(Icon::Edit)),
        "comment.deleteResolved" => (Icon::CommentDelete, Check),
        "comment.deleteTopic" => (Icon::CommentDelete, TOPIC),
        "comment.deleteAll" => (Icon::CommentDelete, MAP),
        "spell.options" => (Icon::Spelling, SET),
        "track.acceptAll" => (Icon::ChangeAccept, MAP),
        "track.rejectAll" => (Icon::ChangeReject, MAP),
        "track.acceptAllStop" => (Icon::ChangeAccept, Mini(Icon::TrackChanges)),
        "track.rejectAllStop" => (Icon::ChangeReject, Mini(Icon::TrackChanges)),
        "menu.allChanges" => (Icon::ChangeAccept, Mini(Icon::ChangeReject)),
        "track.markup.simple" => (Icon::Markup, Text("1")),
        "track.markup.all" => (Icon::Markup, Text("2")),
        "track.markup.none" => (Icon::Markup, Text("3")),
        "track.markup.original" => (Icon::Markup, Text("0")),
        "spell.toggle" => (Icon::Spelling, Check),
        "dialog.topic" => (Icon::FormatPane, None),
        "dialog.watermark" => (Icon::Watermark, SET),
        "dialog.mapLook" => (Icon::LayoutMind, SET),
        "dialog.font" => (Icon::TextColor, SET),
        "dialog.paragraph" => (Icon::LineSpacing, SET),
        "font.biggerPt" => (Icon::FontBigger, Text("1")),
        "font.smallerPt" => (Icon::FontSmaller, Text("1")),
        "font.allBigger" => (Icon::FontBigger, MAP),
        "font.allSmaller" => (Icon::FontSmaller, MAP),
        // Auswählen
        "select.branch" => (Icon::Selection, Mini(Icon::Child)),
        "select.sameLevel" => (Icon::Selection, Mini(Icon::Sibling)),
        "select.nextLevel" => (Icon::Selection, Right),
        "select.sameType" => (Icon::Selection, TOPIC),
        "select.invert" => (Icon::Selection, Horizontal),
        "select.with.task" => (Icon::Selection, Mini(Icon::Task)),
        "select.with.callout" => (Icon::Selection, Mini(Icon::Callout)),
        "select.with.floating" => (Icon::Selection, Mini(Icon::Floating)),
        "select.with.locked" => (Icon::Selection, Mini(Icon::Lock)),
        "arrow.shape.curve" => (Icon::Relation, Mini(Icon::LineCurve)),
        "arrow.shape.straight" => (Icon::Relation, Mini(Icon::LineStraight)),
        "arrow.shape.elbow" => (Icon::Relation, Mini(Icon::LineElbow)),
        "arrow.resetBend" => (Icon::ResetLine, Mini(Icon::Relation)),
        "arrow.format" => (Icon::Relation, SET),
        "arrow.delete" => (Icon::Relation, Cross),
        "menu.relationColor" => (Icon::Relation, Mini(Icon::PenColor)),
        "menu.relationWidth" => (Icon::Relation, Mini(Icon::LineTaper)),
        "menu.relationSide" => (Icon::Relation, Mini(Icon::SnapGrid)),
        "menu.relationJump" => (Icon::Relation, Mini(Icon::LineSwap)),
        "arrow.waypoint" => (Icon::LineElbow, Plus),
        "arrow.waypointClear" => (Icon::LineElbow, Cross),
        "arrow.jump.arc" => (Icon::LineCurve, Mini(Icon::Relation)),
        "arrow.jump.gap" => (Icon::LineStraight, Mini(Icon::Relation)),
        "arrow.jump.none" => (Icon::Relation, Text("0")),
        "select.with.arrow" => (Icon::Selection, Mini(Icon::Relation)),
        "select.with.note" => (Icon::Selection, Mini(Icon::Note)),
        "select.with.boundary" => (Icon::Selection, Mini(Icon::Boundary)),
        "select.with.summary" => (Icon::Selection, Mini(Icon::Summary)),
        "view.selection" => (Icon::Selection, Mini(Icon::Zoom)),
        "view.lastEdit" => (Icon::Recent, Mini(Icon::Edit)),
        // Map und Ansicht
        "direction.both" => (Icon::LayoutLogic, Horizontal),
        "direction.vertical" => (Icon::LayoutLogic, Vertical),
        "direction.left" => (Icon::LayoutLogic, Left),
        "direction.right" => (Icon::LayoutLogic, Right),
        "direction.up" => (Icon::LayoutLogic, Up),
        "direction.down" => (Icon::LayoutLogic, Down),
        "style.shape.plain" | "style.shape.rect" | "style.shape.rounded" | "style.shape.capsule" | "style.shape.underline" => (icon_of(id), MAP),
        "style.handDrawn" => (Icon::PenColor, Mini(Icon::LineCurve)),
        "style.bgImage" => (Icon::Image, Mini(Icon::Paper)),
        "style.watermark.none" => (Icon::Watermark, Cross),
        "style.watermark.Entwurf" => (Icon::Watermark, Mini(Icon::Edit)),
        "style.watermark.Vertraulich" => (Icon::Watermark, Mini(Icon::Lock)),
        "style.watermark.Intern" => (Icon::Watermark, Mini(Icon::Home)),
        "style.watermark.Muster" => (Icon::Watermark, Mini(Icon::Duplicate)),
        "view.outlineNarrow" => (Icon::Outline, Left),
        "view.outlineWide" => (Icon::Outline, Horizontal),
        "view.paperUi" => (Icon::Paper, Mini(Icon::Ribbon)),
        "view.uiDark" => (Icon::Ribbon, Mini(Icon::Moon)),
        "view.uiLight" => (Icon::Ribbon, Mini(Icon::Sun)),
        "view.uiSystem" => (Icon::Ribbon, Text("A")),
        "edit.repeat" => (Icon::Redo, Mini(Icon::Plus)),
        "view.miniBarHome" => (Icon::MiniBar, Mini(Icon::Undo)),
        "view.gridSettings" => (Icon::Grid, SET),
        "grid.kind.lines" => (Icon::Grid, Mini(Icon::LineStraight)),
        "grid.preset.dots" => (Icon::GridDots, Text("10")),
        "grid.preset.dots5" => (Icon::GridDots, Text("5")),
        "grid.preset.squared" => (Icon::Grid, Text("5")),
        "grid.preset.millimeter" => (Icon::Grid, Text("1")),
        "grid.preset.drawing" => (Icon::Grid, Mini(Icon::Edit)),
        "grid.major.0" => (Icon::GridMajor, Cross),
        "grid.anchor.corner" => (Icon::GridAnchor, Left),
        "grid.anchor.center" => (Icon::GridAnchor, Mini(Icon::Focus)),
        "grid.print" => (Icon::Print, Mini(Icon::Grid)),
        "grid.default" => (Icon::Save, Mini(Icon::Grid)),
        "grid.reset" => (Icon::Grid, Mini(Icon::Undo)),
        "style.default" => (Icon::Save, Mini(Icon::ThemeColors)),
        "style.defaultReset" => (Icon::ThemeColors, Mini(Icon::Undo)),
        "format.default" => (Icon::Save, Mini(Icon::Brush)),
        "format.defaultReset" => (Icon::Brush, Mini(Icon::Undo)),
        "grid.close" => (Icon::Close, Mini(Icon::Grid)),
        "menu.gridColor" => (Icon::Grid, Mini(Icon::PenColor)),
        "grid.align" => (Icon::SnapGrid, TOPIC),
        "grid.alignAll" => (Icon::SnapGrid, MAP),
        "kanban.sort.progress" => (Icon::Kanban, Text("%")),
        "kanban.sort.text" => (Icon::Kanban, Text("AZ")),
        "kanban.sort.priority" => (Icon::Kanban, Text("!")),
        "kanban.sort.due" => (Icon::Kanban, Mini(Icon::Recent)),
        "view.ganttToday" => (Icon::Gantt, Down),
        "view.ganttYear" => (Icon::Gantt, Text("365")),
        "view.ganttWeeks" => (Icon::Gantt, Text("52")),
        "view.ganttWeekLabel" => (Icon::Gantt, Text("KW")),
        "view.ganttCritical" => (Icon::Gantt, Mini(Icon::Relation)),
        "view.ganttBaseline" => (Icon::Gantt, Mini(Icon::Recent)),
        "view.ganttOverdue" => (Icon::Gantt, Text("!")),
        "view.ganttSummary" => (Icon::Gantt, Horizontal),
        "dialog.gantt" => (Icon::Gantt, SET),
        "dialog.ganttBars" => (Icon::Gantt, Mini(Icon::Edit)),
        "file.reveal" => (Icon::Open, Right),
        "file.copyPath" => (Icon::Copy, Mini(Icon::Link)),
        "slide.add" => (Icon::SlideSorter, Plus),
        "slide.clear" => (Icon::SlideSorter, Cross),
        // Blatt und Schriftkopf
        "page.delete" => (Icon::New, Cross),
        "page.fitOne" => (Icon::Paper, Mini(Icon::Fit)),
        "page.fitWidth" => (Icon::Paper, Horizontal),
        "page.close" => (Icon::Close, Mini(Icon::Paper)),
        "page.guide.margin" => (Icon::Margins, Check),
        "page.guide.breaks" => (Icon::Paper, Mini(Icon::Cut)),
        "page.guide.info" => (Icon::Paper, Mini(Icon::Info)),
        "paper.auto" => (Icon::Paper, Text("A")),
        "paper.fix" => (Icon::Paper, Mini(Icon::Lock)),
        "paper.realign" => (Icon::Paper, Mini(Icon::Focus)),
        "paper.custom" => (Icon::Paper, Mini(Icon::Edit)),
        "paper.none" => (Icon::Paper, Cross),
        "view.pageTools" => (Icon::Paper, SET),
        "paper.headerNone" | "paper.footerNone" | "paper.pageNumberNone" => (icon_of(id), Cross),
        "view.titleBlock" => (Icon::Frame, Mini(Icon::Edit)),
        "view.sheetManager" => (Icon::Frame, SET),
        "view.sheetSave" => (Icon::Frame, Mini(Icon::Save)),
        "view.sheetImport" => (Icon::Import, Mini(Icon::Frame)),
        "view.designImport" => (Icon::Import, Mini(Icon::ThemeColors)),
        "view.designExport" => (Icon::Export, Mini(Icon::ThemeColors)),
        "view.sheetExport" => (Icon::Export, Mini(Icon::Frame)),
        "titleBlock.toggle" => (Icon::Frame, Check),
        "titleBlock.close" => (Icon::Close, Mini(Icon::Frame)),
        "titleBlock.filing" => (Icon::Frame, Left),
        "titleBlock.zones" => (Icon::Frame, Mini(Icon::Grid)),
        "titleBlock.pages.all" => (Icon::Frame, Text("1–n")),
        "titleBlock.pages.first" => (Icon::Frame, Text("1")),
        "titleBlock.pages.last" => (Icon::Frame, Text("n")),
        "node.underline.words" => (Icon::Underline, Text("W")),
        "titleBlock.auto" => (Icon::Fields, Text("A")),
        "titleBlock.fieldAdd" => (Icon::Fields, Plus),
        "titleBlock.fieldRemove" => (Icon::Fields, Cross),
        "titleBlock.fieldEdit" => (Icon::Fields, Mini(Icon::Edit)),
        "titleBlock.fieldForward" => (Icon::Fields, Left),
        "titleBlock.fieldBack" => (Icon::Fields, Right),
        "titleBlock.fieldBig" => (Icon::Fields, Mini(Icon::FontBigger)),
        "paper.frame.none" => (Icon::Frame, Cross),
        "paper.frame.simple" => (Icon::Frame, Mini(Icon::ShapeRect)),
        "paper.tb.standard" => (Icon::Frame, Text("0")),
        "paper.tb.compact" => (Icon::Frame, Mini(Icon::Compress)),
        "paper.tb.technical" => (Icon::Frame, Mini(Icon::Margins)),
        "paper.tb.project" => (Icon::Frame, Mini(Icon::Gantt)),
        "paper.tb.minimal" => (Icon::Frame, Text("T")),
        "paper.tb.iso7200" => (Icon::Frame, Text("ISO")),
        "paper.tb.workshop" => (Icon::Frame, Mini(Icon::Brush)),
        "paper.tb.building" => (Icon::Frame, Mini(Icon::MainBranch)),
        "paper.tb.quality" => (Icon::Frame, Mini(Icon::Protect)),
        "paper.tb.meeting" => (Icon::Frame, Mini(Icon::Comment)),
        // Bild
        "image.tab" => (Icon::Image, SET),
        "image.saveAs" => (Icon::Save, Mini(Icon::Image)),
        "image.remove" => (Icon::Image, Cross),
        "image.reset" => (Icon::Image, Mini(Icon::Undo)),
        "image.resetAdjust" => (Icon::Brightness, Mini(Icon::Undo)),
        "image.embed" => (Icon::Embed, Mini(Icon::Image)),
        "image.format" => (Icon::Image, Mini(Icon::FormatPane)),
        "image.shadow" => (Icon::Shadow, Mini(Icon::Image)),
        "image.size100" => (Icon::Image, Text("1:1")),
        "image.flipH" => (Icon::Flip, Horizontal),
        "image.flipV" => (Icon::Flip, Vertical),
        "image.at.top" => (Icon::PicturePos, Up),
        "image.at.bottom" => (Icon::PicturePos, Down),
        "image.at.left" => (Icon::PicturePos, Left),
        "image.at.right" => (Icon::PicturePos, Right),
        "image.color.none" => (Icon::PictureColor, Cross),
        "image.color.gray" => (Icon::PictureColor, Dot(0x6B6B6B, 0xB4B4B4)),
        "image.color.sepia" => (Icon::PictureColor, Dot(0x7A5230, 0xC9A26B)),
        "image.color.blackwhite" => (Icon::PictureColor, Dot(0x101010, 0xF4F4F4)),
        "image.color.invert" => (Icon::PictureColor, Dot(0xE8645A, 0x179BA5)),
        "image.color.warm" => (Icon::PictureColor, Dot(0xE0503C, 0xF2A33A)),
        "image.color.cool" => (Icon::PictureColor, Dot(0x2F6FC4, 0x7CC4E8)),
        "image.filter.none" => (Icon::Effects, Cross),
        "image.filter.blur" => (Icon::Effects, Mini(Icon::Transparency)),
        "image.filter.sharpen" => (Icon::Effects, Mini(Icon::Focus)),
        "image.filter.mosaic" => (Icon::Effects, Mini(Icon::Grid)),
        // Tabelle
        "table.insertDialog" => (Icon::Table, Plus),
        "table.fromTextDialog" => (Icon::Table, Text("A")),
        "node.tableEdit" => (Icon::Table, Mini(Icon::Edit)),
        "table.clear" => (Icon::Table, Mini(Icon::Eraser)),
        "table.sortDialog" => (Icon::Table, Mini(Icon::Sort)),
        "table.recalc" => (Icon::Fx, Mini(Icon::Update)),
        "table.fit.content" => (Icon::TableFit, Text("A")),
        "table.fit.window" => (Icon::TableFit, Mini(Icon::Fit)),
        "table.fit.fixed" => (Icon::TableFit, Mini(Icon::Lock)),
        "table.quick.compare" => (Icon::Table, Horizontal),
        "table.quick.calendar" => (Icon::Table, Text("31")),
        "table.quick.costs" => (Icon::Table, Text("€")),
        "table.quick.matrix" => (Icon::Table, Mini(Icon::Grid)),
        "table.quick.schedule" => (Icon::Table, Mini(Icon::Recent)),
        "table.quick.list" => (Icon::Table, Mini(Icon::Numbering)),
        // Menüs mit einer Grundform, die es schon gibt
        "menu.font" => (Icon::TextColor, Mini(Icon::ChangeCase)),
        "menu.topicStyles" => (Icon::TextColor, Mini(Icon::Design)),
        "menu.branchColor" => (Icon::Marker, Mini(Icon::LineCurve)),
        "menu.branchLine" => (Icon::LineCurve, TOPIC),
        "menu.paperMode" => (Icon::PaperMode, Menu),
        "menu.paperColor" => (Icon::Paper, Mini(Icon::Marker)),
        "menu.sheetBehaviour" => (Icon::Lock, Mini(Icon::Paper)),
        "menu.scale" => (Icon::Paper, Mini(Icon::Zoom)),
        "menu.sheetTemplates" => (Icon::Frame, Mini(Icon::Design)),
        "menu.sheetPages" => (Icon::Frame, Mini(Icon::Paper)),
        "menu.sheetSize" => (Icon::Frame, Mini(Icon::Zoom)),
        "menu.fieldWidth" => (Icon::Fields, Horizontal),
        "menu.pictureShape" => (Icon::Image, TOPIC),
        "menu.pictureFrame" => (Icon::Image, Mini(Icon::ShapeRect)),
        "menu.mapFont" => (Icon::ChangeCase, MAP),
        "menu.pictureSize" => (Icon::Image, Mini(Icon::TopicSize)),
        "menu.tableStyles" => (Icon::Table, Mini(Icon::Design)),
        "menu.tableSelect" => (Icon::Table, Mini(Icon::Selection)),
        "menu.shading" => (Icon::Table, Mini(Icon::Shading)),
        "menu.penLine" => (Icon::PenColor, Mini(Icon::LineStraight)),
        "menu.penWidth" => (Icon::PenColor, Mini(Icon::LineTaper)),
        _ if id.starts_with("menu.") => (icon_of(id), Menu),
        _ => (icon_of(id), None),
    }
}

/// Blau wie in den Symboldateien, je nachdem ob die Linien hell oder dunkel sind
pub(super) fn blue(c: Color32) -> Color32 {
    rgb(if light(c) { 0x6FB3F2 } else { 0x1E6FD9 })
}

fn light(c: Color32) -> bool {
    u32::from(c.r()) + u32::from(c.g()) + u32::from(c.b()) > 3 * 128
}

pub(super) fn badge(p: &egui::Painter, r: Rect, b: Badge, c: Color32, accent: Color32) {
    let u = r.width() / 20.0;
    // Farbe wie in den Symboldateien, einfarbig bei deaktivierten Knöpfen
    let tint = |on_light: u32, on_dark: u32| if c == accent { c } else { rgb(if light(c) { on_dark } else { on_light }) };
    let blue = tint(0x1E6FD9, 0x6FB3F2);
    let at = r.max - vec2(4.5, 4.5) * u;
    let pt = |x: f32, y: f32| at + vec2(x, y) * u;
    let w = |col| Stroke::new(1.4 * u.max(1.0), col);
    let arrow = |dx: f32, dy: f32| {
        let s = w(blue);
        p.line_segment([pt(-3.5 * dx, -3.5 * dy), pt(3.5 * dx, 3.5 * dy)], s);
        for q in [-1.0f32, 1.0] {
            p.line_segment([pt(3.5 * dx, 3.5 * dy), pt(0.5 * dx + 2.8 * q * dy.abs(), 0.5 * dy + 2.8 * q * dx.abs())], s);
        }
    };
    match b {
        Badge::None => {}
        Badge::Text(t) => {
            let size = if t.chars().count() > 2 { 7.5 } else { 9.0 };
            p.text(r.max + vec2(0.5, 1.5) * u, Align2::RIGHT_BOTTOM, t, FontId::new(size * u, draw::family(true)), blue);
        }
        Badge::Mini(icon) => icons::paint(p, Rect::from_min_max(r.max - Vec2::splat(11.0 * u), r.max + Vec2::splat(0.5 * u)), icon, c, accent),
        Badge::Dot(a, b) => {
            // zwei Hälften, damit auch Schwarzweiß in jedem Farbmodus zu sehen ist
            for (i, v) in [a, b].into_iter().enumerate() {
                let half = std::f32::consts::PI;
                let pts = (0..=10).map(|j| at + Vec2::angled(half * (0.5 + i as f32 + j as f32 / 10.0)) * 4.0 * u).collect();
                p.add(egui::Shape::convex_polygon(pts, rgb(v), Stroke::NONE));
            }
            p.circle_stroke(at, 4.0 * u, Stroke::new(0.8, c));
        }
        Badge::Menu => syslook::chevron(p, at, blue),
        Badge::Plus => {
            let s = w(tint(0x3A8F46, 0x7FD08C));
            p.line_segment([pt(-3.5, 0.0), pt(3.5, 0.0)], s);
            p.line_segment([pt(0.0, -3.5), pt(0.0, 3.5)], s);
        }
        Badge::Cross => {
            let s = w(tint(0xC8372D, 0xE8645A));
            p.line_segment([pt(-3.0, -3.0), pt(3.0, 3.0)], s);
            p.line_segment([pt(-3.0, 3.0), pt(3.0, -3.0)], s);
        }
        Badge::Check => {
            p.add(egui::Shape::line(vec![pt(-3.5, 0.0), pt(-1.0, 2.8), pt(3.5, -3.0)], w(tint(0x3A8F46, 0x7FD08C))));
        }
        Badge::Up => arrow(0.0, -1.0),
        Badge::Down => arrow(0.0, 1.0),
        Badge::Left => arrow(-1.0, 0.0),
        Badge::Right => arrow(1.0, 0.0),
        Badge::Horizontal => {
            arrow(1.0, 0.0);
            arrow(-1.0, 0.0);
        }
        Badge::Vertical => {
            arrow(0.0, 1.0);
            arrow(0.0, -1.0);
        }
    }
}
