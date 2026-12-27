//! Mac: „Mail“ nimmt Nachricht und Anhang über den Teilen-Dienst des Systems, Thunderbird über die
//! Befehlszeile. Andere Programme öffnen über den Dienst zwar eine Nachricht, lassen den Anhang aber
//! still weg; für sie gilt der Weg von Hand.

use super::{file_url, TO};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{NSSharingService, NSSharingServiceNameComposeEmail, NSWorkspace};
use objc2_foundation::{NSArray, NSBundle, NSString, NSURL};
use std::path::Path;

pub(super) fn compose(subject: &str, body: &str, file: &Path) -> bool {
    let Some(app) = NSURL::URLWithString(&NSString::from_str("mailto:")).and_then(|u| NSWorkspace::sharedWorkspace().URLForApplicationToOpenURL(&u)) else { return false };
    let id = NSBundle::bundleWithURL(&app).and_then(|b| b.bundleIdentifier()).map(|i| i.to_string().to_lowercase()).unwrap_or_default();
    match id.as_str() {
        "com.apple.mail" => share(subject, body, file),
        i if i.contains("thunderbird") => app.path().is_some_and(|p| thunderbird(&p.to_string(), subject, body, file)),
        _ => false,
    }
}

#[allow(unsafe_code)]
fn share(subject: &str, body: &str, file: &Path) -> bool {
    // SAFETY: eine Konstante von AppKit
    let Some(service) = NSSharingService::sharingServiceNamed(unsafe { NSSharingServiceNameComposeEmail }) else { return false };
    let text: Retained<AnyObject> = NSString::from_str(body).into();
    let zip: Retained<AnyObject> = NSURL::fileURLWithPath(&NSString::from_str(&file.to_string_lossy())).into();
    let items = NSArray::from_retained_slice(&[text, zip]);
    // SAFETY: Text und Dateiadresse sind Inhalte, die der Dienst annimmt; aufgerufen wird im Hauptthread.
    unsafe {
        if !service.canPerformWithItems(Some(&items)) {
            return false;
        }
        service.setRecipients(Some(&NSArray::from_retained_slice(&[NSString::from_str(TO)])));
        service.setSubject(Some(&NSString::from_str(subject)));
        service.performWithItems(&items);
    }
    true
}

fn thunderbird(app: &str, subject: &str, body: &str, file: &Path) -> bool {
    // Hochkommas begrenzen die Angaben
    let plain = |s: &str| s.replace('\'', "’");
    let what = format!("to='{TO}',subject='{}',body='{}',attachment='{}'", plain(subject), plain(body), file_url(file));
    std::process::Command::new(Path::new(app).join("Contents/MacOS/thunderbird")).arg("-compose").arg(what).spawn().is_ok()
}
