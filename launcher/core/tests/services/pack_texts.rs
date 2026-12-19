use amml_launcher_core::PackTexts;
use std::collections::HashMap;

fn files(entries: &[(&str, &str)]) -> HashMap<String, Vec<u8>> {
    entries.iter().map(|(path, text)| (path.to_string(), text.as_bytes().to_vec())).collect()
}

fn name(manifest_name: &str, entries: &[(&str, &str)]) -> String {
    let files = files(entries);
    PackTexts::display_name(manifest_name, |path| files.get(path).cloned())
}

#[test]
fn a_key_is_read_from_en_us() {
    let lang =
        "\u{feff}## pack texts\r\npack.description=Numbers on glazed terracotta\r\npack.name=Glazed Numbers\t#\r\n";
    assert_eq!(name("pack.name", &[("texts/en_US.lang", lang)]), "Glazed Numbers");
}

#[test]
fn the_first_listed_language_is_used_when_en_us_lacks_the_key() {
    let entries = [
        ("texts/en_US.lang", "other.key=Other"),
        ("texts/languages.json", "[\"de_DE\", \"fr_FR\"]"),
        ("texts/de_DE.lang", "pack.name=Glasierte Zahlen"),
        ("texts/fr_FR.lang", "pack.name=Nombres"),
    ];
    assert_eq!(name("pack.name", &entries), "Glasierte Zahlen");
}

#[test]
fn a_plain_name_or_a_missing_key_stays_as_given() {
    assert_eq!(name("Better Tools", &[("texts/en_US.lang", "pack.name=Ignored")]), "Better Tools");
    assert_eq!(name("pack.name", &[]), "pack.name");
    assert_eq!(name("pack.name", &[("texts/en_US.lang", "pack.name=")]), "pack.name");
}

#[test]
fn formatting_codes_are_removed() {
    assert_eq!(name("pack.name", &[("texts/en_US.lang", "pack.name=§l§6Glazed §rNumbers")]), "Glazed Numbers");
    assert_eq!(name("§aFaithful", &[]), "Faithful");
}

#[test]
fn a_language_name_that_is_not_a_plain_code_is_not_read() {
    let mut asked: Vec<String> = Vec::new();
    let languages = b"[\"../../secret\"]".to_vec();
    let shown = PackTexts::display_name("pack.name", |path| {
        asked.push(path.to_string());
        (path == "texts/languages.json").then(|| languages.clone())
    });
    assert_eq!(shown, "pack.name");
    assert!(!asked.iter().any(|path| path.contains("secret")), "asked for {asked:?}");
}
