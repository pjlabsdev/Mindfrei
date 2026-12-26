//! Mehrere Dateien auf einmal an ein Thema: jede bekommt einen eigenen Unterpunkt.

use super::*;

/// Dateien, die als Bild in die Map kommen; alle anderen werden ein Link.
const IMAGE_EXT: [&str; 7] = ["png", "jpg", "jpeg", "gif", "bmp", "webp", "tif"];

pub fn is_image(path: &std::path::Path) -> bool {
    path.extension().is_some_and(|e| IMAGE_EXT.iter().any(|i| e.eq_ignore_ascii_case(i)))
}

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![cmd!("node.addFiles", "Dateien als Unterpunkte", ["Einfügen", "Thema"], None, "{id|path|find?: Elternpunkt, files: [Datei]} – jede Datei ein Unterpunkt: Bilder (PNG, JPEG …) als Bild, andere mit ihrem Namen und einem Link; failed: Bilder, die sich nicht lesen ließen", always, |s, p| {
        let parent = s.target(p)?;
        let files: Vec<&str> = p.get("files").and_then(Json::as_array).ok_or("`files` fehlt")?.iter().filter_map(Json::as_str).filter(|f| !f.is_empty()).collect();
        let (mut ids, mut failed, mut why) = (Vec::new(), Vec::new(), None);
        for f in files {
            let path = std::path::Path::new(f);
            let name = path.file_name().map_or_else(|| f.to_string(), |n| n.to_string_lossy().into_owned());
            if is_image(path) {
                match crate::engine::embed_image(s, f) {
                    Ok(uri) => {
                        let id = s.map.add_child(parent, "");
                        s.map.nodes[id].image = Some(uri.into());
                        ids.push(id);
                    }
                    Err(e) => {
                        failed.push(name);
                        why.get_or_insert(e);
                    }
                }
            } else {
                let id = s.map.add_child(parent, &name);
                let n = &mut s.map.nodes[id];
                n.link = Some(f.to_string());
                n.icons.push("attach".into());
                ids.push(id);
            }
        }
        let Some(&first) = ids.first() else { return Err(why.unwrap_or_else(|| "keine Dateien".into())) };
        s.map.nodes[parent].folded = false;
        s.sel = first;
        Ok(json!({"id": first, "ids": ids, "failed": failed}))
    })]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_file_gets_its_own_topic() {
        let dir = std::env::temp_dir().join(format!("mindfrei-dateien-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = |n: &str| dir.join(n).to_string_lossy().into_owned();
        for (n, red) in [("a.png", 10), ("b.PNG", 200)] {
            image::RgbImage::from_pixel(4, 3, image::Rgb([red, 0, 0])).save(dir.join(n)).unwrap();
        }
        std::fs::write(dir.join("kaputt.png"), "x").unwrap();
        let mut s = Session::new(Map::new("Plan"));
        let v = s.execute("node.addFiles", json!({"path": "", "files": [file("a.png"), file("b.PNG"), file("Bericht.pdf"), file("kaputt.png")]})).unwrap();
        assert_eq!(v["failed"], json!(["kaputt.png"]));
        let n: Vec<_> = s.map.nodes[s.map.root].children.iter().map(|&c| s.map.nodes[c].clone()).collect();
        assert_eq!(n.len(), 3);
        assert!(n[0].image.is_some() && n[1].image.is_some() && n[0].image != n[1].image);
        assert_eq!((n[2].text.as_str(), n[2].link.as_deref(), n[2].icons.as_slice()), ("Bericht.pdf", Some(file("Bericht.pdf").as_str()), &["attach".to_string()][..]));
        assert_eq!(s.undo.len(), 1, "ein Schritt");
        assert!(s.execute("node.addFiles", json!({"path": "", "files": [file("kaputt.png")]})).is_err());
        assert!(s.execute("node.addFiles", json!({"path": "", "files": []})).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
