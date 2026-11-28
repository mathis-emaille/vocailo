//! Langue des textes produits par le backend (erreurs, transcription Markdown, étapes).
//!
//! La langue courante est globale : mise à jour au chargement et à l'enregistrement des réglages,
//! lue partout sans passer de paramètre. Traduire : `tr!("fr", "en", "es", "de")` renvoie un
//! `String` (les `{x}` capturent les variables locales), `lang().pick([..])` une valeur au choix.

use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Fr = 0,
    En = 1,
    Es = 2,
    De = 3,
}

impl Lang {
    /// Code des réglages ("fr", "en", "es", "de"). Vide ou inconnu : anglais.
    pub fn parse(s: &str) -> Lang {
        match s.trim().get(..2).unwrap_or("").to_ascii_lowercase().as_str() {
            "fr" => Lang::Fr,
            "es" => Lang::Es,
            "de" => Lang::De,
            _ => Lang::En,
        }
    }

    /// Choisit la variante de cette langue dans `[fr, en, es, de]`.
    pub fn pick<T: Copy>(self, v: [T; 4]) -> T {
        v[self as usize]
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(Lang::En as u8);

pub fn lang() -> Lang {
    match CURRENT.load(Ordering::Relaxed) {
        0 => Lang::Fr,
        2 => Lang::Es,
        3 => Lang::De,
        _ => Lang::En,
    }
}

pub fn set(l: Lang) {
    CURRENT.store(l as u8, Ordering::Relaxed);
}

/// Nom par défaut de l'utilisateur quand le réglage est vide.
pub fn me() -> &'static str {
    lang().pick(["Moi", "Me", "Yo", "Ich"])
}

/// Nom de l'utilisateur, ou « Moi » traduit si le réglage est vide.
pub fn user_name(name: &str) -> String {
    let n = name.trim();
    if n.is_empty() { me().into() } else { n.into() }
}

/// Texte traduit : `tr!("fr", "en", "es", "de")`. Formats `format!` avec captures implicites.
#[macro_export]
macro_rules! tr {
    ($fr:literal, $en:literal, $es:literal, $de:literal $(,)?) => {
        match $crate::l10n::lang() {
            $crate::l10n::Lang::Fr => format!($fr),
            $crate::l10n::Lang::En => format!($en),
            $crate::l10n::Lang::Es => format!($es),
            $crate::l10n::Lang::De => format!($de),
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_codes() {
        assert_eq!(Lang::parse("fr"), Lang::Fr);
        assert_eq!(Lang::parse("de-DE"), Lang::De);
        assert_eq!(Lang::parse(""), Lang::En);
        assert_eq!(Lang::parse("it"), Lang::En);
    }
}
