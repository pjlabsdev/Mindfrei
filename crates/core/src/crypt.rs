//! Kennwortschutz für Mindmap-Dateien.
//!
//! Aufbau einer geschützten Datei: Kennung [`MAGIC`], 16 Byte Salz, 24 Byte Nonce, dann die
//! mit XChaCha20-Poly1305 verschlüsselte .mm-Datei. Der Schlüssel entsteht mit Argon2id aus dem
//! Kennwort (19 MiB, 2 Durchgänge – Empfehlung für interaktive Anmeldungen). Ohne Kennwort ist
//! nichts lesbar; ein falsches Kennwort oder eine veränderte Datei fällt beim Entschlüsseln auf.

use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};

/// Kennung am Dateianfang (kein gültiges XML, damit andere Programme die Datei nicht halb lesen).
pub const MAGIC: &[u8] = b"MINDFREI-GESCHUETZT\x00\x01";
const SALT: usize = 16;
const NONCE: usize = 24;

/// Fehlertext, wenn eine geschützte Datei ohne Kennwort geöffnet wird (die Oberfläche fragt dann).
pub const NEEDS_PASSWORD: &str = "Diese Datei ist mit einem Kennwort geschützt";
/// Fehlertext bei falschem Kennwort.
pub const WRONG_PASSWORD: &str = "Das Kennwort ist falsch oder die Datei ist beschädigt";

pub fn is_encrypted(data: &[u8]) -> bool {
    data.starts_with(MAGIC)
}

fn key(password: &str, salt: &[u8]) -> Result<[u8; 32], String> {
    let params = argon2::Params::new(19 * 1024, 2, 1, Some(32)).map_err(|e| e.to_string())?;
    let a = argon2::Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, params);
    let mut k = [0u8; 32];
    a.hash_password_into(password.as_bytes(), salt, &mut k).map_err(|e| e.to_string())?;
    Ok(k)
}

/// Verschlüsselt `plain` mit dem Kennwort; jedes Mal mit frischem Salz und frischer Nonce.
pub fn encrypt(plain: &[u8], password: &str) -> Result<Vec<u8>, String> {
    if password.is_empty() {
        return Err("Das Kennwort darf nicht leer sein".into());
    }
    let mut salt = [0u8; SALT];
    let mut nonce = [0u8; NONCE];
    getrandom::getrandom(&mut salt).map_err(|e| e.to_string())?;
    getrandom::getrandom(&mut nonce).map_err(|e| e.to_string())?;
    let cipher = XChaCha20Poly1305::new(&key(password, &salt)?.into());
    let ct = cipher.encrypt(XNonce::from_slice(&nonce), plain).map_err(|_| "Verschlüsseln fehlgeschlagen".to_string())?;
    let mut out = Vec::with_capacity(MAGIC.len() + SALT + NONCE + ct.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&salt);
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ct);
    Ok(out)
}

/// Entschlüsselt eine mit [`encrypt`] geschützte Datei.
pub fn decrypt(data: &[u8], password: &str) -> Result<Vec<u8>, String> {
    let rest = data.strip_prefix(MAGIC).ok_or("keine geschützte Mindfrei-Datei")?;
    if rest.len() < SALT + NONCE + 16 {
        return Err(WRONG_PASSWORD.into());
    }
    let (salt, rest) = rest.split_at(SALT);
    let (nonce, ct) = rest.split_at(NONCE);
    let cipher = XChaCha20Poly1305::new(&key(password, salt)?.into());
    cipher.decrypt(XNonce::from_slice(nonce), ct).map_err(|_| WRONG_PASSWORD.to_string())
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}

/// Prüfwert eines Kennworts: Salz und Argon2id-Schlüssel. Das Kennwort selbst steht nirgends.
pub fn seal(password: &str) -> Result<String, String> {
    if password.is_empty() {
        return Err("Das Kennwort darf nicht leer sein".into());
    }
    let mut salt = [0u8; SALT];
    getrandom::getrandom(&mut salt).map_err(|e| e.to_string())?;
    Ok(format!("{}${}", hex(&salt), hex(&key(password, &salt)?)))
}

/// Gehört das Kennwort zu dem Prüfwert aus [`seal`]?
pub fn fits(password: &str, sealed: &str) -> bool {
    let Some((salt, want)) = sealed.split_once('$') else { return false };
    let bytes: Option<Vec<u8>> = (0..salt.len()).step_by(2).map(|i| salt.get(i..i + 2).and_then(|h| u8::from_str_radix(h, 16).ok())).collect();
    bytes.filter(|b| b.len() == SALT).and_then(|b| key(password, &b).ok()).is_some_and(|k| hex(&k) == want)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_wrong_password() {
        let c = encrypt("<map>geheim</map>".as_bytes(), "richtig").unwrap();
        assert!(is_encrypted(&c));
        assert!(!c.windows(6).any(|w| w == b"geheim"), "Klartext steht in der Datei");
        assert_eq!(decrypt(&c, "richtig").unwrap(), b"<map>geheim</map>");
        assert_eq!(decrypt(&c, "falsch").unwrap_err(), WRONG_PASSWORD);
        // jede Speicherung anders (Salz und Nonce frisch)
        assert_ne!(c, encrypt("<map>geheim</map>".as_bytes(), "richtig").unwrap());
        // ein verändertes Byte fällt auf
        let mut bad = c.clone();
        let last = bad.len() - 1;
        bad[last] ^= 1;
        assert!(decrypt(&bad, "richtig").is_err());
        assert!(decrypt(&c[..MAGIC.len() + 10], "richtig").is_err());
        assert!(encrypt(b"x", "").is_err());
    }

    #[test]
    fn a_sealed_password_only_says_whether_it_fits() {
        let v = seal("auf").unwrap();
        assert!(fits("auf", &v) && !fits("zu", &v) && !v.contains("auf"));
        assert!(!fits("auf", "") && !fits("auf", "xyz$00") && !fits("", &v) && seal("").is_err());
    }
}
