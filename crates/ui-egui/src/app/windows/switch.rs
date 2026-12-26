//! Zwischen den Fenstern wechseln: Strg+F6 wie in Word und das Menü „Fenster wechseln“.

use super::*;

pub(in crate::app) fn only_one() -> bool {
    desk(|d| d.slots.len() < 2)
}

/// Titel aller Fenster, und ob es das eigene ist.
pub(in crate::app) fn names() -> Vec<(String, bool)> {
    let mut all: Vec<(String, bool)> = desk(|d| d.slots.iter().map(|s| (s.title.clone(), s.app.is_none())).collect());
    // gleich benannte unterscheidet eine Zahl
    let titles: Vec<String> = all.iter().map(|w| w.0.clone()).collect();
    for (i, w) in all.iter_mut().enumerate() {
        let before = titles[..i].iter().filter(|t| **t == w.0).count();
        if before > 0 {
            w.0 = format!("{} ({})", w.0, before + 1);
        }
    }
    all
}

impl Mindfrei {
    /// Das `i`-te Fenster der Liste nach vorne holen.
    pub(in crate::app) fn show_window(&self, i: usize) {
        let id = desk(|d| d.slots.get(i).map(|s| s.id));
        if let (Some(id), Some(ctx)) = (id, &self.ctx) {
            raise(ctx, id);
        }
    }

    /// Neues, nächstes und voriges Fenster.
    pub(in crate::app) fn window_command(&mut self, id: &str) {
        if id == "window.new" {
            if running() && !resting() {
                self.commit_edit();
                self.backstage = None;
                open(Start::Template(0));
            } else {
                self.request(Pending::Template(0));
            }
            return;
        }
        match id {
            "window.twin" if running() && !resting() => {
                self.backstage = None;
                return open(Start::Twin);
            }
            "window.sideBySide" => return self.side_by_side(),
            "window.syncScroll" => return self.scroll_together(),
            _ => {}
        }
        let all = names();
        let Some(own) = all.iter().position(|w| w.1).filter(|_| all.len() > 1) else {
            return self.refuse(None, crate::app::gates::ONE_WINDOW);
        };
        self.show_window((own + if id == "window.next" { 1 } else { all.len() - 1 }) % all.len());
    }
}
