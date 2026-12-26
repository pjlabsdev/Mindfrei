//! Menü beim Rechtsklick auf das Symbol im Dock ([`DOCK`]). macOS fragt den Delegierten der App danach
//! (`applicationDockMenu:`). Der gehört winit und kennt die Frage nicht, deshalb bekommt seine Klasse die
//! Antwort hier nachgereicht.

use super::{mac::recent_menu, Item, DOCK};
use muda::{ContextMenu as _, Menu, MenuItem, PredefinedMenuItem};
use objc2::runtime::{AnyObject, Imp, Sel};
use objc2::{sel, MainThreadMarker};
use objc2_app_kit::NSApplication;

thread_local! {
    static MENU: std::cell::OnceCell<Option<Menu>> = const { std::cell::OnceCell::new() };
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

/// Legt das Menü einmal an (im ersten Bild, wenn AppKit läuft).
#[allow(unsafe_code)]
pub(super) fn install() {
    let Some(main) = MainThreadMarker::new() else { return };
    let app = NSApplication::sharedApplication(main);
    let Some(delegate) = app.delegate() else { return };
    if !MENU.with(|m| m.set(build()).is_ok()) {
        return;
    }
    let object: &AnyObject = (*delegate).as_ref();
    let class = std::ptr::from_ref(object.class()).cast_mut();
    // SAFETY: Die Funktion hat die Form von `applicationDockMenu:` (Menü zurück, dazu Empfänger, Name und App),
    // wie sie die Kennung „@@:@“ beschreibt. Kennt die Klasse die Methode schon, geschieht nichts.
    let added = unsafe {
        let answer = std::mem::transmute::<extern "C-unwind" fn(&AnyObject, Sel, *mut AnyObject) -> *mut AnyObject, Imp>(dock_menu);
        objc2::ffi::class_addMethod(class, sel!(applicationDockMenu:), answer, c"@@:@".as_ptr())
    };
    if added.as_bool() {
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
