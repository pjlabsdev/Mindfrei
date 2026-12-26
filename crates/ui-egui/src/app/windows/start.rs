//! Womit ein Fenster beginnt und was ein eigenes bekommt.

use super::*;

impl Mindfrei {
    /// Eine weitere Mindmap mit denselben Einstellungen. Lässt sich die Datei nicht öffnen, sagt es dieses
    /// Fenster, und es geht keines auf.
    pub(super) fn new_window(&mut self, ctx: &egui::Context, start: Start) -> Option<Mindfrei> {
        let mut a = Mindfrei::build(ctx, self.current_settings());
        a.window = desk(|d| {
            d.next += 1;
            d.next - 1
        });
        // das Protokoll läuft schon, und nach Updates sucht das erste Fenster
        a.dev = devmode::DevMode::joined(&a.beh.dev);
        a.update_checked = true;
        match start {
            Start::Template(i) => a.do_pending(Pending::Template(i)),
            Start::File(p) => {
                a.load(p);
                // weder geöffnet noch nach dem Kennwort gefragt
                if a.document == 0 && a.password_dlg.is_none() {
                    (self.notice, self.status) = (a.notice, a.status);
                    return None;
                }
                (self.recent, self.recent_times) = (a.recent.clone(), a.recent_times.clone());
            }
            Start::Again => {
                a.do_pending(Pending::Template(0));
                // unberührt: Was hier geöffnet wird, nimmt dieses Fenster
                (a.document, a.status) = (0, String::new());
                if a.beh.start != behaviour::StartWith::Blank {
                    a.backstage = Some(backstage::Page::Home);
                }
            }
            Start::Twin => self.make_twin(&mut a),
            Start::Recovery => {
                a.offer_recovery();
                a.recovery.as_ref()?;
            }
        }
        Some(a)
    }

    /// Ein Fenster, das nur für eine Datei oder Sicherung aufging und nun doch nichts zeigt, geht wieder.
    pub(in crate::app) fn leave_if_empty(&mut self, ctx: &egui::Context) {
        if self.window != 0 && self.document == 0 && self.password_dlg.is_none() && self.untouched() {
            self.allow_close = true;
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }

    /// Unberührtes Beispiel vom Start: Dafür braucht eine Mindmap kein zweites Fenster.
    fn untouched(&self) -> bool {
        self.s.path.is_none() && !self.s.dirty && self.s.undo.is_empty() && self.recovery.is_none() && self.recovery_file.is_none()
    }

    /// Öffnet in einem anderen Fenster, was dieses sonst ersetzte. `false`: hier weitermachen.
    pub(in crate::app) fn elsewhere(&mut self, p: &Pending) -> bool {
        if !running() || self.confirm || self.recovery.is_some() {
            return false;
        }
        let ctx = self.ctx.clone().unwrap_or_default();
        let start = match p {
            Pending::OpenPath(f) => {
                let f = PathBuf::from(f);
                if show_open(&ctx, &f) {
                    self.backstage = None;
                    return true;
                }
                if !self.beh.own_window || self.untouched() {
                    return false;
                }
                // dieselbe Datei noch einmal: Sie ist schon zu sehen
                if self.s.path.as_deref().is_some_and(|own| same_file(own, &f)) {
                    self.backstage = None;
                    return true;
                }
                Start::File(f)
            }
            Pending::Open | Pending::Import if self.beh.own_window => {
                // erst wählen lassen: Abbrechen ändert nichts
                if let Some(f) = Self::pick_map(*p == Pending::Import) {
                    self.request(Pending::OpenPath(f.to_string_lossy().into_owned()));
                }
                return true;
            }
            // das Beispiel vom Start weicht, eine selbst begonnene leere Mindmap nicht
            Pending::Template(i) if self.beh.own_window && !(self.document == 0 && self.untouched()) => Start::Template(*i),
            _ => return false,
        };
        self.commit_edit();
        self.backstage = None;
        open(start);
        true
    }
}
