//! Angaben zur ganzen Datei: Dokumenteigenschaften wie in Word und das Kennwort zum Ändern. Sie
//! stehen am zentralen Thema jeder Seite, damit sie beim Löschen einer Seite nicht verloren gehen.

use crate::engine::{always, cmd, str_param, CommandSpec, Result, Session};
use crate::model::{Map, NodeId};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as Json};

/// Dokumenteigenschaften als JSON
pub const P_DOC: &str = "MINDFREI_DOCUMENT";
/// Prüfwert des Kennworts zum Ändern (siehe [`crate::crypt::seal`])
pub const P_MODIFY: &str = "MINDFREI_MODIFY";
/// Alles, was für die ganze Datei gilt
const SHARED: [&str; 3] = [P_DOC, P_MODIFY, crate::sources::P_SOURCES];

/// Fehlertext, wenn eine schreibgeschützt geöffnete Datei unter ihrem Namen gespeichert werden soll.
pub const READ_ONLY: &str = "Die Datei ist zum Ändern mit einem Kennwort geschützt und schreibgeschützt geöffnet – unter anderem Namen speichern (file.saveAs) oder das Kennwort eingeben (file.unlock)";

/// Wert einer Angabe zur Datei, von welcher Seite auch immer.
pub fn get<'a>(m: &'a Map, key: &str) -> Option<&'a str> {
    let own = |m: &'a Map| m.nodes.get(m.root).and_then(|n| n.prop(key));
    own(m).or_else(|| m.pages.iter().find_map(|p| own(&p.map)))
}

pub fn put(m: &mut Map, key: &str, v: Option<&str>) {
    let set = |m: &mut Map| {
        let root = m.root;
        if m.nodes[root].prop(key) != v {
            m.nodes[root].set_prop(key, v);
        }
    };
    set(m);
    m.pages.iter_mut().for_each(|p| set(&mut p.map));
}

/// Gibt jeder Seite alle Angaben zur Datei: nach dem Anlegen und vor dem Löschen einer Seite.
pub fn spread(m: &mut Map) {
    for key in SHARED {
        if let Some(v) = get(m, key).map(String::from) {
            put(m, key, Some(&v));
        }
    }
}

/// Nimmt die Angaben zur Datei in eine daraus abgeleitete Map mit, etwa einen einzelnen Ast.
pub fn carry(from: &Map, to: &mut Map) {
    for key in SHARED {
        if let Some(v) = get(from, key) {
            put(to, key, Some(v));
        }
    }
}

/// Dokumenteigenschaften; leere Angaben fehlen in der Datei.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DocProps {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub title: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub author: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub subject: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub keywords: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub category: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub company: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub comments: String,
}

/// Kennung für Befehle und deutscher Name jeder Eigenschaft.
pub const FIELDS: [(&str, &str); 7] =
    [("title", "Titel"), ("author", "Verfasser"), ("subject", "Thema"), ("keywords", "Stichwörter"), ("category", "Kategorie"), ("company", "Firma"), ("comments", "Kommentare")];

impl DocProps {
    pub fn of(m: &Map) -> DocProps {
        get(m, P_DOC).and_then(|t| serde_json::from_str(t).ok()).unwrap_or_default()
    }

    /// Titel der Datei; ohne eigenen der Text des zentralen Themas.
    pub fn title_of(m: &Map) -> String {
        let t = DocProps::of(m).title;
        if t.is_empty() { m.nodes[m.root].text.replace('\n', " ") } else { t }
    }

    pub fn field(&mut self, key: &str) -> Option<&mut String> {
        Some(match key {
            "title" => &mut self.title,
            "author" => &mut self.author,
            "subject" => &mut self.subject,
            "keywords" => &mut self.keywords,
            "category" => &mut self.category,
            "company" => &mut self.company,
            "comments" => &mut self.comments,
            _ => return None,
        })
    }

    pub fn put(&self, m: &mut Map) {
        let t = (*self != DocProps::default()).then(|| serde_json::to_string(self).ok()).flatten();
        put(m, P_DOC, t.as_deref());
    }
}

/// Hat die Datei ein Kennwort zum Ändern?
pub fn is_guarded(m: &Map) -> bool {
    get(m, P_MODIFY).is_some_and(|v| !v.is_empty())
}

fn locked(s: &Session, _: NodeId) -> Result<()> {
    if s.read_only { Ok(()) } else { Err("die Datei ist nicht schreibgeschützt geöffnet".into()) }
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!("file.properties", "Dokumenteigenschaften", ["Datei", "Informationen"], None, "{title?, author?, subject?, keywords?, category?, company?, comments?: string} – Angaben zur Datei, auch für Word, PDF, Excel, PowerPoint und HTML; nur Genanntes ändert sich, leer löscht; ohne Angaben fragt die Oberfläche; lesen: inspect.properties", always, |s, p| {
            let mut d = DocProps::of(&s.map);
            let mut any = false;
            for (key, _) in FIELDS {
                if let Some(t) = str_param(p, key) {
                    any = true;
                    if let Some(f) = d.field(key) {
                        let t = t.trim();
                        *f = crate::model::clean_text(&if key == "comments" { t.to_string() } else { t.replace(['\n', '\r'], " ") });
                    }
                }
            }
            if !any {
                s.ui_requests.push(crate::engine::UiRequest::Dialog("properties"));
                return Ok(json!({}));
            }
            d.put(&mut s.map);
            Ok(json!(d))
        }),
        cmd!(query "inspect.properties", "Dokumenteigenschaften lesen", [], None, "{} – {properties: {title, author, subject, keywords, category, company, comments}, guarded: Kennwort zum Ändern gesetzt, readOnly: schreibgeschützt geöffnet}", always, |s, _| {
            Ok(json!({"properties": DocProps::of(&s.map), "guarded": is_guarded(&s.map), "readOnly": s.read_only}))
        }),
        cmd!("file.protectChanges", "Kennwort zum Ändern", ["Datei", "Informationen"], None, "{password?: string, remove?: bool} – jeder kann die Datei öffnen, sie unter ihrem Namen speichern aber nur mit Kennwort; hält versehentliches Ändern ab, verschlüsselt nichts (dafür file.protect); remove hebt es auf; ohne Angaben fragt die Oberfläche", always, |s, p| {
            if s.read_only {
                return Err(READ_ONLY.into());
            }
            if p.get("remove").and_then(Json::as_bool) == Some(true) {
                put(&mut s.map, P_MODIFY, None);
                return Ok(json!({"guarded": false}));
            }
            let Some(pw) = str_param(p, "password") else {
                s.ui_requests.push(crate::engine::UiRequest::Dialog("modifyPassword"));
                return Ok(json!({"guarded": is_guarded(&s.map)}));
            };
            let v = crate::crypt::seal(pw)?;
            put(&mut s.map, P_MODIFY, Some(&v));
            Ok(json!({"guarded": true}))
        }),
        CommandSpec {
            id: "file.unlock",
            label: "Ändern erlauben",
            menu: &[],
            shortcut: None,
            params: "{password: string} – hebt mit dem Kennwort zum Ändern den Schreibschutz der geöffneten Datei auf",
            enabled: locked,
            undoable: false,
            run: |s, p| {
                let pw = str_param(p, "password").ok_or("`password` fehlt")?;
                if !get(&s.map, P_MODIFY).is_some_and(|v| crate::crypt::fits(pw, v)) {
                    return Err("Das Kennwort ist falsch".into());
                }
                s.read_only = false;
                Ok(json!({"readOnly": false}))
            },
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn properties_belong_to_the_file_not_to_a_page() {
        let mut s = Session::new(Map::new("Plan"));
        s.execute("file.properties", json!({"author": " Kim ", "keywords": "a, b"})).unwrap();
        s.execute("page.add", json!({"title": "Zwei"})).unwrap();
        assert_eq!(DocProps::of(&s.map).author, "Kim");
        s.execute("page.delete", json!({"index": 0})).unwrap();
        assert_eq!((DocProps::of(&s.map).author.as_str(), DocProps::title_of(&s.map).as_str()), ("Kim", "Zwei"));
        s.execute("file.properties", json!({"author": "", "keywords": ""})).unwrap();
        assert!(get(&s.map, P_DOC).is_none());
        s.execute("file.properties", json!({})).unwrap();
        assert_eq!(s.ui_requests.len(), 1);
    }

    #[test]
    fn a_guarded_file_opens_read_only_and_a_copy_is_free() {
        let dir = std::env::temp_dir().join(format!("mindfrei-aendern-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (file, copy) = (dir.join("Plan.mm"), dir.join("Kopie.mm"));
        let mut s = Session::new(Map::new("Plan"));
        s.execute("file.protectChanges", json!({"password": "auf"})).unwrap();
        s.execute("file.saveAs", json!({"path": file})).unwrap();
        s.execute("file.save", json!({})).unwrap();
        let mut o = Session::open(&file).unwrap();
        assert!(o.read_only && !crate::mm::write(&o.map).contains("auf\""));
        o.execute("node.addChild", json!({"path": "", "text": "Neu"})).unwrap();
        for p in [json!({}), json!({"overwrite": true})] {
            assert!(o.execute("file.save", p).unwrap_err().contains("schreibgeschützt"));
        }
        assert!(o.execute("file.saveAs", json!({"path": file, "overwrite": true})).is_err() && o.execute("file.protectChanges", json!({"remove": true})).is_err());
        assert!(o.execute("file.unlock", json!({"password": "zu"})).is_err());
        o.execute("file.saveAs", json!({"path": copy})).unwrap();
        assert!(!o.read_only && !Session::open(&copy).unwrap().read_only);
        let mut o = Session::open(&file).unwrap();
        o.execute("file.unlock", json!({"password": "auf"})).unwrap();
        o.execute("node.addChild", json!({"path": "", "text": "Neu"})).unwrap();
        o.execute("file.save", json!({})).unwrap();
        assert!(Session::open(&file).unwrap().read_only, "das Kennwort bleibt");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Scheitert „Speichern unter“, ist die geschützte Datei noch offen: Sie bleibt schreibgeschützt
    /// und behält ihr Kennwort. Gelingt es, holt auch Rückgängig das Kennwort nicht in die Kopie.
    #[test]
    fn a_failed_copy_keeps_the_guard_and_undo_does_not_bring_it_to_a_copy() {
        let dir = std::env::temp_dir().join(format!("mindfrei-schutz-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (file, copy) = (dir.join("Plan.mm"), dir.join("Kopie.mm"));
        let mut s = Session::new(Map::new("Plan"));
        s.execute("file.protectChanges", json!({"password": "auf"})).unwrap();
        s.execute("file.saveAs", json!({"path": file})).unwrap();
        let mut o = Session::open(&file).unwrap();
        o.execute("node.addChild", json!({"path": "", "text": "Neu"})).unwrap();
        assert!(o.execute("file.saveAs", json!({"path": dir.join("fehlt").join("Kopie.mm")})).is_err());
        assert!(o.read_only && is_guarded(&o.map));
        assert!(o.execute("file.save", json!({"overwrite": true})).unwrap_err().contains("schreibgeschützt"));
        o.execute("file.saveAs", json!({"path": copy})).unwrap();
        for back in ["edit.undo", "edit.redo"] {
            o.execute(back, json!({})).unwrap();
            assert!(!is_guarded(&o.map), "{back}");
        }
        o.execute("file.protectChanges", json!({"password": "neu"})).unwrap();
        o.execute("edit.undo", json!({})).unwrap();
        o.execute("edit.redo", json!({})).unwrap();
        assert!(is_guarded(&o.map), "ein neues Kennwort der Kopie bleibt");
        assert!(Session::open(&file).unwrap().read_only);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
