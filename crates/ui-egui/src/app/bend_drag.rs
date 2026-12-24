//! Linien biegen: Ziehpunkte an den Enden und Biegepunkt in der Mitte.

use super::*;
use mindfrei_core::look::{ArrowLook, LineShape};

/// Welcher Griff einer Linie gezogen wird.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Grip {
    /// Ziehpunkt am Anfang (0) oder Ende (1)
    End(usize),
    /// Biegepunkt in der Mitte: Stelle auf der Kurve und Punkt auf der Linie (Welt)
    Middle(f32, route::P),
}

/// Laufendes Biegen einer Linie.
#[derive(Clone, Debug)]
pub(super) struct BendDrag {
    target: draw::BendTarget,
    grip: Grip,
    /// gespeicherte Form und Aussehen der Beziehung vor dem Ziehen
    bend: Option<route::Bend>,
    look: Option<String>,
    /// Kurve beim Anfassen und Stelle, an der die Maus gedrückt wurde (Welt)
    curve: route::Curve,
    press: route::P,
}

impl Mindfrei {
    /// Ziehpunkt einer Linie ziehen: Form live zeigen, beim Loslassen als ein Schritt
    /// über `node.bend` bzw. `arrow.set` speichern. `over`: Griff an der Druckstelle `press`.
    pub(super) fn bend_drag(&mut self, resp: &egui::Response, layout: &Layout, over: Option<(draw::BendTarget, Grip)>, press: route::P, world: route::P) {
        let primary = resp.ctx.input(|i| i.pointer.button_down(egui::PointerButton::Primary) || i.pointer.button_released(egui::PointerButton::Primary));
        if resp.drag_started() && primary && self.link_from.is_none() {
            if let Some(d) = over.and_then(|(target, grip)| self.bend_start(layout, target, grip, press)) {
                self.commit_edit();
                self.drag_bend = Some(d);
            }
        }
        let Some(d) = self.drag_bend.clone() else { return };
        if resp.dragged() {
            self.bend_live(layout, &d, world);
        }
        if resp.drag_stopped() || !resp.ctx.input(|i| i.pointer.any_down()) {
            self.drag_bend = None;
            self.bend_finish(d);
        }
    }

    fn bend_start(&self, layout: &Layout, target: draw::BendTarget, grip: Grip, press: route::P) -> Option<BendDrag> {
        let (bend, look, curve) = match target {
            draw::BendTarget::Node(id) => (self.s.map.nodes.get(id)?.bend, None, layout.curve(id)?),
            draw::BendTarget::Arrow(i) => {
                let a = self.s.map.arrows.get(i)?;
                let c = route::arrow_curve(layout, &self.s.map, i)?;
                let c = if ArrowLook::of(a).shape == LineShape::Straight {
                    // eine Gerade biegt sich aus ihrer geraden Form heraus
                    let on = |t: f32| (c[0].0 + (c[3].0 - c[0].0) * t, c[0].1 + (c[3].1 - c[0].1) * t);
                    [c[0], on(1.0 / 3.0), on(2.0 / 3.0), c[3]]
                } else {
                    c
                };
                (a.bend, a.look.clone(), c)
            }
        };
        Some(BendDrag { target, grip, bend, look, curve, press })
    }

    /// Form während des Ziehens in die Map schreiben (ohne Schritt im Verlauf).
    fn bend_live(&mut self, layout: &Layout, d: &BendDrag, world: route::P) {
        let bend = match (d.grip, d.target) {
            (Grip::Middle(t, on), target) => {
                // der Punkt auf der Linie wandert mit dem Zeiger; immer von der Form beim Anfassen aus
                let through = (on.0 + world.0 - d.press.0, on.1 + world.1 - d.press.1);
                match target {
                    draw::BendTarget::Node(_) => Some(route::bend_of(&route::pull(&d.curve, t, through))),
                    draw::BendTarget::Arrow(i) => route::pull_arrow(layout, &self.s.map, i, &d.curve, t, through),
                }
            }
            // aktuelle Form (auch die automatische) als Ausgang nehmen und einen Ziehpunkt versetzen
            (Grip::End(k), draw::BendTarget::Node(id)) => layout.curve(id).map(|c| {
                let mut b = route::bend_of(&c);
                let end = if k == 0 { c[0] } else { c[3] };
                b[k] = (world.0 - end.0, world.1 - end.1);
                b
            }),
            (Grip::End(k), draw::BendTarget::Arrow(i)) => route::arrow_curve(layout, &self.s.map, i).and_then(|c| {
                let mut b = route::arrow_bend_of(layout, &self.s.map, i, &c)?;
                let a = self.s.map.arrows.get(i)?;
                let m = layout.get(if k == 0 { a.from } else { a.to })?.rect.center();
                b[k] = (world.0 - m.0, world.1 - m.1);
                Some(b)
            }),
        };
        let Some(bend) = bend else { return };
        match d.target {
            draw::BendTarget::Node(id) => {
                if let Some(n) = self.s.map.nodes.get_mut(id) {
                    n.bend = Some(bend);
                }
            }
            draw::BendTarget::Arrow(i) => {
                if let Some(a) = self.s.map.arrows.get_mut(i) {
                    a.bend = Some(bend);
                    let mut lk = ArrowLook::of(a);
                    if lk.shape == LineShape::Straight {
                        lk.shape = LineShape::Curve;
                        a.look = Some(lk.encode());
                    }
                }
            }
        }
    }

    /// Abgebrochen: Form und Aussehen wie vor dem Ziehen.
    pub(super) fn bend_back(&mut self, d: BendDrag) {
        match d.target {
            draw::BendTarget::Node(id) => {
                if let Some(n) = self.s.map.nodes.get_mut(id) {
                    n.bend = d.bend;
                }
            }
            draw::BendTarget::Arrow(i) => {
                if let Some(a) = self.s.map.arrows.get_mut(i) {
                    (a.bend, a.look) = (d.bend, d.look);
                }
            }
        }
    }

    /// Losgelassen: alte Form zurücksetzen und die neue als Befehl ausführen.
    fn bend_finish(&mut self, d: BendDrag) {
        let mut straight = false;
        let now = match d.target {
            draw::BendTarget::Node(id) => self.s.map.nodes.get_mut(id).map(|n| std::mem::replace(&mut n.bend, d.bend)),
            draw::BendTarget::Arrow(i) => self.s.map.arrows.get_mut(i).map(|a| {
                straight = a.look != d.look;
                a.look = d.look;
                std::mem::replace(&mut a.bend, d.bend)
            }),
        };
        let Some(now) = now.filter(|&n| n != d.bend || straight) else { return };
        let v = json!(now.map(|b| b.map(|p| [p.0, p.1])));
        match d.target {
            draw::BendTarget::Node(id) => {
                self.exec("node.bend", json!({"id": id, "bend": v}));
            }
            draw::BendTarget::Arrow(i) if straight => {
                let steps = [("arrow.style", json!({"index": i, "shape": "curve"})), ("arrow.set", json!({"index": i, "bend": v}))];
                if let Err(e) = self.s.execute_batch("Beziehung ändern", &[], &steps) {
                    return self.failed(&e);
                }
            }
            draw::BendTarget::Arrow(i) => {
                self.exec("arrow.set", json!({"index": i, "bend": v}));
            }
        }
        self.status = "Linie gebogen – Doppelklick auf einen Ziehpunkt führt sie wieder automatisch".into();
    }
}
