//! Menüleiste über AppKit (muda). Kennungen der Einträge: „Menü/Nummer“.

use super::{Item, MENUS};
use muda::{accelerator::Accelerator, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem, Submenu};

thread_local! {
    static BAR: std::cell::OnceCell<Option<Menu>> = const { std::cell::OnceCell::new() };
}

fn build() -> Option<Menu> {
    let tr = crate::i18n::tr;
    let bar = Menu::new();
    for (m, (title, items)) in MENUS.iter().enumerate() {
        let sub = Submenu::new(tr(title), true);
        for (i, it) in items.iter().enumerate() {
            let id = MenuId::new(format!("{m}/{i}"));
            let r = match *it {
                Item::Key(label, accel) | Item::Run(label, _, Some(accel)) => sub.append(&MenuItem::with_id(id, tr(label), true, accel.parse::<Accelerator>().ok())),
                Item::Run(label, _, None) => sub.append(&MenuItem::with_id(id, tr(label), true, None)),
                Item::Sep => sub.append(&PredefinedMenuItem::separator()),
                Item::System(kind) => {
                    let p = match kind {
                        "services" => PredefinedMenuItem::services(None),
                        "hide" => PredefinedMenuItem::hide(None),
                        "hideOthers" => PredefinedMenuItem::hide_others(None),
                        "showAll" => PredefinedMenuItem::show_all(None),
                        "minimize" => PredefinedMenuItem::minimize(None),
                        "zoom" => PredefinedMenuItem::maximize(None),
                        "fullscreen" => PredefinedMenuItem::fullscreen(None),
                        _ => PredefinedMenuItem::bring_all_to_front(None),
                    };
                    sub.append(&p)
                }
            };
            r.ok()?;
        }
        bar.append(&sub).ok()?;
    }
    bar.init_for_nsapp();
    Some(bar)
}

/// Legt die Leiste einmal an (im ersten Bild, wenn AppKit läuft).
pub fn install(ctx: &egui::Context) {
    BAR.with(|b| {
        if b.get().is_none() {
            let _ = b.set(build());
            ctx.request_repaint();
        }
    });
}

/// Gewählte Einträge seit dem letzten Bild.
pub fn poll() -> Vec<String> {
    let mut out = Vec::new();
    while let Ok(e) = MenuEvent::receiver().try_recv() {
        out.push(e.id().0.clone());
    }
    out
}

/// Text in der Zwischenablage (für „Einsetzen“ aus dem Menü).
#[allow(unsafe_code)]
pub fn pasteboard_text() -> Option<String> {
    use objc2_app_kit::{NSPasteboard, NSPasteboardTypeString};
    let pb = NSPasteboard::generalPasteboard();
    // SAFETY: NSPasteboardTypeString ist eine Konstante von AppKit
    let t = pb.stringForType(unsafe { NSPasteboardTypeString })?;
    Some(t.to_string())
}
