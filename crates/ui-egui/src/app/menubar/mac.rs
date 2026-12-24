//! Menüleiste über AppKit (muda). Kennungen der Einträge: „Menü/Nummer“.

use super::{Item, MENUS};
use muda::{accelerator::Accelerator, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem, Submenu};

thread_local! {
    static BAR: std::cell::OnceCell<Option<Menu>> = const { std::cell::OnceCell::new() };
    /// Untermenü der zuletzt geöffneten Mindmaps und die Dateien, die gerade darin stehen
    static RECENT: std::cell::RefCell<Option<(Submenu, Vec<String>)>> = const { std::cell::RefCell::new(None) };
}

/// Gewählte Einträge, die das nächste Bild abholt
static PICKED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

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
                Item::Recent => {
                    let list = Submenu::new(tr("Zuletzt geöffnete Mindmaps"), false);
                    let r = sub.append(&list);
                    RECENT.with(|c| *c.borrow_mut() = Some((list, Vec::new())));
                    r
                }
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
            // jede Auswahl weckt die App, sonst wirkt sie erst bei der nächsten Mausbewegung
            let wake = ctx.clone();
            MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
                picked().push(e.id().0.clone());
                wake.request_repaint();
            })));
            ctx.request_repaint();
        }
    });
}

/// Untermenü an die Liste angleichen; tut nichts, solange sie gleich bleibt.
pub fn sync_recent(files: &[String]) {
    RECENT.with(|c| {
        let mut c = c.borrow_mut();
        let Some((menu, shown)) = c.as_mut() else { return };
        if shown == files {
            return;
        }
        while menu.remove_at(0).is_some() {}
        for (i, name) in crate::app::recent::labels(files).iter().enumerate() {
            // „&“ kennzeichnet sonst einen Kurzbuchstaben
            let _ = menu.append(&MenuItem::with_id(format!("recent/{i}"), name.replace('&', "&&"), true, None));
        }
        if !files.is_empty() {
            let _ = menu.append(&PredefinedMenuItem::separator());
            let _ = menu.append(&MenuItem::with_id("recent/clear", crate::i18n::tr("Liste leeren"), true, None));
        }
        // ohne Hinweis: Das leere Untermenü geht auch in anderen Programmen nicht auf
        menu.set_enabled(!files.is_empty());
        *shown = files.to_vec();
    });
}

fn picked() -> std::sync::MutexGuard<'static, Vec<String>> {
    PICKED.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Gewählte Einträge seit dem letzten Bild.
pub fn poll() -> Vec<String> {
    std::mem::take(&mut *picked())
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
