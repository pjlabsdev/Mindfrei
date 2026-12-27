//! Befehl zum Zusammenführen zweier Fassungen.

use super::{says_conflict, siblings, Sign};
use crate::engine::{always, cmd, str_param, CommandSpec};
use serde_json::json;

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(query "file.mergeVersions", "Fassungen zusammenführen", ["Datei"], None, "{path?: andere Fassung derselben Mindmap, z. B. eine Konfliktkopie aus einem Cloud-Ordner; ohne Angabe die eigene Datei, wenn sie inzwischen jemand geändert hat} – übernimmt fremde Änderungen in die offene Map; haben beide dasselbe geändert, gilt die neuere Fassung, die andere steht als nachverfolgte Änderung daneben (inspect.changes, track.accept, track.reject). Gespeichert wird erst mit file.save", always, |s, p| {
        let r = match str_param(p, "path") {
            Some(path) => s.merge_file(std::path::Path::new(path))?,
            None => s.merge_from_disk()?,
        };
        Ok(r.told())
    }), cmd!(query "inspect.nearby", "Konfliktkopien und Mitarbeitende", ["Datei"], None, "{} – was neben der eigenen Datei liegt: copies (Konfliktkopien mit Änderungen, die hier fehlen; übernehmen mit file.mergeVersions und `path`), spent (Konfliktkopien, aus denen hier nichts mehr fehlt; aufräumen mit file.putAwayCopy), open (Namen der anderen, die sie gerade offen haben), people (dieselben mit dem Punkt, an dem sie sind: name, node und text, falls er auf der offenen Seite liegt, writing: schreibt gerade darin)", always, |s, _| {
        let path = s.path.clone().ok_or("die Map ist noch nicht gespeichert")?;
        let copies: Vec<String> = siblings(&path).into_iter().filter(|c| s.has_news(c)).map(|c| c.display().to_string()).collect();
        let spent: Vec<String> = siblings(&path).into_iter().filter(|c| says_conflict(&path, c, None) && s.is_spent(c)).map(|c| c.display().to_string()).collect();
        let others = Sign::others(&path, None);
        let mut open: Vec<&str> = others.iter().map(|p| p.name.as_str()).collect();
        open.dedup();
        let people: Vec<_> = others.iter().map(|p| {
            let at = crate::slides::node_of(&s.map, &p.spot.uid);
            json!({"name": p.name, "node": at.map(|i| s.path_of(i)), "text": at.map(|i| s.map.nodes[i].text.clone()), "writing": p.spot.writing})
        }).collect();
        Ok(json!({"copies": copies, "spent": spent, "open": open, "people": people}))
    }), cmd!(query "file.putAwayCopy", "Konfliktkopie aufräumen", ["Datei"], None, "{path: übernommene Konfliktkopie neben der eigenen Datei} – verschiebt sie in den Versionsverlauf dieser Mindmap; geht nur, wenn alles daraus übernommen und gespeichert ist", always, |s, p| {
        let path = std::path::PathBuf::from(str_param(p, "path").ok_or("`path` fehlt")?);
        #[cfg(not(target_arch = "wasm32"))]
        s.put_away(&path)?;
        #[cfg(target_arch = "wasm32")]
        let _ = (s, path);
        Ok(json!({}))
    })]
}
