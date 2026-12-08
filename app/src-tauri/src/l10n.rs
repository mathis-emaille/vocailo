//! Language of backend text (errors, Markdown transcript, steps). Global: set when settings
//! load or save, read anywhere without a parameter.

use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Fr = 0,
    En = 1,
    Es = 2,
    De = 3,
}

impl Lang {
    pub fn parse(s: &str) -> Lang {
        match s.trim().get(..2).unwrap_or("").to_ascii_lowercase().as_str() {
            "fr" => Lang::Fr,
            "es" => Lang::Es,
            "de" => Lang::De,
            _ => Lang::En,
        }
    }

    /// `v` is `[fr, en, es, de]`.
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

pub fn me() -> &'static str {
    lang().pick(["Moi", "Me", "Yo", "Ich"])
}

pub fn user_name(name: &str) -> String {
    let n = name.trim();
    if n.is_empty() { me().into() } else { n.into() }
}

/// `tr!("fr", "en", "es", "de")`, formatted like `format!` with implicit captures.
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
