//! Eigener Standard für neue Mindmaps: das Design der ganzen Map (`style.setDefault`) und das Format
//! neuer Punkte (`format.setDefault`), beide in `Standard.json` im Datenordner, damit App, Kommandozeile
//! und MCP-Server dasselbe einsetzen. Es gilt für die leere Vorlage; die übrigen bringen ihr eigenes Aussehen mit.
//!
//! Das Punktformat steht zusätzlich am zentralen Thema ([`P_TOPIC`]). So sehen neue Punkte einer Map
//! überall gleich aus, und ältere Maps bleiben, wie sie sind.

use crate::engine::{always, CommandSpec, Result, Session};
use crate::model::{Map, MapStyle, Node, NodeId, P_BORDER, P_CAPS, P_FILL, P_GLOW, P_LETTER_SPACING, P_LINE, P_LINE_SPACING, P_PADDING, P_SHADOW, P_SHADOW_LOOK, P_SHAPE, P_STRIKE, P_UNDERLINE};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as Json};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Eigenschaft am zentralen Thema: Format neuer Punkte dieser Map
pub const P_TOPIC: &str = "MINDFREI_TOPIC_DEFAULT";

/// Eigenschaften, die zum Format eines Punkts gehören. Breite und Höhe fehlen: Sie hängen am Inhalt.
const LOOK: [&str; 13] = [P_SHAPE, P_BORDER, P_FILL, P_LINE, P_SHADOW, P_SHADOW_LOOK, P_GLOW, P_PADDING, P_LINE_SPACING, P_UNDERLINE, P_STRIKE, P_CAPS, P_LETTER_SPACING];

/// Was „Format übertragen“ davon neben Schrift und Farben mitnimmt. Die Form bleibt wie in Word die eigene.
pub(crate) const PAINTED: [&str; 8] = [P_BORDER, P_FILL, P_LINE, P_SHADOW, P_SHADOW_LOOK, P_GLOW, P_PADDING, P_LINE_SPACING];

static FILE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
/// Zuletzt gelesener Stand; das Menüband fragt in jedem Bild danach.
static SEEN: Mutex<Option<(Instant, Standard)>> = Mutex::new(None);
const FRESH: Duration = Duration::from_secs(1);

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Standard {
    /// Gestaltung wie in der Datei; `None` = ab Werk
    #[serde(skip_serializing_if = "Option::is_none")]
    pub design: Option<String>,
    /// Format neuer Punkte; `None` = wie das Design
    #[serde(skip_serializing_if = "Option::is_none")]
    pub topic: Option<TopicLook>,
}

/// Aussehen eines Punkts ohne Inhalt, Größe und Astfarbe.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TopicLook {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scale: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub align: Option<String>,
    /// b = fett, n = ausdrücklich nicht fett, i = kursiv, u = unterstrichen, s = durchgestrichen
    #[serde(skip_serializing_if = "String::is_empty")]
    pub marks: String,
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub props: std::collections::BTreeMap<String, String>,
}

impl TopicLook {
    pub fn of(n: &Node) -> TopicLook {
        let marks = [(n.bold, 'b'), (n.not_bold, 'n'), (n.italic, 'i'), (n.underline, 'u'), (n.strike, 's')];
        TopicLook {
            fill: n.background.clone(),
            text_color: n.text_color.clone(),
            font: n.font.clone(),
            scale: n.font_scale,
            align: n.align.clone(),
            marks: marks.iter().filter(|m| m.0).map(|m| m.1).collect(),
            props: LOOK.iter().filter_map(|k| n.prop(k).map(|v| (k.to_string(), v.to_string()))).collect(),
        }
    }

    /// Angaben aus einer Datei, auf Gültiges beschränkt.
    fn parse(t: &str) -> Option<TopicLook> {
        serde_json::from_str::<TopicLook>(t).ok().and_then(TopicLook::checked)
    }

    fn checked(mut self) -> Option<TopicLook> {
        self.fill = self.fill.as_deref().and_then(crate::theme::valid_color);
        self.text_color = self.text_color.as_deref().and_then(crate::theme::valid_color);
        self.scale = self.scale.filter(|s| s.is_finite()).map(|s| s.clamp(0.3, 10.0));
        self.align = self.align.filter(|a| matches!(a.as_str(), "left" | "center" | "right"));
        self.props.retain(|k, _| LOOK.contains(&k.as_str()));
        (self != TopicLook::default()).then_some(self)
    }

    pub(crate) fn put(&self, n: &mut Node) {
        n.background = self.fill.clone();
        n.text_color = self.text_color.clone();
        n.font = self.font.clone();
        n.font_scale = self.scale;
        n.align = self.align.clone();
        let on = |c| self.marks.contains(c);
        (n.bold, n.not_bold, n.italic, n.underline, n.strike) = (on('b'), on('n'), on('i'), on('u'), on('s'));
        self.props.iter().for_each(|(k, v)| n.set_prop(k, Some(v)));
    }
}

/// Datei festlegen; sie gilt vor `MINDFREI_STANDARD`, damit Tests nie die des Benutzers anfassen.
pub fn set_file(p: PathBuf) {
    let _ = FILE.set(p);
}

pub fn file() -> Option<PathBuf> {
    if let Some(f) = FILE.get() {
        return Some(f.clone());
    }
    if let Some(f) = std::env::var_os("MINDFREI_STANDARD") {
        return Some(PathBuf::from(f));
    }
    crate::sheet::data_base().map(|b| b.join("Standard.json"))
}

fn read(file: &Path) -> Standard {
    let mut s: Standard = std::fs::read_to_string(file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    s.topic = s.topic.and_then(TopicLook::checked);
    s
}

/// Der festgelegte Standard; höchstens eine Sekunde alt, wenn ihn ein anderes Programm ändert.
pub fn load() -> Standard {
    let Some(file) = file() else { return Standard::default() };
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, s)) = seen.as_ref().filter(|x| x.0.elapsed() < FRESH) {
        let _ = at;
        return s.clone();
    }
    let s = read(&file);
    *seen = Some((Instant::now(), s.clone()));
    s
}

pub fn store(s: &Standard) -> Result<()> {
    let file = file().ok_or("Es gibt keinen Ordner für den eigenen Standard")?;
    if let Some(d) = file.parent() {
        std::fs::create_dir_all(d).map_err(|e| crate::disk::failed(d, &e))?;
    }
    let text = serde_json::to_string_pretty(s).unwrap_or_default() + "\n";
    crate::disk::replace(&file, text.as_bytes()).map_err(|e| crate::disk::failed(&file, &e))?;
    *SEEN.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), s.clone()));
    Ok(())
}

/// Ändert nur einen Teil; der andere bleibt, auch wenn ihn gerade ein anderes Programm gesetzt hat.
fn change(f: impl FnOnce(&mut Standard)) -> Result<()> {
    let mut s = file().map(|p| read(&p)).unwrap_or_default();
    f(&mut s);
    store(&s)
}

/// Design der Map, wie es als Standard gespeichert wird; `None` = ab Werk. Papier, Raster,
/// Wasserzeichen und Nummerierung gehören zur einzelnen Map und nicht dazu.
pub fn design_of(m: &Map) -> Option<String> {
    let bare = |st: &MapStyle| {
        let d = MapStyle::default();
        MapStyle { page: None, grid: d.grid, grid_setup: d.grid_setup, watermark: None, watermark_look: d.watermark_look, numbering: false, ..st.clone() }.encode()
    };
    let own = bare(&m.style);
    (own != bare(&crate::templates::template(0).style)).then_some(own)
}

/// Format des Punkts, wie es als Standard gespeichert wird; `None` = wie das Design.
pub fn topic_of(n: &Node) -> Option<TopicLook> {
    TopicLook::of(n).checked()
}

/// Setzt den Standard in eine neue, leere Map ein.
pub(crate) fn apply(m: &mut Map, s: &Standard) {
    if let Some(d) = &s.design {
        m.style = MapStyle::decode(d);
    }
    set_topic(m, s.topic.as_ref());
    let all: Vec<NodeId> = (0..m.nodes.len()).collect();
    dress(m, all);
}

fn set_topic(m: &mut Map, look: Option<&TopicLook>) {
    let root = m.root;
    m.nodes[root].set_prop(P_TOPIC, look.and_then(|l| serde_json::to_string(l).ok()).as_deref());
}

/// Befehle, die einen frischen Punkt anlegen (`edit.paste` nur mit fremdem Text).
fn creates(id: &str, p: &Json) -> bool {
    match id {
        "node.addChild" | "node.addSibling" | "node.addBefore" | "node.addParent" | "node.addMain" | "node.addFloating" | "edit.addMultiple" | "edit.pasteSpecial" => true,
        "edit.paste" => p.get("text").is_some(),
        _ => false,
    }
}

/// Gibt den Punkten, die der Befehl angelegt hat (ab Nummer `from`), das Standardformat der Map.
pub(crate) fn after_command(m: &mut Map, id: &str, p: &Json, from: usize) {
    if m.nodes.len() > from && creates(id, p) {
        dress(m, (from..m.nodes.len()).collect());
    }
}

fn dress(m: &mut Map, ids: Vec<NodeId>) {
    let Some(look) = m.nodes[m.root].prop(P_TOPIC).and_then(TopicLook::parse) else { return };
    for id in ids {
        let root = m.root;
        // was der Befehl schon gestaltet hat, bleibt
        if let Some(n) = m.nodes.get_mut(id).filter(|n| n.alive && id != root && TopicLook::of(n) == TopicLook::default()) {
            look.put(n);
        }
    }
}

fn reset(p: &Json) -> bool {
    p.get("reset").and_then(Json::as_bool) == Some(true)
}

pub(crate) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec {
            id: "style.setDefault",
            label: "Design als Standard für neue Maps",
            menu: &[],
            shortcut: None,
            params: "{reset?: bool (wieder das Design ab Werk)} – neue leere Maps bekommen Design, Farben, Schrift, Formen, Linien und Anordnung dieser Map, auch in der App; lesen mit inspect.defaults",
            enabled: always,
            undoable: false,
            run: |s, p| {
                let design = if reset(p) { None } else { design_of(&s.map) };
                let own = design.is_some();
                change(|d| d.design = design)?;
                Ok(json!({"default": if own { "map" } else { "factory" }}))
            },
        },
        CommandSpec {
            id: "format.setDefault",
            label: "Punktformat als Standard",
            menu: &[],
            shortcut: None,
            params: "{id|path|find?, reset?: bool (neue Punkte sehen wieder aus wie das Design)} – neue Punkte in dieser Map und in neuen Maps bekommen Schrift, Farben, Form, Rahmen und Effekte dieses Punkts; vorhandene Punkte bleiben",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let look = if reset(p) { None } else { topic_of(&s.map.nodes[s.target(p)?]) };
                change(|d| d.topic = look.clone())?;
                set_topic(&mut s.map, look.as_ref());
                Ok(json!({"default": if look.is_some() { "topic" } else { "design" }}))
            },
        },
        CommandSpec {
            id: "inspect.defaults",
            label: "Standard für neue Maps lesen",
            menu: &[],
            shortcut: None,
            params: "{} – design (Gestaltung wie in der Datei, null = ab Werk), topic (Format neuer Punkte in neuen Maps, null = wie das Design), mapTopic (dasselbe für diese Map)",
            enabled: always,
            undoable: false,
            run: |s, _| {
                let d = load();
                Ok(json!({"design": d.design, "topic": d.topic, "mapTopic": map_topic(s)}))
            },
        },
    ]
}

/// Format neuer Punkte in der offenen Map; `None` = wie das Design
pub fn map_topic(s: &Session) -> Option<TopicLook> {
    s.map.nodes[s.map.root].prop(P_TOPIC).and_then(TopicLook::parse)
}

/// Bekommen neue Punkte, hier und in neuen Maps, schon das Format des Punkts `id`?
pub fn is_topic_default(s: &Session, id: NodeId) -> bool {
    s.map.nodes.get(id).is_some_and(|n| {
        let look = topic_of(n);
        load().topic == look && map_topic(s) == look
    })
}
