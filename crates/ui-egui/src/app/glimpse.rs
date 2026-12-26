//! Vorschau an der Map, wie in Word: Schwebt der Zeiger in einem Menü über einer Schrift, einer Farbe
//! oder einem Design, sieht die Map schon so aus. Der Befehl läuft dafür auf einer Kopie; erst der Klick
//! ändert die Map selbst.

use super::*;
use crate::model::Map;

/// So lange (s) ruht der Zeiger auf einem Eintrag, bis die erste Vorschau kommt.
const REST: f64 = 0.15;
/// Größere Maps würden beim Wandern durch ein Menü ruckeln.
const MOST: usize = 3000;

/// Was ein Klick auf den Eintrag unter dem Zeiger täte.
#[derive(Clone, Debug, PartialEq)]
struct Offer {
    /// betroffene Punkte; leer = Befehl für die ganze Map
    ids: Vec<NodeId>,
    cmd: &'static str,
    params: serde_json::Value,
}

struct Shown {
    offer: Offer,
    /// die Map, für die die Vorschau gilt
    from: Map,
    /// `None` = der Befehl ginge hier nicht
    map: Option<Map>,
}

#[derive(Default)]
pub(super) struct Glimpse {
    /// aus diesem Bild
    offer: Option<Offer>,
    /// Eintrag unter dem Zeiger und seit wann
    over: Option<(Offer, f64)>,
    shown: Option<Shown>,
    /// Die Arbeitsfläche zeigt gerade die Vorschau
    pub(super) on: bool,
}

impl Mindfrei {
    /// Vorschau eines Befehls für die ausgewählten Punkte.
    pub(super) fn offer_sel(&mut self, cmd: &'static str, params: serde_json::Value) {
        // in einer Tabelle gilt die Wahl den Zellen
        if self.cell_cursor().is_none() && !self.no_topic() {
            let ids = self.meant(cmd);
            self.offer(ids, cmd, params);
        }
    }

    /// Vorschau eines Befehls für die ganze Map.
    pub(super) fn offer_map(&mut self, cmd: &'static str, params: serde_json::Value) {
        self.offer(Vec::new(), cmd, params);
    }

    fn offer(&mut self, ids: Vec<NodeId>, cmd: &'static str, params: serde_json::Value) {
        if self.beh.live_preview && self.edit.is_none() && self.s.map.nodes.len() <= MOST {
            self.glimpse.offer = Some(Offer { ids, cmd, params });
        }
    }

    /// Setzt die Vorschau für dieses Bild an die Stelle der Map; Ergebnis: die echte Map.
    pub(super) fn show_glimpse(&mut self, ctx: &egui::Context) -> Option<Map> {
        let Some(offer) = self.glimpse.offer.take() else {
            (self.glimpse.over, self.glimpse.shown) = (None, None);
            return None;
        };
        let now = ctx.input(|i| i.time);
        let since = match &self.glimpse.over {
            Some((o, t)) if *o == offer => *t,
            _ => now,
        };
        self.glimpse.over = Some((offer.clone(), since));
        let m = &self.s.map;
        self.glimpse.shown.take_if(|s| s.from != *m);
        if self.glimpse.shown.as_ref().is_none_or(|s| s.offer != offer) {
            // ab der ersten Vorschau folgt die Map dem Zeiger sofort
            if self.glimpse.shown.is_none() && now - since < REST {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(REST - (now - since)));
                return None;
            }
            let map = engine::trial(m, self.s.sel, &offer.ids, offer.cmd, &offer.params);
            self.glimpse.shown = Some(Shown { offer, from: m.clone(), map });
        }
        let map = self.glimpse.shown.as_mut()?.map.take()?;
        self.glimpse.on = true;
        Some(std::mem::replace(&mut self.s.map, map))
    }

    pub(super) fn hide_glimpse(&mut self, real: Option<Map>) {
        self.glimpse.on = false;
        if let Some(real) = real {
            let map = std::mem::replace(&mut self.s.map, real);
            if let Some(s) = &mut self.glimpse.shown {
                s.map = Some(map);
            }
        }
    }
}

#[cfg(test)]
mod tests;
