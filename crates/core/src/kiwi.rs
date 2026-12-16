//! Leser für das „Kiwi“-Binärformat (Schema plus Nachricht), wie es neuere EdrawMind-Dateien
//! (`mm.bkiwi` + `mmpage/*.bin`) verwenden. Das Schema steht in der Datei selbst; gelesen wird
//! allgemein in `serde_json::Value`, damit Feldnamen statt fester Nummern zählen.

use serde_json::{Map as JMap, Value};

#[derive(Clone, Debug)]
pub struct Field {
    pub name: String,
    /// < 0: eingebauter Typ, sonst Index der Definition
    pub ty: i64,
    pub array: bool,
    pub value: u64,
}

#[derive(Clone, Debug)]
pub struct Def {
    pub name: String,
    /// 0 = Aufzählung, 1 = Struktur, 2 = Nachricht
    pub kind: u8,
    pub fields: Vec<Field>,
}

pub struct Reader<'a> {
    b: &'a [u8],
    i: usize,
    /// höchstens so viele Werte pro Nachricht (Schutz vor leeren Strukturen in riesigen Listen)
    left: usize,
}

impl<'a> Reader<'a> {
    pub fn new(b: &'a [u8]) -> Self {
        Reader { b, i: 0, left: b.len().saturating_mul(4).max(1 << 16) }
    }
    pub fn pos(&self) -> usize {
        self.i
    }
    fn byte(&mut self) -> Result<u8, String> {
        let v = *self.b.get(self.i).ok_or("Datei endet zu früh")?;
        self.i += 1;
        Ok(v)
    }
    fn varuint(&mut self) -> Result<u64, String> {
        let mut r = 0u64;
        let mut shift = 0;
        loop {
            let c = self.byte()?;
            if shift < 64 {
                r |= ((c & 127) as u64) << shift;
            }
            shift += 7;
            if c < 128 {
                return Ok(r);
            }
            if shift > 70 {
                return Err("ungültige Zahl".into());
            }
        }
    }
    fn varint(&mut self) -> Result<i64, String> {
        let r = self.varuint()?;
        Ok(((r >> 1) as i64) ^ -((r & 1) as i64))
    }
    fn string(&mut self) -> Result<String, String> {
        let rest = &self.b[self.i.min(self.b.len())..];
        let n = rest.iter().position(|&c| c == 0).ok_or("Text ohne Ende")?;
        let s = String::from_utf8_lossy(&rest[..n]).into_owned();
        self.i += n + 1;
        Ok(s)
    }
    fn float(&mut self) -> Result<f64, String> {
        let first = self.byte()?;
        if first == 0 {
            return Ok(0.0);
        }
        let b = [first, self.byte()?, self.byte()?, self.byte()?];
        let bits = u32::from_le_bytes(b).rotate_left(23);
        Ok(f32::from_bits(bits) as f64)
    }
}

/// Liest ein binäres Kiwi-Schema.
pub fn parse_schema(b: &[u8]) -> Result<Vec<Def>, String> {
    let mut r = Reader::new(b);
    let n = r.varuint()? as usize;
    if n > 10_000 {
        return Err("Schema zu groß".into());
    }
    let mut defs = Vec::with_capacity(n);
    for _ in 0..n {
        let name = r.string()?;
        let kind = r.byte()?;
        let fc = r.varuint()? as usize;
        if kind > 2 || fc > 10_000 {
            return Err(format!("Schema: ungültige Definition „{name}“"));
        }
        let mut fields = Vec::with_capacity(fc);
        for _ in 0..fc {
            let fname = r.string()?;
            let ty = r.varint()?;
            let array = r.byte()? != 0;
            let value = r.varuint()?;
            fields.push(Field { name: fname, ty, array, value });
        }
        defs.push(Def { name, kind, fields });
    }
    for d in &defs {
        for f in &d.fields {
            if d.kind != 0 && (f.ty < -8 || f.ty >= defs.len() as i64) {
                return Err(format!("Schema: unbekannter Typ in „{}.{}“", d.name, f.name));
            }
        }
    }
    Ok(defs)
}

/// Liest eine Nachricht der Definition `root` (Index) vollständig.
pub fn decode(defs: &[Def], root: usize, b: &[u8]) -> Result<Value, String> {
    let mut r = Reader::new(b);
    let v = value(defs, &mut r, root as i64, 0)?;
    Ok(v)
}

fn value(defs: &[Def], r: &mut Reader, ty: i64, depth: usize) -> Result<Value, String> {
    if depth > 200 {
        return Err("zu tief verschachtelt".into());
    }
    r.left = r.left.checked_sub(1).ok_or("Nachricht zu groß")?;
    Ok(match ty {
        -1 => Value::Bool(r.byte()? != 0),
        -2 => Value::from(r.byte()?),
        -3 | -7 => Value::from(r.varint()?),
        -4 | -8 => Value::from(r.varuint()?),
        -5 => Value::from(r.float()?),
        -6 => Value::String(r.string()?),
        t if t >= 0 => {
            let d = defs.get(t as usize).ok_or("unbekannter Typ")?;
            match d.kind {
                0 => Value::from(r.varuint()?),
                1 => {
                    let mut o = JMap::new();
                    for f in &d.fields {
                        let v = field(defs, r, f, depth)?;
                        o.insert(f.name.clone(), v);
                    }
                    Value::Object(o)
                }
                _ => {
                    let mut o = JMap::new();
                    loop {
                        let id = r.varuint()?;
                        if id == 0 {
                            break;
                        }
                        let f = d.fields.iter().find(|f| f.value == id).ok_or_else(|| format!("{}: unbekanntes Feld {id}", d.name))?;
                        let v = field(defs, r, f, depth)?;
                        o.insert(f.name.clone(), v);
                    }
                    Value::Object(o)
                }
            }
        }
        _ => return Err("unbekannter Typ".into()),
    })
}

fn field(defs: &[Def], r: &mut Reader, f: &Field, depth: usize) -> Result<Value, String> {
    if f.array {
        let n = r.varuint()? as usize;
        if n > r.b.len() {
            return Err("Liste zu lang".into());
        }
        let mut v = Vec::with_capacity(n.min(4096));
        for _ in 0..n {
            v.push(value(defs, r, f.ty, depth + 1)?);
        }
        Ok(Value::Array(v))
    } else {
        value(defs, r, f.ty, depth + 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vu(mut v: u64, out: &mut Vec<u8>) {
        loop {
            let b = (v & 127) as u8;
            v >>= 7;
            if v == 0 {
                out.push(b);
                return;
            }
            out.push(b | 128);
        }
    }

    #[test]
    fn schema_and_message() {
        // message Topic { uint id = 1; string text = 2; Topic[] kids = 3; float x = 4; }
        let mut s = vec![1u8];
        s.extend(b"Topic\0");
        s.push(2);
        vu(4, &mut s);
        for (name, ty, arr, v) in [("id", -4i64, 0u8, 1u64), ("text", -6, 0, 2), ("kids", 0, 1, 3), ("x", -5, 0, 4)] {
            s.extend(name.as_bytes());
            s.push(0);
            vu(((ty << 1) ^ (ty >> 63)) as u64, &mut s);
            s.push(arr);
            vu(v, &mut s);
        }
        let defs = parse_schema(&s).unwrap();
        assert_eq!(defs[0].fields.len(), 4);
        let mut m = Vec::new();
        vu(1, &mut m);
        vu(300, &mut m);
        vu(2, &mut m);
        m.extend("Wurzel\0".as_bytes());
        vu(3, &mut m);
        vu(1, &mut m);
        vu(2, &mut m);
        m.extend("Kind\0".as_bytes());
        vu(4, &mut m);
        m.extend(1.5f32.to_bits().rotate_right(23).to_le_bytes());
        vu(0, &mut m);
        vu(0, &mut m);
        let v = decode(&defs, 0, &m).unwrap();
        assert_eq!(v["id"], 300);
        assert_eq!(v["text"], "Wurzel");
        assert_eq!(v["kids"][0]["text"], "Kind");
        assert_eq!(v["kids"][0]["x"], 1.5);
    }
}
