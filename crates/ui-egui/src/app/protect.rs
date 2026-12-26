//! Kennwortschutz in der Oberfläche: beim Öffnen geschützter Dateien nach dem Kennwort fragen,
//! Kennwort setzen, ändern oder aufheben (Befehl `file.protect`).

use super::*;
use crate::i18n::{tr, trf};
use egui::RichText;

pub(crate) enum PwKind {
    /// geschützte Datei öffnen
    Open(PathBuf),
    /// Sicherung einer geschützten Datei wiederherstellen (Inhalt schon gelesen)
    Recover { bytes: Vec<u8>, orig: String },
    /// Kennwort für die offene Datei setzen oder aufheben
    Set,
}

pub(crate) struct PasswordDlg {
    pub kind: PwKind,
    pub pw: String,
    pub pw2: String,
    pub error: Option<String>,
    pub focus: bool,
}

impl PasswordDlg {
    pub fn new(kind: PwKind) -> Self {
        Self { kind, pw: String::new(), pw2: String::new(), error: None, focus: true }
    }
}

enum Act {
    None,
    Ok,
    Remove,
    Cancel,
}

impl Mindfrei {
    pub(super) fn password_dialog(&mut self, ctx: &egui::Context) {
        let Some(dlg) = self.password_dlg.as_mut() else { return };
        let set = matches!(dlg.kind, PwKind::Set);
        let protected = self.s.password.is_some();
        let title = if !set {
            tr("Kennwort eingeben")
        } else if protected {
            tr("Kennwort ändern")
        } else {
            tr("Mit Kennwort schützen")
        };
        let ready = gate(!dlg.pw.is_empty(), "Zuerst ein Kennwort eingeben").and(!set || dlg.pw == dlg.pw2, "Die Kennwörter stimmen nicht überein.");
        use super::dialog::{Dialog, Role};
        let r = Dialog::new(title)
            .id("kennwort")
            .width(340.0)
            .button_if("OK", Role::Default, ready)
            .button("Abbrechen", Role::Cancel)
            .button_if("Schutz aufheben", Role::Aside, gate(protected, "Die Datei hat kein Kennwort"))
            .show(ctx, |ui| {
                ui.set_max_width(380.0);
                match &dlg.kind {
                    PwKind::Open(p) => {
                        let name = p.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
                        ui.label(trf("„{}“ ist mit einem Kennwort geschützt.", &[&name]));
                    }
                    PwKind::Recover { .. } => {
                        ui.label(tr("Die Sicherung ist mit dem Kennwort der Datei geschützt."));
                    }
                    PwKind::Set => {
                        super::dialog::hint(ui, tr("Die Datei wird beim Speichern verschlüsselt. Ohne das Kennwort lässt sie sich nicht mehr öffnen – ein vergessenes Kennwort kann niemand wiederherstellen."));
                    }
                }
                ui.add_space(8.0);
                egui::Grid::new("kennwort").num_columns(2).spacing(vec2(10.0, 6.0)).show(ui, |ui| {
                    ui.label(tr("Kennwort:"));
                    let r = ui.add(egui::TextEdit::singleline(&mut dlg.pw).password(true).desired_width(220.0));
                    if dlg.focus {
                        r.request_focus();
                        dlg.focus = false;
                    }
                    ui.end_row();
                    if set {
                        ui.label(tr("Kennwort bestätigen:"));
                        ui.add(egui::TextEdit::singleline(&mut dlg.pw2).password(true).desired_width(220.0));
                        ui.end_row();
                    }
                });
                let mismatch = set && !dlg.pw2.is_empty() && dlg.pw != dlg.pw2;
                if let Some(e) = &dlg.error {
                    ui.label(RichText::new(crate::i18n::tr_dyn(e)).color(Color32::from_rgb(0xd1, 0x34, 0x38)));
                } else if mismatch {
                    ui.label(RichText::new(tr("Die Kennwörter stimmen nicht überein.")).color(Color32::from_rgb(0xd1, 0x34, 0x38)));
                }
            });
        let act = if r.cancel {
            Act::Cancel
        } else if r.is("OK") {
            Act::Ok
        } else if r.is("Schutz aufheben") {
            Act::Remove
        } else {
            Act::None
        };
        match act {
            Act::None => {}
            Act::Cancel => {
                // Sicherung nicht geöffnet: sie bleibt für den nächsten Start liegen
                if self.password_dlg.take().is_some_and(|d| matches!(d.kind, PwKind::Recover { .. })) {
                    self.recovery_file = None;
                }
                #[cfg(not(target_arch = "wasm32"))]
                self.leave_if_empty(ctx);
            }
            Act::Remove => {
                self.password_dlg = None;
                if self.exec("file.protect", json!({"remove": true})).is_some() {
                    self.status = "Kennwortschutz aufgehoben – wird beim Speichern wirksam".into();
                }
            }
            Act::Ok => self.password_ok(),
        }
    }

    fn password_ok(&mut self) {
        let Some(mut dlg) = self.password_dlg.take() else { return };
        let pw = std::mem::take(&mut dlg.pw);
        let res = match &dlg.kind {
            PwKind::Set => {
                if self.exec("file.protect", json!({"password": pw})).is_some() {
                    self.status = "Kennwort gesetzt – wird beim Speichern wirksam".into();
                }
                return;
            }
            PwKind::Open(path) => Session::open_with(path, Some(&pw)).map(|s| {
                let path = path.clone();
                self.opened(s, &path);
            }),
            PwKind::Recover { bytes, orig } => Session::from_bytes(bytes, Some(&pw)).map(|s| {
                let orig = orig.clone();
                self.restored(s, &orig);
            }),
        };
        if let Err(e) = res {
            // falsches Kennwort: Fenster bleibt offen und zeigt den Fehler
            dlg.error = Some(e);
            dlg.focus = true;
            dlg.pw2.clear();
            self.password_dlg = Some(dlg);
        }
    }
}
