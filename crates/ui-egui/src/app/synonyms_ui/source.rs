//! Wortschätze zum Herunterladen: die Dateien des LibreOffice-Projekts in einer festen Fassung.
//! Geprüft werden Größe und Prüfsumme.

use mindfrei_core::spell::synonyms;

const BASE: &str = "https://raw.githubusercontent.com/LibreOffice/dictionaries/libreoffice-26.2.0.1/";

pub(super) struct Source {
    pub(super) lang: &'static str,
    path: &'static str,
    size: u64,
    sha256: &'static str,
}

/// Deutsch: OpenThesaurus (LGPL); Englisch: WordNet (Lizenz von Princeton); Spanisch:
/// OpenThesaurus-es (LGPL 2.1); Französisch: LGPL 2.1; Portugiesisch: Onto.PT (CC BY 3.0).
const ALL: [Source; 5] = [
    Source { lang: "de_DE", path: "de/th_de_DE_v2.dat", size: 31_662_751, sha256: "cae18340c59738350b8abe7d7822edb76a8f26d177c3f7cdc68fb0187ca25693" },
    Source { lang: "en_US", path: "en/th_en_US_v2.dat", size: 18_553_257, sha256: "8a3e4637450b7277428da248f0a604b5c92942bc30507220c051181462340f39" },
    Source { lang: "es", path: "es/th_es_v2.dat", size: 2_876_858, sha256: "ee0b7ad7dfede636aa5d5509cbbcbab59bef4cb8cbdff01f9528b15bd139b889" },
    Source { lang: "fr", path: "fr_FR/thes_fr.dat", size: 4_668_643, sha256: "a28216ddcf499f377979ec1d876472a53527a6450744cd1219b4d04a3c854318" },
    Source { lang: "pt_PT", path: "pt_PT/th_pt_PT.dat", size: 3_052_378, sha256: "daa89fee61347f401f005f3efd17fa8878eeeabd903ff4e684ab4bc1a53df2fd" },
];

pub(super) fn for_lang(lang: &str) -> Option<&'static Source> {
    let base = |l: &str| l.split(['_', '-', '.']).next().unwrap_or("").to_lowercase();
    ALL.iter().find(|s| base(s.lang) == base(lang))
}

impl Source {
    pub(super) fn megabytes(&self) -> u64 {
        self.size.div_ceil(1_000_000)
    }

    /// Lädt die Datei in den eigenen Ordner.
    pub(super) fn fetch(&self) -> Result<(), String> {
        let dir = synonyms::own_dir().ok_or("Es gibt keinen Ordner für eigene Daten")?;
        let bytes = crate::update::fetch_known(&format!("{BASE}{}", self.path), self.size, self.sha256)?;
        std::fs::create_dir_all(&dir).map_err(|e| mindfrei_core::disk::failed(&dir, &e))?;
        let file = dir.join(format!("th_{}.dat", self.lang));
        mindfrei_core::disk::replace(&file, &bytes).map_err(|e| mindfrei_core::disk::failed(&file, &e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_of_the_app_has_a_source() {
        for l in ["de_AT", "en-GB", "es", "fr_CA", "pt_BR.UTF-8"] {
            let s = for_lang(l).unwrap();
            assert!(s.sha256.len() == 64 && s.megabytes() > 2);
        }
        assert!(for_lang("ja").is_none() && for_lang("").is_none());
    }
}
