use serde::Deserialize;
use std::{
    collections::HashMap,
    fmt::{Display, Write},
    fs, io,
    path::Path,
    sync::{
        LazyLock,
        atomic::{AtomicUsize, Ordering},
    },
};

#[derive(Deserialize)]
pub struct Language {
    pub code: String,
    pub name: String,
    pub decimal: char,
    pub group: char,
    messages: HashMap<String, String>,
}

pub static LANGUAGES: LazyLock<Vec<Language>> = LazyLock::new(|| {
    let files: &[&str] = include!(concat!(env!("OUT_DIR"), "/catalogs.rs"));
    let mut languages: Vec<Language> = files
        .iter()
        .map(|json| serde_json::from_str(json).expect("valid embedded language catalog"))
        .collect();
    languages.sort_by_key(|language| (language.code != "en", language.name.clone()));
    assert_eq!(languages[0].code, "en");
    languages
});

static ACTIVE: AtomicUsize = AtomicUsize::new(0);

pub fn selected() -> usize {
    ACTIVE.load(Ordering::Relaxed)
}

pub fn current() -> &'static Language {
    &LANGUAGES[selected()]
}

impl Language {
    pub fn text(&self, english: &'static str) -> &str {
        self.messages.get(english).map_or(english, String::as_str)
    }
}

pub fn tr(english: &'static str) -> &'static str {
    current().text(english)
}

pub fn format_message(template: &str, values: &[(&str, &dyn Display)]) -> String {
    let mut result = String::with_capacity(template.len());
    let mut rest = template;
    while let Some((prefix, tail)) = rest.split_once('{')
        && let Some((key, suffix)) = tail.split_once('}')
    {
        result.push_str(prefix);
        if let Some((_, value)) = values.iter().find(|(name, _)| *name == key) {
            write!(result, "{value}").unwrap();
        } else {
            write!(result, "{{{key}}}").unwrap();
        }
        rest = suffix;
    }
    result.push_str(rest);
    result
}

macro_rules! msg {
    ($english:literal, $($name:ident = $value:expr),+ $(,)?) => {
        $crate::i18n::format_message($crate::i18n::tr($english), &[
            $((stringify!($name), &($value) as &dyn std::fmt::Display)),+
        ])
    };
}
pub(crate) use msg;

fn saved_index(path: &Path) -> usize {
    fs::read_to_string(path)
        .ok()
        .and_then(|code| LANGUAGES.iter().position(|lang| lang.code == code.trim()))
        .unwrap_or(0)
}

pub fn load(path: &Path) {
    ACTIVE.store(saved_index(path), Ordering::Relaxed);
}

pub fn select(path: &Path, index: usize) -> io::Result<()> {
    let language = LANGUAGES.get(index).ok_or(io::ErrorKind::InvalidInput)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    super::preferences::write_atomic(path, language.code.as_bytes())?;
    ACTIVE.store(index, Ordering::Relaxed);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_saved_and_unknown_language() {
        let root = std::env::temp_dir().join(format!("psflow-language-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let path = root.join("language.txt");
        assert_eq!(LANGUAGES[saved_index(&root.join("missing"))].code, "en");
        for code in ["es", "pt-BR", "en"] {
            fs::write(&path, format!("{code}\r\n")).unwrap();
            assert_eq!(LANGUAGES[saved_index(&path)].code, code);
        }
        fs::write(&path, "unknown-language").unwrap();
        assert_eq!(saved_index(&path), 0);
        let profile = root.join("console.dat");
        fs::write(&profile, b"paired console fixture").unwrap();
        let settings = root.join("quality.json");
        fs::write(&settings, br#"{"sr":1}"#).unwrap();
        let english = selected();
        select(&path, english).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "en");
        assert!(select(&path, usize::MAX).is_err());
        assert!(select(&profile.join("language.txt"), 1).is_err());
        assert_eq!(selected(), english);
        assert_eq!(fs::read(&profile).unwrap(), b"paired console fixture");
        assert_eq!(fs::read(&settings).unwrap(), br#"{"sr":1}"#);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn named_values_can_change_order_and_contain_braces() {
        assert_eq!(
            format_message(
                "{second} / {first}",
                &[("first", &"file{second}"), ("second", &3)]
            ),
            "3 / file{second}"
        );
        for (code, expected) in [
            ("en", "Pair console"),
            ("pt-BR", "Vincular console"),
            ("es", "Emparejar consola"),
        ] {
            let language = LANGUAGES.iter().find(|lang| lang.code == code).unwrap();
            assert_eq!(language.text("Pair console"), expected);
        }
    }
}
