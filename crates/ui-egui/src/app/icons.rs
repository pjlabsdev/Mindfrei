//! Symbole der Oberfläche (Menüband, Titelleiste, Datei-Seite).
//!
//! Die Symbole sind die von WordCraft (github.com/storytold/wordcraft, MIT OR Apache-2.0,
//! `assets/ui-icons`), gezeichnet wie in Word: Umriss in der Textfarbe (`currentColor`),
//! sparsame Farbakzente (Blau, Rot, Gelb …). Jedes Symbol ist dem Word-Befehl zugeordnet, der
//! dasselbe tut (`svg_name`). resvg rastert sie in genau der Bildschirmgröße und speichert sie
//! zwischen. Ohne Gegenstück (Vorschau von Punktform und Linienart, Mindmap-Befehle wie Unterpunkt,
//! Hauptast, Beziehung, Umrandung – dort findet pj die eigenen verständlicher) und auf wasm zeichnen eigene
//! Vektor-Icons auf einem 16×16-Raster (Technik nach GridCraft, MIT/Apache-2.0).

use egui::epaint::{PathShape, PathStroke};
use egui::{pos2, vec2, Color32, Painter, Pos2, Rect, Stroke};

mod own;
mod own_insert;
mod own_format;
mod own_table;
mod own_picture;
use own::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Underline,
    Strike,
    AlignLeft,
    AlignCenter,
    AlignRight,
    ClearFormat,
    Highlight,
    Settings,
    New,
    Open,
    Save,
    Export,
    Child,
    Sibling,
    MainBranch,
    ToMainBranch,
    Edit,
    Delete,
    Undo,
    Redo,
    Up,
    Down,
    Fold,
    Bold,
    Note,
    Link,
    LayoutMind,
    LayoutLogic,
    LayoutOrg,
    Fit,
    ZoomIn,
    ZoomOut,
    Zoom100,
    CollapseAll,
    ExpandAll,
    Panel,
    Ribbon,
    Search,
    Next,
    Keyboard,
    Info,
    Manual,
    Macro,
    Marker,
    Back,
    Home,
    Close,
    Chevron,
    More,
    Plus,
    Minus,
    Share,
    Moon,
    Command,
    Lock,
    Paste,
    Cut,
    Copy,
    Duplicate,
    Floating,
    Relation,
    Boundary,
    Summary,
    Task,
    Tag,
    Smiley,
    ShapeUnderline,
    ShapeRounded,
    ShapeRect,
    ShapeCapsule,
    ShapePlain,
    LineCurve,
    LineTaper,
    LineElbow,
    LineStraight,
    LineRoundElbow,
    LineArc,
    Spelling,
    Numbering,
    Rainbow,
    Outline,
    Gantt,
    Shadow,
    Present,
    Focus,
    Sort,
    Replace,
    Import,
    Balance,
    Level,
    Image,
    Comment,
    Callout,
    Brush,
    Italic,
    FontBigger,
    FontSmaller,
    /// x² wie Hochgestellt in Word
    Superscript,
    /// x₂ wie Tiefgestellt in Word
    Subscript,
    /// Einzug vergrößern bzw. verkleinern
    Indent,
    Outdent,
    LineSpacing,
    Zoom,
    /// Register Überprüfen, Kopf- und Fußzeile, Wasserzeichen: wie in Word
    Watermark,
    HeaderLine,
    FooterLine,
    PageNumber,
    Language,
    WordCount,
    CommentDelete,
    CommentPrev,
    CommentNext,
    CommentsShow,
    Compare,
    PaperLight,
    TextColor,
    Spacing,
    Grid,
    Zen,
    Selection,
    Print,
    Formula,
    Table,
    Clipart,
    Brainstorm,
    Kanban,
    Embed,
    Update,
    Paper,
    Portrait,
    Landscape,
    ChangeCase,
    /// Tabellen: Griff, Zeichnen, Struktur und Layout
    MoveAll,
    Eraser,
    TableDelete,
    RowAbove,
    RowBelow,
    ColLeft,
    ColRight,
    CellMerge,
    CellSplit,
    TableSplit,
    TableFit,
    RowsEven,
    ColsEven,
    TextTurn,
    CellMargins,
    TableText,
    Shading,
    Borders,
    /// Text in der Zelle: waagrecht und senkrecht je 0 (links/oben) bis 2 (rechts/unten)
    CellAlign(u8, u8),
    Crop,
    RotateRight,
    RotateLeft,
    Flip,
    Brightness,
    Effects,
    Transparency,
    Compress,
    AltText,
    PicturePos,
}

struct G<'a> {
    p: &'a Painter,
    r: Rect,
    s: f32,
}

impl G<'_> {
    fn pt(&self, x: f32, y: f32) -> Pos2 {
        pos2(self.r.left() + x * self.s, self.r.top() + y * self.s)
    }
    fn w(&self, w: f32) -> f32 {
        w * self.s.clamp(1.0, 2.0)
    }
    fn line(&self, pts: &[(f32, f32)], c: Color32, w: f32) {
        let v = pts.iter().map(|&(x, y)| self.pt(x, y)).collect();
        self.p.add(PathShape::line(v, PathStroke::new(self.w(w), c)));
    }
    fn closed(&self, pts: &[(f32, f32)], c: Color32, w: f32) {
        let v = pts.iter().map(|&(x, y)| self.pt(x, y)).collect();
        self.p.add(PathShape::closed_line(v, PathStroke::new(self.w(w), c)));
    }
    fn fill(&self, pts: &[(f32, f32)], c: Color32) {
        let v = pts.iter().map(|&(x, y)| self.pt(x, y)).collect();
        self.p.add(PathShape::convex_polygon(v, c, Stroke::NONE));
    }
    #[allow(clippy::too_many_arguments)]
    fn rect(&self, x: f32, y: f32, w: f32, h: f32, r: f32, fill: Option<Color32>, stroke: Option<Color32>) {
        let rr = Rect::from_min_size(self.pt(x, y), vec2(w, h) * self.s);
        if let Some(f) = fill {
            self.p.rect_filled(rr, r * self.s, f);
        }
        if let Some(c) = stroke {
            self.p.rect_stroke(rr, r * self.s, Stroke::new(self.w(1.1), c), egui::StrokeKind::Inside);
        }
    }
    fn circle(&self, x: f32, y: f32, r: f32, fill: Option<Color32>, stroke: Option<Color32>) {
        if let Some(f) = fill {
            self.p.circle_filled(self.pt(x, y), r * self.s, f);
        }
        if let Some(c) = stroke {
            self.p.circle_stroke(self.pt(x, y), r * self.s, Stroke::new(self.w(1.1), c));
        }
    }
    /// Kubische Kurve zwischen zwei Punkten, horizontal angesetzt – wie eine Mindmap-Kante.
    fn branch(&self, a: (f32, f32), b: (f32, f32), c: Color32, w: f32) {
        let mx = (a.0 + b.0) / 2.0;
        let pts = [self.pt(a.0, a.1), self.pt(mx, a.1), self.pt(mx, b.1), self.pt(b.0, b.1)];
        self.p.add(egui::epaint::CubicBezierShape::from_points_stroke(
            pts,
            false,
            Color32::TRANSPARENT,
            Stroke::new(self.w(w), c),
        ));
    }
}

/// Zeichnet `icon` in `rect`. `accent` färbt den hervorgehobenen Teil.
pub fn paint(p: &Painter, rect: Rect, icon: Icon, c: Color32, accent: Color32) {
    let side = rect.width().min(rect.height());
    let r = Rect::from_center_size(rect.center(), vec2(side, side));
    if letters::paint(p, r, icon, c) {
        return;
    }
    #[cfg(not(target_arch = "wasm32"))]
    if svg::paint(p, r, icon, c, accent) {
        return;
    }
    paint_own(p, r, icon, c, accent);
}

/// Name der Symboldatei in `assets/ui-icons`, die dem Word-Befehl entspricht.
pub(super) fn svg_name(icon: Icon) -> Option<&'static str> {
    Some(match icon {
        Icon::Underline => "underline",
        Icon::Strike => "strike",
        Icon::AlignLeft => "alignLeft",
        Icon::AlignCenter => "alignCenter",
        Icon::AlignRight => "alignRight",
        Icon::ClearFormat => "clear",
        Icon::Highlight => "highlight",
        Icon::Settings => "options",
        Icon::New => "blankPage",
        Icon::Open => "open",
        Icon::Save => "save",
        Icon::Export => "export",
        Icon::Edit => "pencil",
        Icon::Delete => "reject",
        Icon::Undo => "undo",
        Icon::Redo => "redo",
        Icon::Up => "outlineUp",
        Icon::Down => "outlineDown",
        Icon::Fold => "outlineCollapse",
        Icon::Bold => "bold",
        Icon::Note => "addNote",
        Icon::Link => "link",
        Icon::LayoutMind => "smartArt",
        Icon::LayoutLogic => "multilevel",
        Icon::LayoutOrg => "smartArtLayouts",
        Icon::Fit => "onePage",
        Icon::ZoomIn => "zoomIn",
        Icon::ZoomOut => "zoomOut",
        Icon::Zoom100 => "zoom100",
        Icon::CollapseAll => "outlineCollapse",
        Icon::ExpandAll => "outlineExpand",
        Icon::Panel => "navPane",
        Icon::Ribbon => "chevronUp",
        Icon::Search => "find",
        Icon::Next => "chevronRight",
        Icon::Keyboard => "launcher",
        Icon::Info => "info",
        Icon::Manual => "researcher",
        Icon::Macro => "macros",
        Icon::Marker => "pageColor",
        Icon::Back => "railBack",
        Icon::Home => "railHome",
        Icon::Close => "close",
        Icon::Chevron => "chevronDown",
        Icon::More => "more",
        Icon::Plus => "plus",
        Icon::Minus => "minus",
        Icon::Share => "share",
        Icon::Moon => "darkMode",
        Icon::Command => "search",
        Icon::Lock => "protect",
        Icon::Paste => "paste",
        Icon::Cut => "cut",
        Icon::Copy => "copy",
        Icon::Duplicate => "newWindow",
        Icon::Task => "ccCheckBox",
        Icon::Tag => "labels",
        Icon::Smiley => "symbol",
        Icon::Numbering => "numbering",
        Icon::Rainbow => "colors",
        Icon::Outline => "outline",
        Icon::Gantt => "gantt",
        Icon::Shadow => "shapeEffects",
        Icon::Present => "replayPlay",
        Icon::Focus => "focus",
        Icon::Sort => "sort",
        Icon::Replace => "replace",
        Icon::Import => "object",
        Icon::Balance => "distributeCols",
        Icon::Level => "outlineBody",
        Icon::Image => "picture",
        Icon::Comment => "newComment",
        Icon::Brush => "painter",
        Icon::Italic => "italic",
        Icon::FontBigger => "grow",
        Icon::FontSmaller => "shrink",
        Icon::TextColor => "fontcolor",
        Icon::Spacing => "paraSpacing",
        Icon::Grid => "gridlines",
        Icon::Zen => "immersive",
        Icon::Selection => "select",
        Icon::Print => "print",
        Icon::Formula => "equation",
        Icon::Table => "table",
        Icon::Clipart => "icons",
        Icon::Brainstorm => "researcher",
        Icon::Kanban => "columns",
        Icon::Embed => "onlinePicture",
        Icon::Update => "update",
        Icon::Paper => "size",
        Icon::Portrait => "orientation",
        Icon::Landscape => "orientation",
        Icon::ChangeCase => "case",
        Icon::Superscript => "superscript",
        Icon::Subscript => "subscript",
        Icon::Indent => "indent",
        Icon::Outdent => "outdent",
        Icon::LineSpacing => "lineSpacing",
        Icon::Zoom => "zoom",
        Icon::Spelling => "spelling",
        Icon::Watermark => "watermark",
        Icon::HeaderLine => "header",
        Icon::FooterLine => "footer",
        Icon::PageNumber => "pageNumber",
        Icon::Language => "language",
        Icon::WordCount => "wordCount",
        Icon::CommentDelete => "deleteComment",
        Icon::CommentPrev => "prevComment",
        Icon::CommentNext => "nextComment",
        Icon::CommentsShow => "showComments",
        Icon::Compare => "compare",
        Icon::PaperLight => "printLayout",
        _ => return None,
    })
}

mod letters;
#[cfg(not(target_arch = "wasm32"))]
mod svg;
