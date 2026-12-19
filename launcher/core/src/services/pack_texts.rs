use serde_json::Value;

// Gives the name a pack shows in the game. Most packs set `header.name` in `manifest.json` to a key such as
// `pack.name` and keep the text in `texts/<language>.lang`. The key is looked up in `texts/en_US.lang` first, then in
// the first language that `texts/languages.json` lists. A name that no file holds stays as the manifest gives it.
// Formatting codes (`§` and the character after it) are removed.
pub struct PackTexts;

impl PackTexts {
    const FALLBACK_LANGUAGE: &'static str = "en_US";
    const LANGUAGES: &'static str = "texts/languages.json";
    const FORMAT_MARK: char = '§';

    // `read` gets a path relative to the pack folder, such as `texts/en_US.lang`, and gives the file's bytes
    pub fn display_name(name: &str, mut read: impl FnMut(&str) -> Option<Vec<u8>>) -> String {
        let mut languages = vec![Self::FALLBACK_LANGUAGE.to_string()];
        if let Some(first) = read(Self::LANGUAGES).and_then(|bytes| Self::first_language(&bytes)) {
            languages.push(first);
        }
        let found = languages.iter().find_map(|language| {
            let bytes = read(&format!("texts/{language}.lang"))?;
            Self::lookup(&bytes, name)
        });
        let shown = Self::strip_format(found.as_deref().unwrap_or(name));
        if shown.is_empty() { name.to_string() } else { shown }
    }

    // A line is `key=value`. Lines that start with `#` are comments; a tab followed by `#` starts a comment after a
    // value.
    pub fn lookup(lang: &[u8], key: &str) -> Option<String> {
        let text = String::from_utf8_lossy(lang);
        text.trim_start_matches('\u{feff}').lines().find_map(|line| {
            let line = line.trim_start();
            if line.starts_with('#') {
                return None;
            }
            let (found, value) = line.split_once('=')?;
            if found.trim() != key {
                return None;
            }
            let value = value.split("\t#").next().unwrap_or_default().trim();
            if value.is_empty() { None } else { Some(value.to_string()) }
        })
    }

    fn first_language(bytes: &[u8]) -> Option<String> {
        let text = String::from_utf8_lossy(bytes);
        let value: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
        let first = value.as_array()?.first()?.as_str()?;
        // the name becomes part of a path, so only a plain language code is accepted
        let plain = !first.is_empty() && first.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
        plain.then(|| first.to_string())
    }

    fn strip_format(text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut chars = text.chars();
        while let Some(c) = chars.next() {
            if c == Self::FORMAT_MARK {
                chars.next();
            } else {
                out.push(c);
            }
        }
        out.trim().to_string()
    }
}
