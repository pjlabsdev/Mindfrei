//! Eigene Designs: gespeicherte Gestaltung einer Map als Datei `*.mfdesign` (JSON) im Ordner `Designs`
//! des Datenordners. Dieselbe Datei dient zum Weitergeben (`style.export`, `style.import`).
//!
//! Zum Design gehören Anordnung, Formen, Linien, Farben, Schrift und Hintergrund samt Hintergrundbild.
//! Papier, Raster, Wasserzeichen und Nummerierung gehören zur einzelnen Map: Sie stehen nicht in der
//! Datei und bleiben beim Anwenden, wie sie sind.

use crate::condition::same;
use crate::engine::{always, cmd, str_param, CommandSpec, Result, Session};
use crate::model::{Map, MapStyle, P_BG_IMAGE};
use serde_json::{json, Value as Json};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Kennung im Dateiinhalt
pub const FORMAT: &str = "mindfrei-design";
/// Dateiendung
pub const EXT: &str = "mfdesign";
/// Höchstgröße einer Datei; sie kann ein Hintergrundbild enthalten
const MAX_FILE: u64 = 32 * 1024 * 1024;
const VERSION: u64 = 1;

static DIR: OnceLock<PathBuf> = OnceLock::new();
type Seen = Option<(Instant, PathBuf, Arc<Vec<OwnDesign>>)>;
/// Zuletzt gelesener Stand; die Galerie fragt in jedem Bild danach.
static SEEN: Mutex<Seen> = Mutex::new(None);
const FRESH: Duration = Duration::from_secs(1);

/// Ein eigenes Design.
#[derive(Clone, Debug, PartialEq)]
pub struct OwnDesign {
    pub name: String,
    pub style: MapStyle,
    /// Hintergrundbild, eingebettet oder als Internetadresse
    pub image: Option<String>,
}

/// Ordner festlegen; er gilt vor `MINDFREI_DESIGNS`, damit Tests nie den des Benutzers anfassen.
pub fn set_dir(p: PathBuf) {
    let _ = DIR.set(p);
}

pub fn dir() -> Option<PathBuf> {
    DIR.get().cloned().or_else(|| std::env::var_os("MINDFREI_DESIGNS").map(PathBuf::from)).or_else(|| crate::sheet::data_base().map(|b| b.join("Designs")))
}

/// Setzt in `st` ein, was zur einzelnen Map gehört und nicht zum Design.
fn keep_own(st: &mut MapStyle, map: &MapStyle) {
    st.page = map.page.clone();
    (st.grid, st.grid_setup) = (map.grid, map.grid_setup.clone());
    (st.watermark, st.watermark_look) = (map.watermark.clone(), map.watermark_look.clone());
    st.numbering = map.numbering;
}

fn clean_name(name: &str) -> String {
    crate::model::clean_text(name).chars().filter(|c| !c.is_control()).take(60).collect::<String>().trim().to_string()
}

impl OwnDesign {
    /// Design einer Map; ein verknüpftes Hintergrundbild gibt es anderswo nicht und wird nicht mitgenommen.
    pub fn of(name: &str, m: &Map) -> OwnDesign {
        let image = m.nodes[m.root].prop(P_BG_IMAGE).filter(|i| portable(i)).map(str::to_string);
        OwnDesign::new(name, &m.style, image)
    }

    pub fn new(name: &str, style: &MapStyle, image: Option<String>) -> OwnDesign {
        let mut style = style.clone();
        keep_own(&mut style, &MapStyle::default());
        OwnDesign { name: clean_name(name), style, image }
    }

    pub fn apply(&self, m: &mut Map) {
        let mut st = self.style.clone();
        keep_own(&mut st, &m.style);
        m.style = st;
        let root = m.root;
        m.nodes[root].set_prop(P_BG_IMAGE, self.image.as_deref());
    }

    pub fn to_json(&self) -> Json {
        let mut v = json!({"format": FORMAT, "version": VERSION, "name": self.name, "style": self.style.encode()});
        if let Some(i) = &self.image {
            v["image"] = json!(i);
        }
        v
    }

    /// Liest ein Design. Was diese Version nicht kennt, führt zu einer Meldung statt zu einem falschen Aussehen.
    pub fn from_json(v: &Json) -> Result<OwnDesign> {
        if v.get("format").and_then(Json::as_str) != Some(FORMAT) {
            return Err("Das ist keine Designdatei von Mindfrei".into());
        }
        let newer = || "Das Design stammt aus einer neueren Version von Mindfrei. Bitte zuerst Mindfrei aktualisieren.".to_string();
        if v.get("version").and_then(Json::as_u64).unwrap_or(1) > VERSION {
            return Err(newer());
        }
        let text = v.get("style").and_then(Json::as_str).filter(|t| t.contains('=')).ok_or("In der Designdatei fehlt die Gestaltung")?;
        let style = MapStyle::decode(text);
        let named = |key: &str| text.split(';').any(|p| p.split_once('=').is_some_and(|(k, _)| k.trim() == key));
        if (named("design") && style.design.is_none()) || (named("palette") && style.palette.is_none()) {
            return Err(newer());
        }
        let image = v.get("image").and_then(Json::as_str).filter(|i| portable(i)).map(str::to_string);
        let d = OwnDesign::new(v.get("name").and_then(Json::as_str).unwrap_or_default(), &style, image);
        if d.name.is_empty() {
            return Err("Name des Designs fehlt".into());
        }
        Ok(d)
    }

    /// Schrift des Designs, die es auf diesem Rechner nicht gibt.
    pub fn missing_font(&self) -> Option<&str> {
        self.style.font.as_deref().filter(|f| crate::fonts::choose(f).is_none())
    }
}

/// Lässt sich das Hintergrundbild weitergeben?
fn portable(image: &str) -> bool {
    crate::media::is_embedded(image) || image.contains("://") && !image.starts_with("file:")
}

/// Liest eine Designdatei.
pub fn read_file(path: &Path) -> Result<OwnDesign> {
    if std::fs::metadata(path).map_err(|e| crate::disk::failed(path, &e))?.len() > MAX_FILE {
        return Err("Die Datei ist zu groß für ein Design".into());
    }
    let text = crate::disk::read_text(path).map_err(|e| crate::disk::failed(path, &e))?;
    let v: Json = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|_| "Das ist keine Designdatei von Mindfrei")?;
    OwnDesign::from_json(&v)
}

fn text_of(d: &OwnDesign) -> String {
    serde_json::to_string_pretty(&d.to_json()).unwrap_or_default() + "\n"
}

/// Dateien des Ordners mit ihrem Design; Unlesbares wird übergangen.
fn files(dir: &Path) -> Vec<(PathBuf, OwnDesign)> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<_> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case(EXT)))
        .filter_map(|p| read_file(&p).ok().map(|d| (p, d)))
        .collect();
    out.sort_by_cached_key(|(_, d)| crate::sorting::key(&d.name));
    out
}

/// Alle eigenen Designs nach Namen; höchstens eine Sekunde alt, wenn ein anderes Programm sie ändert.
pub fn list() -> Arc<Vec<OwnDesign>> {
    let Some(dir) = dir() else { return Default::default() };
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, _, l)) = seen.as_ref().filter(|(at, d, _)| at.elapsed() < FRESH && *d == dir) {
        return l.clone();
    }
    let l = Arc::new(files(&dir).into_iter().map(|(_, d)| d).collect::<Vec<_>>());
    *seen = Some((Instant::now(), dir, l.clone()));
    l
}

fn forget() {
    *SEEN.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

fn find(dir: &Path, name: &str) -> Result<(PathBuf, OwnDesign)> {
    let n = clean_name(name);
    files(dir).into_iter().find(|(_, d)| same(&d.name, &n)).ok_or_else(|| format!("eigenes Design „{n}“ nicht gefunden"))
}

/// Name als Dateiname, der auf jedem System taugt.
pub fn file_stem(name: &str) -> String {
    let t: String = name.chars().map(|c| if c.is_control() || r#"/\:*?"<>|"#.contains(c) { '-' } else { c }).collect();
    let t = t.trim_matches(|c: char| c == '.' || c.is_whitespace());
    if t.is_empty() { "Design".into() } else { t.into() }
}

/// Speichert ein Design im Ordner. Ein gleichnamiges wird nur mit `overwrite` ersetzt.
pub fn save(dir: &Path, d: &OwnDesign, overwrite: bool) -> Result<()> {
    if d.name.is_empty() {
        return Err("Name des Designs fehlt".into());
    }
    let path = match find(dir, &d.name) {
        Ok(_) if !overwrite => return Err(format!("das Design „{}“ gibt es schon", d.name)),
        Ok((p, _)) => p,
        Err(_) => {
            let stem = file_stem(&d.name);
            // zwei Namen können denselben Dateinamen ergeben
            (1..).map(|n| dir.join(if n == 1 { format!("{stem}.{EXT}") } else { format!("{stem} ({n}).{EXT}") })).find(|p| !p.exists()).unwrap_or_default()
        }
    };
    std::fs::create_dir_all(dir).map_err(|e| crate::disk::failed(dir, &e))?;
    crate::disk::replace(&path, text_of(d).as_bytes()).map_err(|e| crate::disk::failed(&path, &e))?;
    forget();
    Ok(())
}

pub fn delete(dir: &Path, name: &str) -> Result<()> {
    let (path, _) = find(dir, name)?;
    std::fs::remove_file(&path).map_err(|e| crate::disk::failed(&path, &e))?;
    forget();
    Ok(())
}

/// Nimmt ein Design auf. Dasselbe noch einmal legt nichts Neues an; ein anderes mit gleichem Namen
/// bekommt „(2)“ usw. Ergebnis: das Design, wie es jetzt heißt.
pub fn add(dir: &Path, mut d: OwnDesign) -> Result<OwnDesign> {
    let all = files(dir);
    let base = d.name.clone();
    for n in 2.. {
        match all.iter().find(|(_, o)| same(&o.name, &d.name)) {
            Some((_, o)) if o.style == d.style && o.image == d.image => return Ok(o.clone()),
            Some(_) => d.name = format!("{base} ({n})"),
            None => break,
        }
    }
    save(dir, &d, false)?;
    Ok(d)
}

fn folder() -> Result<PathBuf> {
    dir().ok_or_else(|| "der Datenordner ist nicht bekannt".into())
}

fn flag(p: &Json, key: &str) -> bool {
    p.get(key).and_then(Json::as_bool) == Some(true)
}

/// `style.apply` mit dem Namen eines eigenen Designs
pub(crate) fn apply_named(s: &mut Session, name: &str) -> Result<Json> {
    find(&folder()?, name)?.1.apply(&mut s.map);
    Ok(json!({"style": s.map.style.encode()}))
}

pub(crate) fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(query "inspect.ownDesigns", "Eigene Designs", [], None, "{} – gespeicherte und importierte eigene Designs: [{name, style, image: bool}]; anwenden mit style.apply {name}", always, |_, _| {
            Ok(json!(list().iter().map(|d| json!({"name": d.name, "style": d.style.encode(), "image": d.image.is_some()})).collect::<Vec<_>>()))
        }),
        cmd!(query "style.save", "Aktuelles Design speichern", [], None, "{name: string, overwrite?: bool} – Anordnung, Formen, Linien, Farben, Schrift und Hintergrund dieser Map als eigenes Design ablegen; Papier, Raster, Wasserzeichen und Nummerierung gehören nicht dazu", always, |s, p| {
            let d = OwnDesign::of(str_param(p, "name").ok_or("`name` fehlt")?, &s.map);
            save(&folder()?, &d, flag(p, "overwrite"))?;
            Ok(json!({"name": d.name}))
        }),
        cmd!(query "style.delete", "Eigenes Design löschen", [], None, "{name: string} – löscht ein eigenes Design endgültig; Maps, die es verwenden, bleiben, wie sie sind", always, |_, p| {
            let name = str_param(p, "name").ok_or("`name` fehlt")?;
            delete(&folder()?, name)?;
            Ok(json!({"deleted": name}))
        }),
        cmd!(query "style.export", "Design exportieren", [], None, "{path?: Datei (.mfdesign), own?: Name eines eigenen Designs (sonst das Design dieser Map), name?: Name in der Datei} – Design zum Weitergeben als Datei; ohne path kommt der Inhalt zurück", always, |s, p| {
            let mut d = match str_param(p, "own") {
                Some(n) => find(&folder()?, n)?.1,
                None => OwnDesign::of(&s.map.nodes[s.map.root].text, &s.map),
            };
            if let Some(n) = str_param(p, "name").map(clean_name).filter(|n| !n.is_empty()) {
                d.name = n;
            }
            if d.name.is_empty() {
                d.name = "Design".into();
            }
            let Some(path) = str_param(p, "path") else { return Ok(d.to_json()) };
            let mut path = PathBuf::from(path);
            if path.extension().is_none() {
                path.set_extension(EXT);
            }
            crate::disk::output(&path, text_of(&d).as_bytes()).map_err(|e| crate::disk::failed(&path, &e))?;
            Ok(json!({"path": path.display().to_string(), "name": d.name}))
        }),
        cmd!("style.import", "Design importieren", [], None, "{path: Datei (.mfdesign) | design: Inhalt einer solchen Datei als Objekt, apply?: bool (gleich auf die Map anwenden)} – nimmt ein Design in die eigenen Designs auf; missingFont nennt eine Schrift, die hier fehlt", always, |s, p| {
            let d = match p.get("design").filter(|d| d.is_object()) {
                Some(v) => OwnDesign::from_json(v)?,
                None => read_file(Path::new(str_param(p, "path").ok_or("`path` fehlt")?))?,
            };
            let d = add(&folder()?, d)?;
            if flag(p, "apply") {
                d.apply(&mut s.map);
            }
            Ok(json!({"name": d.name, "missingFont": d.missing_font()}))
        }),
    ]
}

#[cfg(test)]
mod tests;
