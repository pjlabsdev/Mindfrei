//! Prüfung der heruntergeladenen Pakete.
//!
//! Zwei Quellen nennen die SHA-256-Prüfsumme: GitHub selbst zu jeder Datei (`digest`) und die Liste
//! `SHA256SUMS.txt` im Release. Mindestens eine muss vorhanden sein, und jede vorhandene muss stimmen.
//! Das schützt vor beschädigten und unterwegs ausgetauschten Paketen, nicht vor einem Angreifer, der
//! selbst Releases anlegen kann.

use super::*;

/// Liste der Prüfsummen im Release, Zeilen wie von `sha256sum`.
pub const SUMS_FILE: &str = "SHA256SUMS.txt";

pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// Prüfsumme in Kleinbuchstaben, wenn der Text eine ist.
fn as_sum(s: &str) -> Option<String> {
    let s = s.trim();
    (s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())).then(|| s.to_ascii_lowercase())
}

/// Prüfsumme einer Datei aus der Liste („<summe>  <name>“, vor dem Namen darf ein `*` stehen).
pub fn sum_in_list(list: &str, name: &str) -> Option<String> {
    list.lines().find_map(|l| {
        let (sum, file) = l.trim().split_once(char::is_whitespace)?;
        (file.trim().trim_start_matches('*') == name).then(|| as_sum(sum)).flatten()
    })
}

/// Alle bekannten Prüfsummen eines Pakets; Fehler, wenn es keine gibt.
pub fn expected_sums(a: &Asset, list: Option<&str>) -> Result<Vec<String>, String> {
    let github = a.digest.as_deref().and_then(|d| d.strip_prefix("sha256:")).and_then(as_sum);
    let listed = list.and_then(|l| sum_in_list(l, &a.name));
    let sums: Vec<String> = github.into_iter().chain(listed).collect();
    if sums.is_empty() {
        return Err("Zu diesem Paket gibt es keine Prüfsumme. Es wurde nichts installiert.".into());
    }
    Ok(sums)
}

pub fn check_sum(bytes: &[u8], want: &[String]) -> Result<(), String> {
    let got = sha256_hex(bytes);
    if want.is_empty() || want.iter().any(|w| *w != got) {
        return Err("Die Prüfsumme des Pakets stimmt nicht. Es wurde nichts installiert.".into());
    }
    Ok(())
}

/// Passt der Anfang der Datei zur Endung?
pub fn check_kind(name: &str, bytes: &[u8]) -> Result<(), String> {
    let magic: &[u8] = match name.rsplit('.').next() {
        Some("msi") => &[0xD0, 0xCF, 0x11, 0xE0],
        Some("AppImage") => b"\x7fELF",
        _ => b"PK",
    };
    if bytes.starts_with(magic) { Ok(()) } else { Err("Der Download ist kein gültiges Paket.".into()) }
}
