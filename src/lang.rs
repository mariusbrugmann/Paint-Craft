//! The interface's languages. A text's English form is its key, so a text with no translation shows in English.
//!
//! `src/lang/en.txt` lists the keys, and each other file has the translations in the same order. A line is a group of
//! texts that belong together, with bars between them.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

macro_rules! languages {
    ($(($code:expr, $name:expr)),+ $(,)?) => {
        /// The code of each language, and what it calls itself.
        pub const LANGUAGES: &[(&str, &str)] = &[$(($code, $name)),+];
        const FILES: &[&str] = &[$(include_str!(concat!("lang/", $code, ".txt"))),+];
    };
}
languages!(
    ("en", "English"),
    ("de", "Deutsch"),
    ("fr", "Français"),
    ("es", "Español"),
    ("pt-BR", "Português (Brasil)"),
    ("pt-PT", "Português (Portugal)"),
    ("it", "Italiano"),
    ("nl", "Nederlands"),
    ("da", "Dansk"),
    ("nb", "Norsk bokmål"),
    ("sv", "Svenska"),
    ("fi", "Suomi"),
    ("is", "Íslenska"),
    ("pl", "Polski"),
    ("cs", "Čeština"),
    ("sk", "Slovenčina"),
    ("hu", "Magyar"),
    ("ro", "Română"),
    ("hr", "Hrvatski"),
    ("sl", "Slovenščina"),
    ("bg", "Български"),
    ("uk", "Українська"),
    ("ru", "Русский"),
    ("el", "Ελληνικά"),
    ("tr", "Türkçe"),
    ("et", "Eesti"),
    ("lv", "Latviešu"),
    ("lt", "Lietuvių"),
    ("ca", "Català"),
    ("id", "Bahasa Indonesia"),
    ("ms", "Bahasa Melayu"),
    ("vi", "Tiếng Việt"),
    ("ja", "日本語"),
    ("ko", "한국어"),
    ("zh-CN", "简体中文"),
    ("zh-TW", "繁體中文"),
);

/// What the user picked: 0 to follow the system, or one more than the language's place in the list.
static CHOSEN: AtomicUsize = AtomicUsize::new(0);
static NOW: AtomicUsize = AtomicUsize::new(0);

/// The language for a code such as `pt-BR`, or for one close to it.
pub fn find(code: &str) -> Option<usize> {
    let code = code.replace('_', "-").split(['.', '@']).next().unwrap_or("").to_ascii_lowercase();
    let base = code.split('-').next().unwrap_or("");
    let is = |c: &str| LANGUAGES.iter().position(|l| l.0.eq_ignore_ascii_case(c));
    is(&code).or_else(|| match base {
        "zh" => is(if ["tw", "hk", "mo", "hant"].iter().any(|r| code.contains(r)) { "zh-TW" } else { "zh-CN" }),
        "nn" | "no" => is("nb"),
        "" => None,
        _ => is(base).or_else(|| LANGUAGES.iter().position(|l| l.0.split('-').next() == Some(base))),
    })
}

pub fn choose(k: usize) {
    CHOSEN.store(if k > LANGUAGES.len() { 0 } else { k }, Ordering::Relaxed);
    let now = if k == 0 || k > LANGUAGES.len() { find(&crate::system::language()).unwrap_or(0) } else { k - 1 };
    NOW.store(now, Ordering::Relaxed);
}
/// Shows English while no font has the language's letters.
pub fn give_up() {
    NOW.store(0, Ordering::Relaxed);
}
pub fn chosen() -> usize {
    CHOSEN.load(Ordering::Relaxed)
}
/// What the settings file calls a choice.
pub fn code(k: usize) -> &'static str {
    if k == 0 { "" } else { LANGUAGES[k - 1].0 }
}
pub fn current() -> usize {
    NOW.load(Ordering::Relaxed)
}

pub fn table(k: usize) -> &'static HashMap<&'static str, &'static str> {
    static ALL: OnceLock<Vec<OnceLock<HashMap<&'static str, &'static str>>>> = OnceLock::new();
    ALL.get_or_init(|| LANGUAGES.iter().map(|_| OnceLock::new()).collect())[k].get_or_init(|| texts(0).into_iter().zip(texts(k)).filter(|p| !p.1.is_empty()).collect())
}
/// All of a language's texts, in order.
pub fn texts(k: usize) -> Vec<&'static str> {
    FILES[k].lines().flat_map(|l| l.split('|')).collect()
}
pub fn files() -> &'static [&'static str] {
    FILES
}

/// Marks a text that the user wrote, such as a layer's name, so that it's never translated.
const RAW: &str = "\u{2060}";
pub fn raw(s: &str) -> String {
    format!("{}{}", RAW, s)
}

/// A text as the interface shows it.
pub fn tr(s: &str) -> &str {
    if let Some(s) = s.strip_prefix(RAW) {
        return s;
    }
    let k = current();
    if k == 0 {
        return s;
    }
    // A translation lasts as long as the program, which is longer than `s`.
    let t = table(k);
    if let Some(s) = t.get(s) {
        return s;
    }
    // Dots, or a key in brackets, may follow a text that has a translation.
    let end = s.strip_suffix('\u{2026}').map(|b| b.len()).or_else(|| s.find(" ("));
    let (stem, rest) = match end.and_then(|e| t.get(&s[..e]).map(|t| (*t, &s[e..]))) {
        Some(v) => v,
        None => return s,
    };
    // Those are few, so each is kept for good.
    static MADE: Mutex<Option<HashMap<(usize, String), &'static str>>> = Mutex::new(None);
    let mut made = MADE.lock().unwrap_or_else(|e| e.into_inner());
    let made = made.get_or_insert_with(HashMap::new);
    if let Some(s) = made.get(&(k, String::from(s))) {
        return s;
    }
    let rest = rest.find(')').map_or(rest, |n| &rest[..=n]);
    let new: &'static str = Box::leak(format!("{}{}", stem, rest).into_boxed_str());
    made.insert((k, String::from(s)), new);
    new
}

/// Translates a text, and then puts the values where its `{}` are.
pub fn fill(s: &str, values: &[&str]) -> String {
    let mut out = String::from(RAW);
    let mut parts = tr(s).split("{}");
    out += parts.next().unwrap_or("");
    for (k, p) in parts.enumerate() {
        out += values.get(k).copied().unwrap_or("");
        out += p;
    }
    out
}
