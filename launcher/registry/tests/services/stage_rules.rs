use amml_registry::{
    AmmlRelease, AmmlSection, AmmlState, HeldFile, HeldMod, ModDocument, RegistryError, StageRules, UpdateResult,
};

use crate::support::Samples;

fn amml(version: &str, sha: &str) -> AmmlRelease {
    AmmlRelease {
        version: version.to_string(),
        api_version: 2,
        game_versions: vec!["1.26.70.3".to_string()],
        asset: format!("https://github.com/alaydriem/amml/releases/download/{version}/amml-{version}-windows-x64.zip"),
        sha256: sha.to_string(),
        size: 2000,
    }
}

fn public(versions: &[&str]) -> AmmlSection {
    AmmlSection {
        repo: "alaydriem/amml".to_string(),
        versions: versions.iter().map(|version| amml(version, "aa")).collect(),
    }
}

fn entry(name: &str, built_for: &str, version: &str, sha: &str) -> HeldMod {
    HeldMod {
        namespace: "alaydriem".to_string(),
        name: name.to_string(),
        amml: built_for.to_string(),
        release: Samples::release(version, 2, sha, Samples::NOW),
        listing: Samples::listing(name),
    }
}

fn held(amml_versions: &[&str], mods: Vec<HeldMod>) -> HeldFile {
    let amml = amml_versions.iter().map(|version| amml(version, "aa")).collect();
    HeldFile { amml, mods, ..HeldFile::default() }
}

fn amml_versions(file: &HeldFile) -> Vec<&str> {
    file.amml.iter().map(|release| release.version.as_str()).collect()
}

fn mod_keys(mods: &[HeldMod]) -> Vec<(String, &str)> {
    mods.iter().map(|held| (held.id(), held.release.version.as_str())).collect()
}

#[test]
fn resolve_tells_public_from_held() {
    let file = held(&["26.72.1"], Vec::new());
    let listed = public(&["26.71.1"]);
    assert_eq!(StageRules::resolve(&file, &listed, "26.71.1").unwrap(), AmmlState::Public("26.71.1".to_string()));
    assert_eq!(StageRules::resolve(&file, &listed, "26.72.1").unwrap(), AmmlState::Held("26.72.1".to_string()));
}

#[test]
fn resolve_follows_a_replacement() {
    let mut file = HeldFile::default();
    file.replaced.insert("26.72.0".to_string(), "26.72.1".to_string());
    let state = StageRules::resolve(&file, &public(&["26.72.1"]), "26.72.0").unwrap();
    assert_eq!(state, AmmlState::Public("26.72.1".to_string()));
}

#[test]
fn resolve_refuses_anything_else() {
    let file = held(&["26.72.1"], Vec::new());
    let listed = public(&["26.71.1"]);
    for tag in ["26.70.0", "", "master", "3642add", "3642add7640530c91c30a55f223ac2a61800000000"] {
        match StageRules::resolve(&file, &listed, tag) {
            Err(RegistryError::UnknownAmml { got, reason }) => {
                assert_eq!(got, tag);
                assert!(!reason.is_empty());
            }
            other => panic!("`{tag}` gave {other:?}"),
        }
    }
}

#[test]
fn a_new_amml_is_held_newest_first() {
    let mut file = HeldFile::default();
    let listed = public(&["26.71.1"]);
    for version in ["26.72.0", "26.73.0", "26.72.1"] {
        let result = StageRules::hold_amml(&mut file, &listed, amml(version, "bb")).unwrap();
        assert_eq!(result, UpdateResult::Added);
    }
    assert_eq!(amml_versions(&file), ["26.73.0", "26.72.1", "26.72.0"]);
}

#[test]
fn the_same_amml_checksum_is_unchanged() {
    let mut file = held(&["26.72.1"], Vec::new());
    let listed = public(&["26.71.1"]);
    let before = file.clone();
    for version in ["26.72.1", "26.71.1"] {
        let result = StageRules::hold_amml(&mut file, &listed, amml(version, "AA")).unwrap();
        assert_eq!(result, UpdateResult::Unchanged, "{version}");
    }
    assert_eq!(file, before);
}

#[test]
fn another_amml_checksum_is_a_conflict() {
    let mut file = held(&["26.72.1"], Vec::new());
    let listed = public(&["26.71.1"]);
    let before = file.clone();
    for version in ["26.72.1", "26.71.1"] {
        let result = StageRules::hold_amml(&mut file, &listed, amml(version, "bb"));
        assert!(matches!(result, Err(RegistryError::Conflict { version: got }) if got == version));
    }
    assert_eq!(file, before);
}

#[test]
fn an_amml_older_than_a_public_one_in_its_series_is_refused() {
    let mut file = HeldFile::default();
    let listed = public(&["26.73.0", "26.72.2", "26.72.1"]);
    let result = StageRules::hold_amml(&mut file, &listed, amml("26.72.0", "bb"));
    assert!(matches!(
        result,
        Err(RegistryError::Superseded { version, by }) if version == "26.72.0" && by == "26.72.2"
    ));
    assert_eq!(file, HeldFile::default());
    let other_series = StageRules::hold_amml(&mut file, &listed, amml("26.71.9", "bb")).unwrap();
    assert_eq!(other_series, UpdateResult::Added);
}

#[test]
fn held_mods_are_ordered_by_id_then_newest_first() {
    let mut file = HeldFile::default();
    for (name, version) in [("zoom", "26.72.9"), ("minimap", "26.72.0"), ("zoom", "26.72.10")] {
        let result = StageRules::hold_mod(&mut file, None, entry(name, "26.72.0", version, "aa")).unwrap();
        assert_eq!(result, UpdateResult::Added);
    }
    assert_eq!(
        mod_keys(&file.mods),
        [
            ("@alaydriem/minimap".to_string(), "26.72.0"),
            ("@alaydriem/zoom".to_string(), "26.72.10"),
            ("@alaydriem/zoom".to_string(), "26.72.9"),
        ]
    );
}

fn listed_document(version: &str) -> ModDocument {
    Samples::document("alaydriem", "zoom", vec![Samples::release(version, 2, "aa", Samples::NOW)])
}

#[test]
fn the_same_mod_checksum_is_unchanged() {
    let document = listed_document("26.71.5");
    let mut file = held(&[], vec![entry("zoom", "26.72.0", "26.72.0", "aa")]);
    let before = file.clone();
    for version in ["26.72.0", "26.71.5"] {
        let result = StageRules::hold_mod(&mut file, Some(&document), entry("zoom", "26.72.0", version, "AA"));
        assert_eq!(result.unwrap(), UpdateResult::Unchanged, "{version}");
    }
    assert_eq!(file, before);
}

#[test]
fn another_mod_checksum_is_a_conflict() {
    let document = listed_document("26.71.5");
    let mut file = held(&[], vec![entry("zoom", "26.72.0", "26.72.0", "aa")]);
    let before = file.clone();
    for version in ["26.72.0", "26.71.5"] {
        let result = StageRules::hold_mod(&mut file, Some(&document), entry("zoom", "26.72.0", version, "bb"));
        assert!(matches!(result, Err(RegistryError::Conflict { version: got }) if got == version));
    }
    assert_eq!(file, before);
}

#[test]
fn a_mod_version_is_per_mod() {
    let mut file = held(&[], vec![entry("zoom", "26.72.0", "26.72.0", "aa")]);
    let result = StageRules::hold_mod(&mut file, None, entry("minimap", "26.72.0", "26.72.0", "bb")).unwrap();
    assert_eq!(result, UpdateResult::Added);
}

fn replaced_previews() -> HeldFile {
    held(
        &["26.73.0", "26.72.2", "26.72.1", "26.72.0"],
        vec![
            entry("levels", "26.73.0", "26.73.0", "aa"),
            entry("minimap", "26.72.0", "26.72.0", "aa"),
            entry("peek", "26.72.2", "26.72.2", "aa"),
            entry("zoom", "26.72.1", "26.72.1", "aa"),
            entry("zoom", "26.72.0", "26.72.0", "aa"),
        ],
    )
}

#[test]
fn a_promotion_takes_the_replaced_previews_of_its_series() {
    let file = replaced_previews();
    let promotion = StageRules::plan_promotion(&file, &public(&["26.71.1"]), "26.72.1").unwrap().unwrap();

    assert_eq!(promotion.amml.version, "26.72.1");
    assert_eq!(
        mod_keys(&promotion.mods),
        [
            ("@alaydriem/minimap".to_string(), "26.72.0"),
            ("@alaydriem/zoom".to_string(), "26.72.1"),
            ("@alaydriem/zoom".to_string(), "26.72.0"),
        ]
    );
    assert_eq!(promotion.dropped, ["26.72.0"]);
    assert_eq!(amml_versions(&promotion.held), ["26.73.0", "26.72.2"]);
    assert_eq!(
        mod_keys(&promotion.held.mods),
        [("@alaydriem/levels".to_string(), "26.73.0"), ("@alaydriem/peek".to_string(), "26.72.2")]
    );
    assert_eq!(promotion.held.replaced.get("26.72.0").map(String::as_str), Some("26.72.1"));
    assert_eq!(promotion.held.replaced.len(), 1);
}

#[test]
fn promoting_a_public_version_has_nothing_to_do() {
    let file = replaced_previews();
    assert_eq!(StageRules::plan_promotion(&file, &public(&["26.71.1"]), "26.71.1").unwrap(), None);
}

#[test]
fn promoting_a_replaced_version_is_refused() {
    let mut file = HeldFile::default();
    file.replaced.insert("26.72.0".to_string(), "26.72.1".to_string());
    let result = StageRules::plan_promotion(&file, &public(&["26.72.1"]), "26.72.0");
    assert!(matches!(
        result,
        Err(RegistryError::Superseded { version, by }) if version == "26.72.0" && by == "26.72.1"
    ));
}

#[test]
fn promoting_a_held_version_behind_a_public_one_is_refused() {
    let file = held(&["26.72.0"], Vec::new());
    let result = StageRules::plan_promotion(&file, &public(&["26.72.1"]), "26.72.0");
    assert!(matches!(result, Err(RegistryError::Superseded { by, .. }) if by == "26.72.1"));
}

#[test]
fn promoting_an_unknown_version_is_refused() {
    let file = held(&["26.72.1"], Vec::new());
    let result = StageRules::plan_promotion(&file, &public(&["26.71.1"]), "26.72.3");
    assert!(matches!(result, Err(RegistryError::NotHeld(version)) if version == "26.72.3"));
}

#[test]
fn dropping_an_amml_removes_it_with_its_mods() {
    let mut file = replaced_previews();
    let removed = StageRules::drop_amml(&mut file, "26.72.0").unwrap();
    assert_eq!(
        mod_keys(&removed),
        [("@alaydriem/minimap".to_string(), "26.72.0"), ("@alaydriem/zoom".to_string(), "26.72.0")]
    );
    assert_eq!(amml_versions(&file), ["26.73.0", "26.72.2", "26.72.1"]);
    assert_eq!(file.mods.len(), 3);
}

#[test]
fn dropping_a_mod_removes_one_version_only() {
    let mut file = replaced_previews();
    let removed = StageRules::drop_mod(&mut file, "alaydriem", "zoom", "26.72.0").unwrap();
    assert_eq!((removed.id().as_str(), removed.release.version.as_str()), ("@alaydriem/zoom", "26.72.0"));
    assert_eq!(file.mods.len(), 4);
    assert!(mod_keys(&file.mods).contains(&("@alaydriem/zoom".to_string(), "26.72.1")));
    assert_eq!(file.amml.len(), 4);
}

#[test]
fn dropping_what_is_not_held_is_refused() {
    let mut file = replaced_previews();
    let before = file.clone();
    assert!(matches!(StageRules::drop_amml(&mut file, "26.71.1"), Err(RegistryError::NotHeld(_))));
    assert!(matches!(
        StageRules::drop_mod(&mut file, "alaydriem", "zoom", "26.73.0"),
        Err(RegistryError::NotHeld(what)) if what == "@alaydriem/zoom 26.73.0"
    ));
    assert_eq!(file, before);
}
