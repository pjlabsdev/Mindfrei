//! Stift für den Filter: Was nicht passt, tritt vor den Hintergrund zurück.

use super::*;

pub(super) struct FadePen<'a> {
    pub inner: &'a mut dyn Pen,
    pub ground: Color32,
    /// So deutlich ist das gerade Gezeichnete (1 = voll da)
    pub seen: f32,
}

impl FadePen<'_> {
    /// Deckend zum Hintergrund hin gemischt: Übereinander Gezeichnetes scheint nicht durch.
    fn c(&self, c: Color32) -> Color32 {
        if self.seen >= 1.0 || c.a() == 0 {
            c
        } else if c.is_opaque() {
            mix(self.ground, c, self.seen)
        } else {
            c.gamma_multiply(self.seen)
        }
    }

    fn s(&self, s: Option<(f32, Color32)>) -> Option<(f32, Color32)> {
        s.map(|(w, c)| (w, self.c(c)))
    }
}

impl Pen for FadePen<'_> {
    fn fade(&mut self, seen: f32) {
        self.seen = seen;
    }
    fn bezier(&mut self, p: [Pos2; 4], w: f32, c: Color32, dashed: bool) {
        self.inner.bezier(p, w, self.c(c), dashed);
    }
    fn polyline(&mut self, pts: &[Pos2], w: f32, c: Color32, dashed: bool) {
        self.inner.polyline(pts, w, self.c(c), dashed);
    }
    fn rect(&mut self, r: Rect, radius: f32, fill: Color32, stroke: Option<(f32, Color32)>) {
        self.inner.rect(r, radius, self.c(fill), self.s(stroke));
    }
    fn circle(&mut self, at: Pos2, r: f32, fill: Color32, stroke: Option<(f32, Color32)>) {
        self.inner.circle(at, r, self.c(fill), self.s(stroke));
    }
    fn polygon(&mut self, pts: &[Pos2], fill: Color32) {
        self.inner.polygon(pts, self.c(fill));
    }
    fn fill_shape(&mut self, pts: &[Pos2], fill: Color32) {
        self.inner.fill_shape(pts, self.c(fill));
    }
    fn text(&mut self, p: Pos2, anchor: Align2, s: &str, size: f32, bold: bool, c: Color32) {
        self.inner.text(p, anchor, s, size, bold, self.c(c));
    }
    fn text_italic(&mut self, p: Pos2, anchor: Align2, s: &str, size: f32, bold: bool, c: Color32) {
        self.inner.text_italic(p, anchor, s, size, bold, self.c(c));
    }
    fn text_turned(&mut self, center: Pos2, s: &str, size: f32, style: (bool, bool), c: Color32, deg: f32) {
        self.inner.text_turned(center, s, size, style, self.c(c), deg);
    }
    fn image(&mut self, r: Rect, key: &str) {
        self.inner.image(r, key);
        if self.seen < 1.0 {
            self.inner.rect(r, 0.0, self.ground.gamma_multiply(1.0 - self.seen), None);
        }
    }
    fn alt_begin(&mut self, alt: &str) {
        self.inner.alt_begin(alt);
    }
    fn alt_end(&mut self) {
        self.inner.alt_end();
    }
    fn raw(&mut self, svg: &str) {
        self.inner.raw(svg);
    }
    fn canvas(&self) -> Option<Rect> {
        self.inner.canvas()
    }
}
