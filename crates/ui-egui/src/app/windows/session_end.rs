//! Abmelden und Herunterfahren unter Windows: Windows fragt jedes Fenster, ob es enden darf (`WM_QUERYENDSESSION`).
//! winit beantwortet das nicht, und dann endet Mindfrei ohne Rückfrage. Hier sagt das erste Fenster Nein, solange
//! etwas ungespeichert ist, und Mindfrei fragt danach. Windows zeigt dazu den Grund an, wie bei Word.

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::cell::{Cell, OnceCell};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::Shutdown::{ShutdownBlockReasonCreate, ShutdownBlockReasonDestroy};
use windows_sys::Win32::UI::WindowsAndMessaging::{CallWindowProcW, DefWindowProcW, SetWindowLongPtrW, GWLP_WNDPROC, WM_ENDSESSION, WM_QUERYENDSESSION};

thread_local! {
    static CTX: OnceCell<egui::Context> = const { OnceCell::new() };
    /// was vorher die Nachrichten des Fensters bekam
    static BEFORE: Cell<isize> = const { Cell::new(0) };
}

/// Hört beim ersten Fenster mit. Es besteht, solange Mindfrei läuft, auch versteckt.
pub(super) fn listen(cc: &eframe::CreationContext<'_>) {
    if let Ok(RawWindowHandle::Win32(h)) = cc.window_handle().map(|h| h.as_raw()) {
        let _ = CTX.with(|c| c.set(cc.egui_ctx.clone()));
        attach(h.hwnd.get() as HWND);
    }
}

#[allow(unsafe_code)]
fn attach(window: HWND) {
    // SAFETY: Das Fenster gehört diesem Thread; `answer` hat die verlangte Form und reicht alles andere weiter
    BEFORE.set(unsafe { SetWindowLongPtrW(window, GWLP_WNDPROC, answer as *const () as isize) });
}

#[allow(unsafe_code)]
unsafe extern "system" fn answer(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        WM_QUERYENDSESSION if !CTX.with(|c| c.get().is_none_or(super::system_quits)) => {
            let why: Vec<u16> = crate::i18n::tr("Ungespeicherte Änderungen").encode_utf16().chain([0]).collect();
            // SAFETY: eigenes Fenster, der Text endet mit 0 und wird kopiert
            unsafe { ShutdownBlockReasonCreate(window, why.as_ptr()) };
            return 0;
        }
        // doch nicht abgemeldet
        WM_ENDSESSION if w == 0 => {
            // SAFETY: eigenes Fenster
            unsafe { ShutdownBlockReasonDestroy(window) };
        }
        _ => {}
    }
    match BEFORE.get() {
        // SAFETY: Aufruf mit den Werten, die Windows gerade übergeben hat
        0 => unsafe { DefWindowProcW(window, message, w, l) },
        // SAFETY: `before` kommt von SetWindowLongPtrW und ist eine Fensterprozedur oder ein Griff, den CallWindowProcW kennt
        before => unsafe { CallWindowProcW(std::mem::transmute::<isize, windows_sys::Win32::UI::WindowsAndMessaging::WNDPROC>(before), window, message, w, l) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::windows::tests::{dirty, Sim};
    use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, SendMessageW, WS_OVERLAPPED};

    #[test]
    #[allow(unsafe_code)]
    fn windows_waits_while_something_is_unsaved() {
        let sim = Sim::new();
        let none = std::ptr::null_mut();
        // SAFETY: ein eigenes, nie gezeigtes Fenster in diesem Thread
        let window = unsafe { CreateWindowExW(0, windows_sys::w!("STATIC"), windows_sys::w!("Probe"), WS_OVERLAPPED, 0, 0, 10, 10, none, none, none, std::ptr::null()) };
        assert!(!window.is_null());
        let _ = CTX.with(|c| c.set(sim.ctx.clone()));
        attach(window);
        // SAFETY: Fenster dieses Threads
        let may_end = || unsafe { SendMessageW(window, WM_QUERYENDSESSION, 0, 0) } != 0;
        assert!(may_end(), "nichts zu speichern");
        dirty(0);
        assert!(!may_end(), "erst fragen");
        // SAFETY: Fenster dieses Threads
        unsafe {
            SendMessageW(window, WM_ENDSESSION, 0, 0);
            DestroyWindow(window);
        }
    }
}
