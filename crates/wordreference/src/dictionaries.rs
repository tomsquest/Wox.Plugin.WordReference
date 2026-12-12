/// A bilingual WordReference dictionary, identified by its URL code: the source
/// then the target language, e.g. `enfr` for English → French.
///
/// Language codes are WordReference's own: `cz` is Czech and `gr` Greek.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dictionary(&'static str);

impl Dictionary {
    pub fn code(self) -> &'static str {
        self.0
    }

    pub fn find(code: &str) -> Option<Dictionary> {
        DICTIONARIES.iter().copied().find(|d| d.0 == code)
    }
}

/// Bilingual dictionaries listed on www.wordreference.com, sorted by English name:
/// source language, then target language.
/// Excluded: the monolingual definition dictionaries (enen, eses, itit, caca),
/// whose pages use another layout, and English-Icelandic (enis), served from a
/// host outside the plugin's network permission.
pub const DICTIONARIES: &[Dictionary] = &[
    Dictionary("aren"),
    Dictionary("zhen"),
    Dictionary("czen"),
    Dictionary("nlen"),
    Dictionary("enar"),
    Dictionary("enzh"),
    Dictionary("encz"),
    Dictionary("ennl"),
    Dictionary("enfr"),
    Dictionary("ende"),
    Dictionary("engr"),
    Dictionary("enit"),
    Dictionary("enja"),
    Dictionary("enko"),
    Dictionary("enpl"),
    Dictionary("enpt"),
    Dictionary("enro"),
    Dictionary("enru"),
    Dictionary("enes"),
    Dictionary("ensv"),
    Dictionary("entr"),
    Dictionary("fren"),
    Dictionary("fres"),
    Dictionary("deen"),
    Dictionary("dees"),
    Dictionary("gren"),
    Dictionary("iten"),
    Dictionary("ites"),
    Dictionary("jaen"),
    Dictionary("koen"),
    Dictionary("plen"),
    Dictionary("pten"),
    Dictionary("ptes"),
    Dictionary("roen"),
    Dictionary("ruen"),
    Dictionary("esen"),
    Dictionary("esfr"),
    Dictionary("esde"),
    Dictionary("esit"),
    Dictionary("espt"),
    Dictionary("sven"),
    Dictionary("tren"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_two_distinct_languages() {
        for d in DICTIONARIES {
            let code = d.code();
            assert_eq!(code.len(), 4, "{d:?}");
            assert_ne!(code[..2], code[2..], "{d:?}");
        }
    }

    #[test]
    fn find_by_code() {
        assert_eq!(Dictionary::find("enfr").map(Dictionary::code), Some("enfr"));
        assert_eq!(Dictionary::find("enis"), None);
    }
}
