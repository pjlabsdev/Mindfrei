//! Rechtschreibprüfung von macOS (NSSpellChecker).

use objc2::rc::autoreleasepool;
use objc2_app_kit::NSSpellChecker;
use objc2_foundation::{NSRange, NSString};
use std::sync::{Mutex, MutexGuard};

/// Das System nennt die Prüfung nicht threadsicher; die Steuerung von außen kann aus einem anderen
/// Thread kommen als die Oberfläche.
fn alone() -> MutexGuard<'static, ()> {
    static ONE: Mutex<()> = Mutex::new(());
    ONE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Sprachen, die das System prüfen kann, etwa `de` oder `en_GB`.
pub fn languages() -> Vec<String> {
    let _one = alone();
    autoreleasepool(|_| {
        let all = NSSpellChecker::sharedSpellChecker().availableLanguages();
        // Einträge ohne Sprachkürzel („Multilingual“) helfen bei der Auswahl nicht
        all.iter().map(|l| l.to_string()).filter(|l| l.split(['_', '-']).next().is_some_and(|b| (2..=3).contains(&b.len()) && b.chars().all(|c| c.is_ascii_lowercase()))).collect()
    })
}

pub fn check(lang: &str, word: &str) -> bool {
    let _one = alone();
    autoreleasepool(|_| {
        let (text, lang) = (NSString::from_str(word), NSString::from_str(lang));
        // SAFETY: Ohne Wortzähler (Nullzeiger) ist der Aufruf erlaubt.
        let wrong = unsafe { NSSpellChecker::sharedSpellChecker().checkSpellingOfString_startingAt_language_wrap_inSpellDocumentWithTag_wordCount(&text, 0, Some(&lang), false, 0, std::ptr::null_mut()) };
        wrong.length == 0
    })
}

pub fn suggest(lang: &str, word: &str) -> Vec<String> {
    let _one = alone();
    autoreleasepool(|_| {
        let (text, lang) = (NSString::from_str(word), NSString::from_str(lang));
        let all = NSRange::new(0, text.length());
        let found = NSSpellChecker::sharedSpellChecker().guessesForWordRange_inString_language_inSpellDocumentWithTag(all, &text, Some(&lang), 0);
        found.map(|f| f.iter().map(|s| s.to_string()).collect()).unwrap_or_default()
    })
}
