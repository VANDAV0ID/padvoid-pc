//! Languages. The program is written in English, and every text on screen passes [`tr`], which looks
//! it up in a table. A text without a translation stays English.
//!
//! The tables are in `assets/lang`, one line for each text: English, a tab and the translation.
//! `{}` stands for any number or name, and both sides need the same number of them.

use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::OnceLock;

/// English is the default, whatever the system speaks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Lang {
    #[default]
    English,
    Norwegian,
    Spanish,
    Portuguese,
    French,
    German,
    Italian,
    Polish,
    Turkish,
    Russian,
    Hindi,
    Chinese,
    Japanese,
    Korean,
}

struct Pattern {
    /// The fixed parts around the places for numbers and names.
    parts: Vec<&'static str>,
    to: &'static str,
}

#[derive(Default)]
struct Table {
    exact: HashMap<&'static str, &'static str>,
    patterns: Vec<Pattern>,
}

impl Lang {
    /// With the name in the language itself and in English.
    pub const ALL: [(Self, &'static str, &'static str); 14] = [
        (Self::English, "English", "English"),
        (Self::Norwegian, "Norsk", "Norwegian"),
        (Self::Spanish, "Español", "Spanish"),
        (Self::Portuguese, "Português (Brasil)", "Portuguese (Brazil)"),
        (Self::French, "Français", "French"),
        (Self::German, "Deutsch", "German"),
        (Self::Italian, "Italiano", "Italian"),
        (Self::Polish, "Polski", "Polish"),
        (Self::Turkish, "Türkçe", "Turkish"),
        (Self::Russian, "Русский", "Russian"),
        (Self::Hindi, "हिन्दी", "Hindi"),
        (Self::Chinese, "简体中文", "Chinese (simplified)"),
        (Self::Japanese, "日本語", "Japanese"),
        (Self::Korean, "한국어", "Korean"),
    ];

    /// Files with letters that the usual font does not have, best first: normal and bold.
    /// The first one that exists is used.
    fn files(self) -> &'static [[&'static str; 2]] {
        const NOTO: [&str; 2] = ["/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", "/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc"];
        const NOTO_ARCH: [&str; 2] = ["/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc", "/usr/share/fonts/noto-cjk/NotoSansCJK-Bold.ttc"];
        const NOTO_FEDORA: [&str; 2] = ["/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc", "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Bold.ttc"];
        match self {
            Self::Chinese => &[["msyh.ttc", "msyhbd.ttc"], ["simsun.ttc"; 2], NOTO, NOTO_ARCH, NOTO_FEDORA],
            Self::Japanese => &[["YuGothM.ttc", "YuGothB.ttc"], ["msyh.ttc", "msyhbd.ttc"], NOTO, NOTO_ARCH, NOTO_FEDORA],
            Self::Korean => &[["malgun.ttf", "malgunbd.ttf"], NOTO, NOTO_ARCH, NOTO_FEDORA],
            Self::Hindi => &[
                ["Nirmala.ttc"; 2],
                ["Nirmala.ttf", "NirmalaB.ttf"],
                ["/usr/share/fonts/truetype/noto/NotoSansDevanagari-Regular.ttf", "/usr/share/fonts/truetype/noto/NotoSansDevanagari-Bold.ttf"],
                ["/usr/share/fonts/noto/NotoSansDevanagari-Regular.ttf", "/usr/share/fonts/noto/NotoSansDevanagari-Bold.ttf"],
            ],
            _ => &[],
        }
    }

    /// The files on this computer, or nothing if the usual font has all letters.
    pub fn fonts(self) -> Option<[PathBuf; 2]> {
        let root = PathBuf::from(std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into())).join("Fonts");
        // A full path replaces the folder of Windows.
        self.files().iter().map(|f| f.map(|name| root.join(name))).find(|f| f.iter().all(|p| p.is_file()))
    }

    /// False if this computer has no font for the language.
    pub fn readable(self) -> bool {
        self.files().is_empty() || self.fonts().is_some()
    }

    fn file(self) -> &'static str {
        match self {
            Self::English => "",
            Self::Norwegian => include_str!("../assets/lang/no.tsv"),
            Self::Spanish => include_str!("../assets/lang/es.tsv"),
            Self::Portuguese => include_str!("../assets/lang/pt.tsv"),
            Self::French => include_str!("../assets/lang/fr.tsv"),
            Self::German => include_str!("../assets/lang/de.tsv"),
            Self::Italian => include_str!("../assets/lang/it.tsv"),
            Self::Polish => include_str!("../assets/lang/pl.tsv"),
            Self::Turkish => include_str!("../assets/lang/tr.tsv"),
            Self::Russian => include_str!("../assets/lang/ru.tsv"),
            Self::Hindi => include_str!("../assets/lang/hi.tsv"),
            Self::Chinese => include_str!("../assets/lang/zh.tsv"),
            Self::Japanese => include_str!("../assets/lang/ja.tsv"),
            Self::Korean => include_str!("../assets/lang/ko.tsv"),
        }
    }

    fn table(self) -> &'static Table {
        static ALL: [OnceLock<Table>; Lang::ALL.len()] = [const { OnceLock::new() }; Lang::ALL.len()];
        ALL[self as usize].get_or_init(|| {
            let mut t = Table::default();
            for (from, to) in lines(self.file()) {
                if from.contains("{}") {
                    t.patterns.push(Pattern { parts: from.split("{}").collect(), to });
                } else {
                    t.exact.insert(from, to);
                }
            }
            // The text with the most fixed letters fits best.
            t.patterns.sort_by_key(|p| std::cmp::Reverse(p.parts.iter().map(|s| s.len()).sum::<usize>()));
            t
        })
    }
}

/// The lines of a table. Notes begin with `#`.
pub fn lines(file: &'static str) -> impl Iterator<Item = (&'static str, &'static str)> {
    file.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once('\t')).filter(|l| !l.1.is_empty())
}

impl Pattern {
    /// A form with very few fixed letters, such as "{} to {}", would also fit whole sentences.
    /// It only takes numbers and texts that have a translation of their own.
    fn is_short(&self) -> bool {
        self.parts.iter().map(|p| p.len()).sum::<usize>() < 9 && !self.parts.iter().any(|p| p.contains(':'))
    }

    /// What stands in the places, if the text has this form.
    fn fits<'a>(&self, text: &'a str) -> Option<Vec<&'a str>> {
        let (first, last) = (self.parts[0], self.parts[self.parts.len() - 1]);
        let mut rest = text.strip_prefix(first)?.strip_suffix(last)?;
        let mut found = Vec::new();
        for part in &self.parts[1..self.parts.len() - 1] {
            let (value, after) = rest.split_once(part)?;
            found.push(value);
            rest = after;
        }
        found.push(rest);
        found.iter().all(|v| !v.is_empty()).then_some(found)
    }
}

thread_local! {
    static CURRENT: Cell<Lang> = const { Cell::new(Lang::English) };
    /// Texts with numbers or names that were already looked up.
    static SEEN: RefCell<HashMap<String, String>> = RefCell::default();
    /// Every text that was asked for, for the tests.
    pub static ASKED: RefCell<Option<std::collections::BTreeSet<String>>> = const { RefCell::new(None) };
}

/// Only the thread that draws needs it.
pub fn set(lang: Lang) {
    if CURRENT.replace(lang) != lang {
        SEEN.with_borrow_mut(HashMap::clear);
    }
}

pub fn current() -> Lang {
    CURRENT.get()
}

const DOT: &str = "  •  ";

/// The text in the chosen language.
pub fn tr(text: impl AsRef<str>) -> String {
    let text = text.as_ref();
    if cfg!(test) {
        ASKED.with_borrow_mut(|all| all.as_mut().map(|a| a.insert(text.to_owned())));
    }
    let lang = current();
    // Numbers with a unit are the same everywhere.
    if lang == Lang::English || !text.contains(char::is_alphabetic) {
        return text.to_owned();
    }
    let t = lang.table();
    if let Some(to) = t.exact.get(text) {
        return (*to).to_owned();
    }
    if let Some(to) = SEEN.with_borrow(|s| s.get(text).cloned()) {
        return to;
    }
    // Lines and parts with a dot between them are separate texts.
    let to = match ["\n", DOT].into_iter().find(|d| text.contains(d)) {
        Some(d) => text.split(d).map(tr).collect::<Vec<_>>().join(d),
        None => pattern(t, text).unwrap_or_else(|| text.to_owned()),
    };
    SEEN.with_borrow_mut(|s| {
        // Counters make new texts all the time.
        if s.len() > 3000 {
            s.clear();
        }
        s.insert(text.to_owned(), to.clone());
    });
    to
}

fn pattern(t: &Table, text: &str) -> Option<String> {
    // Numbers, a single letter such as the name of a key, and texts of their own.
    let known = |v: &&str| v.starts_with(|c: char| c.is_ascii_digit() || "+-−–".contains(c)) || v.chars().count() == 1 || t.exact.contains_key(*v);
    let (p, values) = t.patterns.iter().find_map(|p| Some((p, p.fits(text).filter(|v| !p.is_short() || v.iter().all(known))?)))?;
    let mut out = String::with_capacity(text.len() + 16);
    let mut values = values.into_iter();
    for (i, part) in p.to.split("{}").enumerate() {
        if i > 0 {
            let v = values.next().unwrap_or_default();
            // A value can be such a text itself, as in "Port 3 on the PC".
            match t.exact.get(v) {
                Some(to) => out.push_str(to),
                None if v.contains(char::is_alphabetic) => out.push_str(&pattern(t, v).unwrap_or_else(|| v.to_owned())),
                None => out.push_str(v),
            }
        }
        out.push_str(part);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_is_the_default_and_changes_nothing() {
        assert_eq!(Lang::default(), Lang::English);
        assert_eq!(tr("Settings"), "Settings");
    }

    #[test]
    fn every_line_keeps_its_places() {
        for (lang, _, name) in Lang::ALL {
            let mut seen = std::collections::HashSet::new();
            for (from, to) in lines(lang.file()) {
                assert_eq!(from.matches("{}").count(), to.matches("{}").count(), "{name}: {from}");
                assert!(seen.insert(from), "{name} has {from:?} twice");
                assert!(from.starts_with(char::is_whitespace) == to.starts_with(char::is_whitespace), "{name}: {from:?}");
            }
        }
    }

    #[test]
    fn texts_with_numbers_are_found() {
        let p = Pattern { parts: "{} of {} rounds".split("{}").collect(), to: "" };
        assert_eq!(p.fits("3 of 12 rounds"), Some(vec!["3", "12"]));
        assert_eq!(p.fits("3 of 12 round"), None);
        assert_eq!(p.fits(" of 12 rounds"), None);
        let t = Table { exact: [("Left stick", "Venstre stikke")].into(), patterns: vec![Pattern { parts: vec!["", ": snapback"], to: "{}: tilbakeslag" }] };
        assert_eq!(pattern(&t, "Left stick: snapback").as_deref(), Some("Venstre stikke: tilbakeslag"));
        let t = Table { exact: [].into(), patterns: vec![Pattern { parts: vec!["", " to ", ""], to: "{} til {}" }] };
        assert_eq!(pattern(&t, "3 to 8 ms").as_deref(), Some("3 til 8 ms"));
        assert_eq!(pattern(&t, "Ask before you go to a tournament"), None);
    }

    #[test]
    fn lines_of_a_text_are_translated_one_by_one() {
        set(Lang::Norwegian);
        assert_eq!(tr("Settings\nKeyboard"), "Innstillinger\nTastatur");
        assert_eq!(tr("Settings  •  3 presses"), "Innstillinger  •  3 trykk");
        assert_eq!(tr("Melee  •  Unheard of"), "Melee  •  Unheard of");
        set(Lang::English);
    }
}
