/// A bilingual WordReference dictionary, identified by its URL code: the source
/// then the target language, e.g. `enfr` for English → French.
///
/// Language codes are WordReference's own: `cz` is Czech and `gr` Greek.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dictionary(pub &'static str);

impl Dictionary {
    pub fn code(self) -> &'static str {
        self.0
    }

    pub fn source(self) -> &'static str {
        &self.0[..2]
    }

    pub fn target(self) -> &'static str {
        &self.0[2..]
    }

    pub fn find(code: &str) -> Option<Dictionary> {
        DICTIONARIES.iter().copied().find(|d| d.0 == code)
    }
}

/// Bilingual dictionaries listed on www.wordreference.com, in the site's order.
/// Excluded: the monolingual definition dictionaries (enen, eses, itit, caca),
/// whose pages use another layout, and English-Icelandic (enis), served from a
/// host outside the plugin's network permission.
pub const DICTIONARIES: &[Dictionary] = &[
    Dictionary("enes"),
    Dictionary("esen"),
    Dictionary("esfr"),
    Dictionary("espt"),
    Dictionary("esit"),
    Dictionary("esde"),
    Dictionary("enfr"),
    Dictionary("fren"),
    Dictionary("fres"),
    Dictionary("enit"),
    Dictionary("iten"),
    Dictionary("ites"),
    Dictionary("ende"),
    Dictionary("deen"),
    Dictionary("dees"),
    Dictionary("ennl"),
    Dictionary("nlen"),
    Dictionary("ensv"),
    Dictionary("sven"),
    Dictionary("enru"),
    Dictionary("ruen"),
    Dictionary("enpt"),
    Dictionary("pten"),
    Dictionary("ptes"),
    Dictionary("enpl"),
    Dictionary("plen"),
    Dictionary("enro"),
    Dictionary("roen"),
    Dictionary("encz"),
    Dictionary("czen"),
    Dictionary("engr"),
    Dictionary("gren"),
    Dictionary("entr"),
    Dictionary("tren"),
    Dictionary("enzh"),
    Dictionary("zhen"),
    Dictionary("enja"),
    Dictionary("jaen"),
    Dictionary("enko"),
    Dictionary("koen"),
    Dictionary("enar"),
    Dictionary("aren"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_two_distinct_languages() {
        for d in DICTIONARIES {
            assert_eq!(d.code().len(), 4, "{d:?}");
            assert_ne!(d.source(), d.target(), "{d:?}");
        }
    }

    #[test]
    fn find_by_code() {
        assert_eq!(Dictionary::find("enfr").map(Dictionary::target), Some("fr"));
        assert_eq!(Dictionary::find("enis"), None);
    }
}
