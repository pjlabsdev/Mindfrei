//! Seiteneinrichtung: Papier, Maßstab, Blätter und Kopfzeile.

use super::*;

impl PageSetup {
    pub fn paper_mm(&self) -> (f32, f32) {
        if self.paper == "custom" {
            return (self.custom.0.clamp(20.0, 5000.0), self.custom.1.clamp(20.0, 5000.0));
        }
        PAPERS.iter().find(|p| p.id.eq_ignore_ascii_case(&self.paper)).map(|p| (p.w, p.h)).unwrap_or((210.0, 297.0))
    }

    /// Seitengröße in Punkt (1/72 Zoll), ausgerichtet nach Einstellung bzw. Form der Map.
    pub fn page_pt(&self, content_w: f32, content_h: f32) -> (f32, f32) {
        let (w, h) = self.paper_mm();
        let (short, long) = (w.min(h), w.max(h));
        let landscape = match self.orientation {
            Orientation::Landscape => true,
            Orientation::Portrait => false,
            Orientation::Auto => content_w >= content_h,
        };
        let (pw, ph) = if self.paper == "custom" { (w, h) } else if landscape { (long, short) } else { (short, long) };
        (pw * MM_TO_PT, ph * MM_TO_PT)
    }

    /// Freier Rand um die Map in pt (links, oben, rechts, unten): Rahmen plus Rand.
    pub fn insets(&self) -> [f32; 4] {
        let m = self.margins().map(|v| v * MM_TO_PT);
        let f = self.frame.insets();
        [f[0] + m[0], f[1] + m[1], f[2] + m[2], f[3] + m[3]]
    }

    /// Fläche, in deren Ecke der Schriftkopf steht (x, y, w, h in pt): mit Rahmen bündig in
    /// dessen Innenkante (wie bei technischen Zeichnungen), sonst innerhalb des Rands.
    pub fn title_area(&self, page: (f32, f32)) -> (f32, f32, f32, f32) {
        if self.frame.on() {
            return self.frame.parts(page).inner;
        }
        let [l, t, r, b] = self.margins().map(|v| v.max(4.0) * MM_TO_PT);
        (l, t, page.0 - l - r, page.1 - t - b)
    }

    /// Kasten und Felder des Schriftkopfs auf einem Blatt der Größe `page` (pt).
    pub fn title_cells(&self, page: (f32, f32)) -> ((f32, f32, f32, f32), Vec<TbCell>) {
        self.title_block.cells_in(self.title_area(page))
    }

    /// Platz, den der Schriftkopf oben oder unten von der Map wegnimmt (pt).
    pub fn title_reserve(&self, page: (f32, f32)) -> f32 {
        let a = self.title_area(page);
        let r = self.title_block.reserve_in(a.2);
        if r <= 0.0 {
            return 0.0;
        }
        // mit Rahmen liegt der Kasten an der Rahmenlinie, der Rand ist schon abgezogen
        if self.frame.on() {
            let m = self.margins();
            let footer = if self.footer_above_title() { FOOTER_LINE_PT } else { 0.0 };
            (r + footer - if self.title_block.corner.bottom() { m[3] } else { m[1] } * MM_TO_PT).max(0.0)
        } else {
            r
        }
    }

    /// Blatt in Punkt und Maßstab, mit dem eine Map der Größe `content_w × content_h` (Punkte der
    /// Arbeitsfläche) innerhalb der Ränder eingepasst wird – für Druck, PDF und Seitenansicht gleich.
    pub fn fit(&self, content_w: f32, content_h: f32) -> (f32, f32, f32) {
        let (pw, ph) = self.page_pt(content_w, content_h);
        let [l, t, r, b] = self.insets();
        let res = self.title_reserve((pw, ph));
        let z = ((pw - l - r).max(10.0) / content_w.max(1.0)).min((ph - t - b - res).max(10.0) / content_h.max(1.0)).clamp(0.01, 3.0);
        (pw, ph, z)
    }

    /// Blätter für eine Map mit den Weltgrenzen `(x, y, w, h)`. Mit Blatt auf der Arbeitsfläche
    /// bleibt die Map in Originalgröße (Schrift in pt wie eingestellt) und belegt so viele Seiten
    /// wie nötig; „Automatisch“ wählt die Ausrichtung mit den wenigsten Seiten. Ohne Blatt
    /// (unbegrenzt) oder mit „Auf eine Seite einpassen“ wird auf eine Seite eingepasst, mit
    /// „Auf Seitenbreite einpassen“ auf eine Seite in der Breite.
    pub fn sheets(&self, content: (f32, f32, f32, f32)) -> Sheets {
        let auto = self.sheets_auto(content);
        match self.live_pin(&auto) {
            Some(pin) => self.pinned(pin, content),
            None => auto,
        }
    }

    /// Blätter mittig um die Map, ohne fixierte Lage.
    pub fn sheets_auto(&self, content: (f32, f32, f32, f32)) -> Sheets {
        let (x, y, w, h) = content;
        let (w, h) = (w.max(1.0), h.max(1.0));
        let (cx, cy) = (x + w / 2.0, y + h / 2.0);
        let [l, t, r, b] = self.insets();
        // Platz für den Schriftkopf: die Map rückt von ihm weg
        let reserve = |page: (f32, f32)| self.title_reserve(page);
        let make = |page: (f32, f32), cols: u32, rows: u32, scale: f32| {
            let (ww, wh) = (cols as f32 * page.0 / scale, rows as f32 * page.1 / scale);
            let shift = reserve(page) / 2.0 / scale * if self.title_block.corner.bottom() { 1.0 } else { -1.0 };
            // ungleiche Ränder (Heftrand): Mitte des freien Bereichs statt Blattmitte
            let (sx, sy) = ((l - r) / 2.0 / scale, (t - b) / 2.0 / scale);
            Sheets { page, cols, rows, scale, origin: (cx - ww / 2.0 - sx, cy - wh / 2.0 + shift - sy) }
        };
        if self.fit_one || (!self.canvas && !self.fit_width) {
            let (pw, ph, z) = self.fit(w, h);
            return make((pw, ph), 1, 1, z);
        }
        if self.fit_width {
            // eine Seite breit; die Ausrichtung folgt bei „Automatisch“ der Form der Map
            let page = self.page_pt(w, h);
            let z = ((page.0 - l - r).max(10.0) / w).clamp(0.01, 3.0);
            // kleine Toleranz: Was genau passt, braucht keine zweite Seite
            let rows = (((h * z + t + b + reserve(page)) / page.1 - 0.001).ceil() as u32).clamp(1, 400);
            return make(page, 1, rows, z);
        }
        let z = self.scale();
        let tiles = |(pw, ph): (f32, f32)| {
            let n = |len: f32, edge: f32, p: f32| (((len * z + edge) / p).ceil() as u32).clamp(1, 400);
            (n(w, l + r, pw), n(h + reserve((pw, ph)) / z, t + b, ph))
        };
        let pick = |landscape: bool| {
            let mut o = self.clone();
            o.orientation = if landscape { Orientation::Landscape } else { Orientation::Portrait };
            o.page_pt(w, h)
        };
        let page = match self.orientation {
            Orientation::Auto if self.paper != "custom" => {
                let (a, b) = (pick(w >= h), pick(w < h));
                let (ta, tb) = (tiles(a), tiles(b));
                if tb.0 * tb.1 < ta.0 * ta.1 { b } else { a }
            }
            _ => self.page_pt(w, h),
        };
        let (cols, rows) = tiles(page);
        make(page, cols, rows, z)
    }

    /// Maßstab als Faktor (pt auf Papier je Punkt der Arbeitsfläche)
    pub fn scale(&self) -> f32 {
        (self.scale_pct / 100.0).clamp(0.1, 4.0)
    }

    pub fn has_header(&self) -> bool {
        self.header.iter().any(|h| !h.trim().is_empty())
    }

    pub fn has_footer(&self) -> bool {
        self.footer.iter().any(|h| !h.trim().is_empty())
    }

    /// Fußzeile mit eingesetzten Platzhaltern (siehe [`PageVars::fill`]).
    pub fn footer_text(&self, part: usize, vars: &PageVars) -> String {
        self.footer.get(part).map_or_else(String::new, |h| vars.fill(h))
    }

    /// Der Schriftkopf liegt unten bündig im Rahmen: die Fußzeile steht dann darüber.
    pub fn footer_above_title(&self) -> bool {
        self.has_footer() && self.frame.on() && self.title_block.visible() && self.title_block.corner.bottom()
    }

    /// Kopfzeile mit eingesetzten Platzhaltern (siehe [`PageVars::fill`]).
    pub fn header_text(&self, part: usize, vars: &PageVars) -> String {
        self.header.get(part).map_or_else(String::new, |h| vars.fill(h))
    }

    /// Kurzer Name für Menüband und Statuszeile, z. B. „A4 quer“ oder „Unbegrenzt“.
    pub fn short_label(&self, content_w: f32, content_h: f32) -> String {
        if !self.canvas {
            return "Unbegrenzt".into();
        }
        self.short_label_for(self.sheets((0.0, 0.0, content_w, content_h)).page)
    }

    /// Kurzer Name für ein Blatt der Größe `page` (pt), z. B. „A4 quer“.
    pub fn short_label_for(&self, page: (f32, f32)) -> String {
        if !self.canvas {
            return "Unbegrenzt".into();
        }
        let (pw, ph) = page;
        let name = if self.paper == "custom" {
            format!("{:.0} × {:.0} mm", self.custom.0, self.custom.1)
        } else {
            PAPERS.iter().find(|p| p.id.eq_ignore_ascii_case(&self.paper)).map_or_else(|| self.paper.clone(), |p| p.id.to_string())
        };
        if self.paper == "custom" {
            name
        } else {
            format!("{name} {}", if pw > ph { "quer" } else { "hoch" })
        }
    }

    pub fn encode(&self) -> String {
        let o = match self.orientation {
            Orientation::Auto => "auto",
            Orientation::Portrait => "portrait",
            Orientation::Landscape => "landscape",
        };
        let mut s = format!(
            "{}|{}x{}|{o}|{}|{}|{}|{}|{}|{}|{}|{}",
            self.paper, self.custom.0, self.custom.1, self.margin_mm, self.background, self.canvas, if self.fit_one { "true" } else if self.fit_width { "width" } else { "false" }, self.scale_pct, esc(&self.header[0]), esc(&self.header[1]), esc(&self.header[2])
        );
        let (head, fields) = self.title_block.encode();
        // Teile, die der Standard sind, fehlen am Ende; stehen spätere dahinter, bleiben sie leer
        let frame = if self.frame == Frame::default() { String::new() } else { self.frame.encode() };
        let mut rest = vec![head, fields, frame, self.encode_pin(), self.encode_pin_options(), self.encode_sides(), self.encode_guides(), esc(&self.footer[0]), esc(&self.footer[1]), esc(&self.footer[2])];
        while rest.last().is_some_and(String::is_empty) {
            rest.pop();
        }
        for part in rest {
            s.push('|');
            s.push_str(&part);
        }
        s
    }

    pub fn decode(s: &str) -> Self {
        let mut p = PageSetup::default();
        let parts: Vec<&str> = s.split('|').collect();
        if let Some(v) = parts.first().filter(|v| !v.is_empty()) {
            p.paper = v.to_string();
        }
        if let Some((a, b)) = parts.get(1).and_then(|v| v.split_once('x')) {
            let num = |v: &str, d: f32| v.parse::<f32>().ok().filter(|x| x.is_finite()).map_or(d, |x| x.clamp(20.0, 5000.0));
            p.custom = (num(a, p.custom.0), num(b, p.custom.1));
        }
        p.orientation = match parts.get(2).copied() {
            Some("portrait") => Orientation::Portrait,
            Some("landscape") => Orientation::Landscape,
            _ => Orientation::Auto,
        };
        if let Some(m) = parts.get(3).and_then(|v| v.parse::<f32>().ok()).filter(|m| m.is_finite()) {
            p.margin_mm = m.clamp(0.0, 40.0);
        }
        if let Some(b) = parts.get(4) {
            p.background = *b != "false";
        }
        p.canvas = parts.get(5).is_some_and(|c| *c == "true");
        p.fit_one = parts.get(6).is_some_and(|c| *c == "true");
        p.fit_width = parts.get(6).is_some_and(|c| *c == "width");
        if let Some(z) = parts.get(7).and_then(|v| v.parse::<f32>().ok()).filter(|z| z.is_finite()) {
            p.scale_pct = z.clamp(10.0, 400.0);
        }
        for (slot, h) in p.header.iter_mut().zip(parts.iter().skip(8)) {
            *slot = unesc(h);
        }
        if let Some(head) = parts.get(11) {
            p.title_block = TitleBlock::decode(head, parts.get(12).copied().unwrap_or_default());
        }
        if let Some(f) = parts.get(13).filter(|f| !f.is_empty()) {
            p.frame = Frame::decode(f);
        }
        if let Some(f) = parts.get(14) {
            p.decode_pin(f);
        }
        if let Some(f) = parts.get(15) {
            p.decode_pin_options(f);
        }
        if let Some(f) = parts.get(16) {
            p.decode_sides(f);
        }
        if let Some(f) = parts.get(17) {
            p.decode_guides(f);
        }
        for (slot, f) in p.footer.iter_mut().zip(parts.iter().skip(18)) {
            *slot = unesc(f);
        }
        p
    }

    pub fn label(&self) -> String {
        if self.paper == "custom" {
            format!("Frei ({:.0} × {:.0} mm)", self.custom.0, self.custom.1)
        } else {
            PAPERS.iter().find(|p| p.id == self.paper).map(|p| p.label.to_string()).unwrap_or_else(|| self.paper.clone())
        }
    }
}
