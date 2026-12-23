use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use amml_registry::{
    AmmlRelease, AmmlSection, HeldFile, HeldMod, HeldStore, IndexPage, ModDocument, PreviewBuilder, RegistryError,
    RegistryRoot, TreeBuilder, TreeStore,
};
use tempfile::TempDir;

use crate::support::Samples;

const PUBLIC_ICON: &[u8] = b"public-icon";
const HELD_ICON: &[u8] = b"held-icon";
const ICON: &str = "preview/icons/@alaydriem/zoom.png";

// a public registry with AMML 26.60.1 and zoom 26.60.1 with an icon
struct Public {
    dir: TempDir,
}

impl Public {
    fn new() -> Self {
        let public = Self { dir: tempfile::tempdir().unwrap() };
        let store = TreeStore::new(public.dir.path().to_path_buf());
        let mut document =
            Samples::document("alaydriem", "zoom", vec![Samples::release("26.60.1", 2, "aa", Samples::NOW)]);
        document.repo = "alaydriem/amml-zoom".to_string();
        document.listing.icon = Some("icons/@alaydriem/zoom.png".to_string());
        store.write_document(&document, &amml_registry::JsonText::pretty(&document).unwrap()).unwrap();
        store.write_icon("alaydriem", "zoom", PUBLIC_ICON).unwrap();
        let section = AmmlSection { repo: "alaydriem/amml".to_string(), versions: vec![amml("26.60.1")] };
        store.write_tree(&TreeBuilder::build("Official", Samples::NOW, &section, &[document]).unwrap()).unwrap();
        public
    }

    fn tree(&self) -> &Path {
        self.dir.path()
    }

    fn write(&self, held: &HeldFile) -> Result<(), RegistryError> {
        PreviewBuilder::write(self.tree(), &Samples::allow_list(), held, None)
    }

    fn read(&self, path: &str) -> Vec<u8> {
        fs::read(self.tree().join(path)).unwrap()
    }

    fn document(&self, path: &str) -> ModDocument {
        serde_json::from_slice(&self.read(path)).unwrap()
    }

    fn root(&self, path: &str) -> RegistryRoot {
        serde_json::from_slice(&self.read(path)).unwrap()
    }

    // every file below the tree, without the preview folder unless `preview` is set
    fn snapshot(&self, preview: bool) -> BTreeMap<PathBuf, Vec<u8>> {
        let mut files = BTreeMap::new();
        Self::collect(self.tree(), &mut files);
        files.retain(|path, _| path.starts_with(self.tree().join("preview")) == preview);
        files
    }

    fn collect(dir: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                Self::collect(&path, out);
            } else {
                let bytes = fs::read(&path).unwrap();
                out.insert(path, bytes);
            }
        }
    }

    // stores the icon, when one is given, and returns the held entry that names it
    fn held_mod(&self, name: &str, version: &str, icon: Option<&[u8]>) -> HeldMod {
        let mut listing = Samples::listing(&format!("{name} {version}"));
        listing.icon = icon.map(|_| format!("icons/@alaydriem/{name}.png"));
        let held = HeldMod {
            namespace: "alaydriem".to_string(),
            name: name.to_string(),
            amml: "26.61.0".to_string(),
            release: Samples::release(version, 2, "bb", Samples::NOW),
            listing,
        };
        if let Some(bytes) = icon {
            HeldStore::new(self.tree()).write_icon(&held, bytes).unwrap();
        }
        held
    }
}

fn amml(version: &str) -> AmmlRelease {
    AmmlRelease {
        version: version.to_string(),
        api_version: 2,
        game_versions: vec!["1.26.60.5".to_string()],
        asset: format!("https://example.test/amml-{version}.zip"),
        sha256: "ab".to_string(),
        size: 5,
    }
}

fn held(amml_versions: &[&str], mods: Vec<HeldMod>) -> HeldFile {
    HeldFile { amml: amml_versions.iter().map(|version| amml(version)).collect(), mods, ..HeldFile::default() }
}

fn versions(document: &ModDocument) -> Vec<&str> {
    document.versions.iter().map(|release| release.version.as_str()).collect()
}

#[test]
fn with_nothing_held_the_preview_lists_the_same_releases() {
    let public = Public::new();
    let before = public.snapshot(false);
    public.write(&HeldFile::default()).unwrap();

    assert_eq!(public.snapshot(false), before);
    for path in ["registry.json", "names.json", "index/api-2/0001.json", "mods/@alaydriem/zoom.json"] {
        assert_eq!(public.read(&format!("preview/{path}")), public.read(path), "{path}");
    }
    assert_eq!(public.read(ICON), PUBLIC_ICON);
    assert_eq!(HeldStore::new(public.tree()).load().unwrap(), HeldFile::default());
    assert!(public.tree().join("preview/held.json").is_file());
}

#[test]
fn held_releases_are_in_the_preview_and_not_in_the_public_tree() {
    let public = Public::new();
    let before = public.snapshot(false);
    let file = held(&["26.61.0"], vec![public.held_mod("zoom", "26.61.0", Some(HELD_ICON))]);
    public.write(&file).unwrap();

    assert_eq!(public.snapshot(false), before);
    let listed: Vec<String> =
        public.root("preview/registry.json").amml.versions.into_iter().map(|release| release.version).collect();
    assert_eq!(listed, ["26.61.0", "26.60.1"]);
    assert_eq!(versions(&public.document("preview/mods/@alaydriem/zoom.json")), ["26.61.0", "26.60.1"]);
    let page: IndexPage = serde_json::from_slice(&public.read("preview/index/api-2/0001.json")).unwrap();
    assert_eq!(page.cards[0].version, "26.61.0");
    assert_eq!(HeldStore::new(public.tree()).load().unwrap(), file);
}

#[test]
fn the_newest_held_mod_owns_the_listing_and_icon() {
    let public = Public::new();
    let with_icon = public.held_mod("zoom", "26.61.0", Some(HELD_ICON));
    let older = public.held_mod("zoom", "26.59.0", None);
    public.write(&held(&["26.61.0"], vec![with_icon.clone(), older])).unwrap();
    let document = public.document("preview/mods/@alaydriem/zoom.json");
    assert_eq!(document.listing.title, "zoom 26.61.0");
    assert_eq!(public.read(ICON), HELD_ICON);

    // newest first, as the held file keeps them
    let without_icon = public.held_mod("zoom", "26.62.0", None);
    public.write(&held(&["26.61.0"], vec![without_icon, with_icon])).unwrap();
    assert_eq!(public.document("preview/mods/@alaydriem/zoom.json").listing.title, "zoom 26.62.0");
    assert!(!public.tree().join(ICON).exists());
    assert_eq!(public.read("icons/@alaydriem/zoom.png"), PUBLIC_ICON);

    // a held release below the public one leaves the public listing and icon
    let below = public.held_mod("zoom", "26.59.0", Some(HELD_ICON));
    public.write(&held(&["26.61.0"], vec![below])).unwrap();
    assert_eq!(public.document("preview/mods/@alaydriem/zoom.json").listing.title, "zoom");
    assert_eq!(public.read(ICON), PUBLIC_ICON);
}

#[test]
fn two_runs_give_the_same_bytes() {
    let public = Public::new();
    let file = held(&["26.61.0"], vec![public.held_mod("zoom", "26.61.0", Some(HELD_ICON))]);
    public.write(&file).unwrap();
    let first = public.snapshot(true);
    public.write(&file).unwrap();
    assert_eq!(public.snapshot(true), first);
}

#[test]
fn a_release_that_is_no_longer_held_leaves_the_preview_and_held_icons_stay() {
    let public = Public::new();
    let mut allow = Samples::allow_list();
    allow.mods.push(Samples::allowed("alaydriem", "maps", "alaydriem/amml-maps"));
    let file = held(&["26.61.0"], vec![public.held_mod("maps", "26.61.0", Some(HELD_ICON))]);
    PreviewBuilder::write(public.tree(), &allow, &file, None).unwrap();
    assert!(public.tree().join("preview/mods/@alaydriem/maps.json").is_file());
    assert!(public.tree().join("preview/icons/@alaydriem/maps.png").is_file());

    PreviewBuilder::write(public.tree(), &allow, &HeldFile::default(), None).unwrap();
    assert!(!public.tree().join("preview/mods/@alaydriem/maps.json").exists());
    assert!(!public.tree().join("preview/icons/@alaydriem/maps.png").exists());
    assert_eq!(public.read("preview/held-icons/@alaydriem/maps-26.61.0.png"), HELD_ICON);
}

#[test]
fn a_held_mod_outside_the_allow_list_is_named_in_the_error() {
    let public = Public::new();
    let file = held(&["26.61.0"], vec![public.held_mod("other", "26.61.0", None)]);
    let error = public.write(&file).unwrap_err();
    assert!(matches!(&error, RegistryError::NotAllowed(id) if id == "@alaydriem/other"), "{error}");
    assert!(public.snapshot(true).is_empty());
}

#[test]
fn a_broken_held_file_is_an_error_and_not_an_empty_list() {
    let public = Public::new();
    let store = HeldStore::new(public.tree());
    assert_eq!(store.load().unwrap(), HeldFile::default());

    fs::create_dir_all(public.tree().join("preview")).unwrap();
    for text in ["{", "{\"schema\":9,\"amml\":[],\"mods\":[],\"replaced\":{}}"] {
        fs::write(public.tree().join("preview/held.json"), text).unwrap();
        assert!(matches!(store.load(), Err(RegistryError::BadTree(_))), "{text}");
    }
}

#[test]
fn a_held_mod_whose_icon_is_missing_is_refused() {
    let public = Public::new();
    let mut entry = public.held_mod("zoom", "26.61.0", None);
    entry.listing.icon = Some("icons/@alaydriem/zoom.png".to_string());
    let error = public.write(&held(&["26.61.0"], vec![entry])).unwrap_err();
    assert!(matches!(error, RegistryError::BadTree(_)), "{error}");
    assert!(public.snapshot(true).is_empty());
}

#[test]
fn a_held_mod_with_another_checksum_than_its_public_release_is_named_in_the_error() {
    let public = Public::new();
    let file = held(&["26.61.0"], vec![public.held_mod("zoom", "26.60.1", None)]);
    let error = public.write(&file).unwrap_err().to_string();
    assert!(error.contains("@alaydriem/zoom"), "{error}");
    assert!(public.snapshot(true).is_empty());
}

#[test]
fn a_truncated_preview_root_does_not_stop_a_write_with_a_publish_time() {
    let public = Public::new();
    fs::create_dir_all(public.tree().join("preview")).unwrap();
    fs::write(public.tree().join("preview/registry.json"), "{").unwrap();
    PreviewBuilder::write(public.tree(), &Samples::allow_list(), &HeldFile::default(), Some(Samples::NOW)).unwrap();
    assert_eq!(public.root("preview/registry.json").published, Samples::NOW);
}
