//! Menü beim Rechtsklick auf das Symbol im Dock ([`DOCK`]) und die Frage nach ungespeicherten Änderungen, wenn das
//! System die App beendet. macOS fragt beides den Delegierten der App (`applicationDockMenu:`,
//! `applicationShouldTerminate:`). Der gehört winit und kennt die Fragen nicht, deshalb bekommt seine Klasse die
//! Antworten hier nachgereicht.

use super::{mac::recent_menu, Item, DOCK};
use muda::{ContextMenu as _, Menu, MenuItem, PredefinedMenuItem};
use objc2::runtime::{AnyObject, Imp, Sel};
use objc2::{sel, MainThreadMarker};
use objc2_app_kit::NSApplication;

thread_local! {
    static MENU: std::cell::OnceCell<Option<Menu>> = const { std::cell::OnceCell::new() };
    static CTX: std::cell::OnceCell<egui::Context> = const { std::cell::OnceCell::new() };
}

fn build() -> Option<Menu> {
    let menu = Menu::new();
    for (i, it) in DOCK.iter().enumerate() {
        match *it {
            Item::Recent => menu.append(&recent_menu("dock/recent/", ("more", "Weitere …"))),
            Item::Key(label, _) | Item::Run(label, ..) => menu.append(&MenuItem::with_id(format!("dock/{i}"), crate::i18n::tr(label), true, None)),
            Item::Sep | Item::System(_) => menu.append(&PredefinedMenuItem::separator()),
        }
        .ok()?;
    }
    Some(menu)
}

/// Antwort an macOS: Das Menü bleibt bestehen, solange die App läuft.
extern "C-unwind" fn dock_menu(_: &AnyObject, _: Sel, _: *mut AnyObject) -> *mut AnyObject {
    MENU.with(|m| m.get().and_then(|m| m.as_ref()).map_or(std::ptr::null_mut(), |m| m.ns_menu().cast()))
}

/// „Beenden“ im Dock, Abmelden, Ausschalten: 1 beendet die App gleich, 0 lässt sie erst nach dem Speichern fragen.
/// „Später“ gibt es auch, dann zeichnet winit aber keine Bilder mehr, also auch nicht die Frage.
extern "C-unwind" fn should_terminate(_: &AnyObject, _: Sel, _: *mut AnyObject) -> usize {
    let now = CTX.with(|c| c.get().is_none_or(crate::app::windows::system_quits));
    if !now {
        come_forward();
    }
    usize::from(now)
}

/// Reicht beides einmal nach (im ersten Bild, wenn AppKit läuft).
#[allow(unsafe_code)]
pub(super) fn install(ctx: &egui::Context) {
    let Some(main) = MainThreadMarker::new() else { return };
    let app = NSApplication::sharedApplication(main);
    let Some(delegate) = app.delegate() else { return };
    if !MENU.with(|m| m.set(build()).is_ok()) {
        return;
    }
    let _ = CTX.with(|c| c.set(ctx.clone()));
    let object: &AnyObject = (*delegate).as_ref();
    let class = std::ptr::from_ref(object.class()).cast_mut();
    // SAFETY: Die Funktion hat die Form von `applicationDockMenu:` (Menü zurück, dazu Empfänger, Name und App),
    // wie sie die Kennung „@@:@“ beschreibt. Kennt die Klasse die Methode schon, geschieht nichts.
    let added = unsafe {
        let answer = std::mem::transmute::<extern "C-unwind" fn(&AnyObject, Sel, *mut AnyObject) -> *mut AnyObject, Imp>(dock_menu);
        objc2::ffi::class_addMethod(class, sel!(applicationDockMenu:), answer, c"@@:@".as_ptr())
    };
    // SAFETY: ebenso für `applicationShouldTerminate:`, das eine Ganzzahl ohne Vorzeichen zurückgibt („Q@:@“)
    let asks = unsafe {
        let answer = std::mem::transmute::<extern "C-unwind" fn(&AnyObject, Sel, *mut AnyObject) -> usize, Imp>(should_terminate);
        objc2::ffi::class_addMethod(class, sel!(applicationShouldTerminate:), answer, c"Q@:@".as_ptr())
    };
    if added.as_bool() || asks.as_bool() {
        // AppKit merkt sich beim Eintragen, was der Delegierte kann
        app.setDelegate(Some(&delegate));
    }
}

/// Eine Auswahl im Dock holt die App nicht von selbst nach vorne.
pub(super) fn come_forward() {
    if let Some(main) = MainThreadMarker::new() {
        #[allow(deprecated)] // `activate` gibt es erst ab macOS 14
        NSApplication::sharedApplication(main).activateIgnoringOtherApps(true);
    }
}
