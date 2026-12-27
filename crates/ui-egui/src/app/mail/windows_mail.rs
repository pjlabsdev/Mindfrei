//! Windows: Simple MAPI, die Schnittstelle hinter „Senden an › E-Mail-Empfänger“. Das neue Outlook
//! kennt sie nicht; dann scheitert der Aufruf, und es gilt der Weg von Hand.

use super::TO;
use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt as _;
use std::path::Path;
use std::ptr::{null, null_mut};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};

#[repr(C)]
struct Recipient {
    reserved: u32,
    class: u32,
    name: *const u16,
    address: *const u16,
    id_size: u32,
    id: *const c_void,
}

#[repr(C)]
struct Attachment {
    reserved: u32,
    flags: u32,
    position: u32,
    path: *const u16,
    name: *const u16,
    kind: *const c_void,
}

#[repr(C)]
struct Message {
    reserved: u32,
    subject: *const u16,
    text: *const u16,
    class: *const u16,
    received: *const u16,
    conversation: *const u16,
    flags: u32,
    from: *const Recipient,
    to_count: u32,
    to: *const Recipient,
    file_count: u32,
    files: *const Attachment,
}

type SendMail = unsafe extern "system" fn(usize, usize, *const Message, u32, u32) -> u32;

const TO_LINE: u32 = 1;
const LOGON_UI: u32 = 1;
const DIALOG: u32 = 8;
const USER_ABORT: u32 = 1;

/// Zeigt die fertige Nachricht; `true` auch, wenn sie jemand ungesendet schließt.
#[allow(unsafe_code)]
pub(super) fn compose(subject: &str, body: &str, file: &Path) -> bool {
    let wide = |s: &std::ffi::OsStr| s.encode_wide().chain(Some(0)).collect::<Vec<u16>>();
    let (subject, body, path) = (wide(subject.as_ref()), wide(body.replace('\n', "\r\n").as_ref()), wide(file.as_os_str()));
    let (name, address, library) = (wide(TO.as_ref()), wide(format!("SMTP:{TO}").as_ref()), wide("mapi32.dll".as_ref()));
    let to = Recipient { reserved: 0, class: TO_LINE, name: name.as_ptr(), address: address.as_ptr(), id_size: 0, id: null() };
    let attached = Attachment { reserved: 0, flags: 0, position: u32::MAX, path: path.as_ptr(), name: null(), kind: null() };
    let message = Message { reserved: 0, subject: subject.as_ptr(), text: body.as_ptr(), class: null(), received: null(), conversation: null(), flags: 0, from: null(), to_count: 1, to: &to, file_count: 1, files: &attached };
    // SAFETY: Aufbau nach mapi.h; alle Texte enden mit 0 und leben wie die Strukturen bis nach dem Aufruf.
    unsafe {
        let mapi = LoadLibraryExW(library.as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if mapi.is_null() {
            return false;
        }
        let Some(f) = GetProcAddress(mapi, c"MAPISendMailW".as_ptr().cast()) else { return false };
        let send = std::mem::transmute::<unsafe extern "system" fn() -> isize, SendMail>(f);
        matches!(send(0, 0, &message, LOGON_UI | DIALOG, 0), 0 | USER_ABORT)
    }
}
