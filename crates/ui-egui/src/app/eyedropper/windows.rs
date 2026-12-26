//! Pipette unter Windows: Ein fast durchsichtiges Fenster über allen Bildschirmen zeigt das
//! Fadenkreuz und fängt den Klick ab; danach wird der Bildpunkt darunter gelesen.

use super::Picked;
use std::cell::Cell;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::DwmFlush;
use windows_sys::Win32::Graphics::Gdi::{ClientToScreen, GetDC, GetPixel, ReleaseDC, CLR_INVALID};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const CLASS: windows_sys::core::PCWSTR = windows_sys::w!("MindfreiPipette");
const FAILED: &str = "Der Bildschirm lässt sich nicht lesen";

thread_local! {
    static SPOT: Cell<Option<POINT>> = const { Cell::new(None) };
}

unsafe extern "system" fn handle(win: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_LBUTTONUP => {
            let mut at = POINT { x: i32::from(l as i16), y: i32::from((l >> 16) as i16) };
            // SAFETY: Das Fenster lebt, solange es Nachrichten bekommt
            unsafe { ClientToScreen(win, &mut at) };
            SPOT.set(Some(at));
            // SAFETY: beendet nur die Schleife dieses Threads
            unsafe { PostQuitMessage(0) };
        }
        WM_RBUTTONUP | WM_CLOSE => unsafe { PostQuitMessage(0) },
        WM_KEYDOWN if w == usize::from(VK_ESCAPE) => unsafe { PostQuitMessage(0) },
        _ => return unsafe { DefWindowProcW(win, msg, w, l) },
    }
    0
}

pub(super) fn pick() -> Picked {
    SPOT.set(None);
    // SAFETY: Aufrufe mit gültigen Zeigern; Fenster und Schleife gehören diesem Thread
    unsafe {
        let class = WNDCLASSW { lpfnWndProc: Some(handle), hCursor: LoadCursorW(null_mut(), IDC_CROSS), lpszClassName: CLASS, ..std::mem::zeroed() };
        // beim zweiten Mal gibt es die Klasse schon
        RegisterClassW(&class);
        let [x, y, w, h] = [SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN].map(|m| GetSystemMetrics(m));
        let win = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW, CLASS, null(), WS_POPUP, x, y, w, h, null_mut(), null_mut(), null_mut(), null());
        if win.is_null() {
            return Err(FAILED.into());
        }
        SetLayeredWindowAttributes(win, 0, 1, LWA_ALPHA);
        ShowWindow(win, SW_SHOW);
        SetForegroundWindow(win);
        let mut msg = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            DispatchMessageW(&msg);
        }
        DestroyWindow(win);
        // erst lesen, wenn der Bildschirm ohne das Fenster gezeichnet ist
        DwmFlush();
        DwmFlush();
        SPOT.take().map(read).transpose()
    }
}

fn read(at: POINT) -> Result<[u8; 3], String> {
    // SAFETY: Der Gerätekontext wird hier geholt und wieder freigegeben
    let c = unsafe {
        let dc = GetDC(null_mut());
        let c = GetPixel(dc, at.x, at.y);
        ReleaseDC(null_mut(), dc);
        c
    };
    if c == CLR_INVALID {
        return Err(FAILED.into());
    }
    let [r, g, b, _] = c.to_le_bytes();
    Ok([r, g, b])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_picks_and_a_right_click_cancels() {
        let send = |msg: u32| {
            let t = std::thread::spawn(pick);
            // SAFETY: Das Fenster wird nur gesucht; die Nachricht ist harmlos
            unsafe {
                for _ in 0..200 {
                    let win = FindWindowW(CLASS, null());
                    if !win.is_null() {
                        PostMessageW(win, msg, 0, (40 << 16) | 30);
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(25));
                }
            }
            t.join().unwrap()
        };
        assert_eq!(send(WM_RBUTTONUP), Ok(None));
        // auf Rechnern ohne Bildschirm lässt sich nichts lesen
        let r = send(WM_LBUTTONUP);
        assert!(matches!(r, Ok(Some(_))) || r == Err(FAILED.into()), "{r:?}");
    }
}
