//! Links im PDF: Ein Klick auf den Punkt öffnet die Adresse oder springt zum verlinkten Punkt.

use super::*;

/// Matrix wie im PDF: x' = a·x + c·y + e, y' = b·x + d·y + f
type Matrix = [f32; 6];
const SAME: Matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
type Point = (f32, f32);

/// Fläche auf einer Seite: links, unten, rechts, oben
type Area = [f32; 4];

/// Erst `inner`, dann `outer`.
fn then(inner: Matrix, outer: Matrix) -> Matrix {
    let [a, b, c, d, e, f] = inner;
    let [oa, ob, oc, od, _, _] = outer;
    let (x, y) = on(outer, (e, f));
    [a * oa + b * oc, a * ob + b * od, c * oa + d * oc, c * ob + d * od, x, y]
}

fn on(m: Matrix, (x, y): Point) -> Point {
    (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
}

fn matrix(v: &[Object]) -> Option<Matrix> {
    let v: Vec<f32> = v.iter().filter_map(|o| o.as_float().ok()).collect();
    v.try_into().ok()
}

/// Ecke eines Punkts: Nummer, Anfang?, Lage
type Corner = (usize, bool, Point);

/// Ecken aller Punkte in den Anweisungen eines Stroms, auch in den Zeichnungen darin. Jeder Strom wird
/// nur einmal gelesen: Auf einem Plakat zeigt jedes Blatt dieselbe Zeichnung.
struct Reader<'a> {
    doc: &'a Document,
    known: HashMap<ObjectId, Vec<Corner>>,
}

impl Reader<'_> {
    fn read(&mut self, bytes: &[u8], resources: Option<&Dictionary>, depth: usize) -> Vec<Corner> {
        let mut out = Vec::new();
        let Ok(Content { operations: ops }) = Content::decode(bytes) else { return out };
        let (mut now, mut kept) = (SAME, Vec::new());
        let mut i = 0;
        while i < ops.len() {
            if let Some((len, begin, n)) = read_mark(&ops[i..]) {
                out.extend(corner(&ops[i..i + len]).map(|p| (n, begin, on(now, p))));
                i += len;
                continue;
            }
            let op = &ops[i];
            match op.operator.as_str() {
                "q" => kept.push(now),
                "Q" => now = kept.pop().unwrap_or(now),
                "cm" => now = matrix(&op.operands).map_or(now, |m| then(m, now)),
                "Do" if depth < 32 => {
                    let form = op.operands.first().and_then(|o| o.as_name().ok()).zip(resources).and_then(|(name, r)| self.form(name, r));
                    out.extend(form.into_iter().flat_map(|id| self.stream(id, depth + 1)).map(|(n, begin, p)| (n, begin, on(now, p))));
                }
                _ => {}
            }
            i += 1;
        }
        out
    }

    fn form(&self, name: &[u8], resources: &Dictionary) -> Option<ObjectId> {
        let all = self.doc.dereference(resources.get(b"XObject").ok()?).ok()?.1.as_dict().ok()?;
        all.get(name).ok()?.as_reference().ok()
    }

    /// Ecken einer Zeichnung, in den Maßen dessen, was sie zeigt.
    fn stream(&mut self, id: ObjectId, depth: usize) -> Vec<Corner> {
        if let Some(k) = self.known.get(&id) {
            return k.clone();
        }
        let doc = self.doc;
        let Ok(s) = doc.get_object(id).and_then(Object::as_stream) else { return Vec::new() };
        if !s.dict.get(b"Subtype").is_ok_and(|t| t.as_name().is_ok_and(|n| n == b"Form")) {
            return Vec::new();
        }
        let own = s.dict.get(b"Matrix").ok().and_then(|m| matrix(m.as_array().ok()?)).unwrap_or(SAME);
        let plain = s.decompressed_content().unwrap_or_else(|_| s.content.clone());
        let resources = s.dict.get(b"Resources").ok().and_then(|r| doc.dereference(r).ok()).and_then(|r| r.1.as_dict().ok());
        let mut found = self.read(&plain, resources, depth);
        found.iter_mut().for_each(|c| c.2 = on(own, c.2));
        self.known.insert(id, found.clone());
        found
    }
}

/// Lage der Fläche, aus den Anweisungen, die [`read_mark`] erkannt hat.
fn corner(ops: &[Operation]) -> Option<Point> {
    let mut now = SAME;
    for op in ops {
        match op.operator.as_str() {
            "cm" => now = then(matrix(&op.operands)?, now),
            "m" | "re" => return Some(on(now, (op.operands.first()?.as_float().ok()?, op.operands.get(1)?.as_float().ok()?))),
            _ => {}
        }
    }
    None
}

/// Sichtbarer Teil der Fläche auf einem Blatt.
fn shown(a: Area, sheet: Area) -> Option<Area> {
    let r = [a[0].max(sheet[0]), a[1].max(sheet[1]), a[2].min(sheet[2]), a[3].min(sheet[3])];
    (r[2] - r[0] > 0.5 && r[3] - r[1] > 0.5).then_some(r)
}

/// Flächen der Punkte je Seite.
fn areas(doc: &Document) -> Vec<(ObjectId, usize, Area)> {
    let mut reader = Reader { doc, known: HashMap::new() };
    let mut out = Vec::new();
    for page in doc.get_pages().into_values() {
        let Ok(dict) = doc.get_dictionary(page) else { continue };
        let sheet: Option<Area> = dict.get(b"MediaBox").ok().and_then(|b| b.as_array().ok()).and_then(|b| b.iter().filter_map(|o| o.as_float().ok()).collect::<Vec<_>>().try_into().ok());
        let Some(sheet) = sheet else { continue };
        let bytes = doc.get_page_content(page);
        let resources = dict.get(b"Resources").ok().and_then(|r| doc.dereference(r).ok()).and_then(|r| r.1.as_dict().ok());
        // ein Bild teilt den Punkt in Stücke mit denselben Ecken
        let mut open: HashMap<usize, Point> = HashMap::new();
        let mut done = std::collections::HashSet::new();
        for (n, begin, p) in reader.read(&bytes, resources, 0) {
            if begin {
                open.insert(n, p);
            } else if let Some(q) = open.remove(&n) {
                let area = [p.0.min(q.0), p.1.min(q.1), p.0.max(q.0), p.1.max(q.1)];
                if let Some(area) = shown(area, sheet).filter(|_| done.insert((n, area.map(|v| v as i32)))) {
                    out.push((page, n, area));
                }
            }
        }
    }
    out
}

/// Ziel des Links `l` im PDF: eine Adresse im Netz oder `#Kennung` eines Punkts. Dateien liegen nur auf
/// dem eigenen Rechner.
pub(super) fn target(l: &str) -> Option<String> {
    use mindfrei_core::links::{resolve, LinkTarget};
    match resolve(l, None)? {
        LinkTarget::Topic(uid) => Some(format!("#{uid}")),
        LinkTarget::Url(u) => mindfrei_core::office::web_link(&u),
        LinkTarget::File(_) => None,
    }
}

/// Punkt, zu dem ein Link von der gezeichneten Seite `from` führt: der eigene, sonst der erste mit der Kennung.
fn goal(tags: &[Tag], from: usize, uid: &str) -> Option<usize> {
    let mut all = tags.iter().enumerate().filter(|(_, t)| !uid.is_empty() && t.uid == uid);
    all.clone().find(|(_, t)| t.order.0 == from).or_else(|| all.next()).map(|(i, _)| i)
}

/// Legt über jeden gezeichneten Punkt mit Link eine Stelle zum Anklicken.
pub(super) fn add(doc: &mut Document, tags: &[Tag]) -> lopdf::Result<()> {
    if tags.iter().all(|t| t.link.is_none()) {
        return Ok(());
    }
    let areas = areas(doc);
    let mut per_page: BTreeMap<ObjectId, Vec<Object>> = BTreeMap::new();
    for &(page, n, [x0, y0, x1, y1]) in &areas {
        let Some((tag, link)) = tags.get(n).and_then(|t| Some((t, t.link.as_deref()?))) else { continue };
        let mut note = dictionary! {
            "Type" => "Annot", "Subtype" => "Link",
            "Rect" => vec![x0.into(), y0.into(), x1.into(), y1.into()],
            "Border" => vec![0.into(), 0.into(), 0.into()],
            // auch beim Drucken gültig
            "F" => 4,
        };
        if let Some(uid) = link.strip_prefix('#') {
            // das Ziel gibt es nicht mehr oder es ist nicht im PDF
            let Some(to) = goal(tags, tag.order.0, uid) else { continue };
            let Some(&(sheet, _, [x, _, _, top])) = areas.iter().find(|a| a.1 == to) else { continue };
            note.set("Dest", vec![sheet.into(), "XYZ".into(), (x - 20.0).max(0.0).into(), (top + 20.0).into(), Object::Null]);
        } else {
            note.set("A", dictionary! { "Type" => "Action", "S" => "URI", "URI" => Object::string_literal(link) });
            note.set("Contents", text_string(link));
        }
        let id = doc.add_object(note);
        per_page.entry(page).or_default().push(id.into());
    }
    for (page, notes) in per_page {
        doc.get_object_mut(page)?.as_dict_mut()?.set("Annots", notes);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
