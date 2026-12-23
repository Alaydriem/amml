use std::fs;
use std::path::PathBuf;

use amml_registry::{CliOutput, HeldFile, HeldStore, ModDocument, RegistryRoot};

use crate::support::rig::{ALLOW, REPO};
use crate::support::{Rig, Samples, ZipFixture};

const AMML_REPO: &str = "alaydriem/amml";
const PUBLIC: &str = "26.71.0";
const HELD: &str = "26.72.0";
const HELD_ICON: &str = "preview/held-icons/@alaydriem/zoom-26.72.0.png";
const WARNING: &str = "warning: @alaydriem/zoom: held version 26.72.0 is lower than public version 26.72.1";

impl Rig {
    fn publish_amml(&self, version: &str, dll: &[u8]) {
        let zip = ZipFixture::new()
            .file("amml.dll", dll)
            .file("amml-patch.exe", b"MZ2")
            .file("amml/recipes/a.hcl", b"x")
            .file("amml/amml-version.txt", version.as_bytes())
            .build();
        let asset = format!("amml-{version}-windows-x64.zip");
        self.source().put_release(AMML_REPO, version, &asset, &zip);
    }

    fn amml(&self, command: &str, version: &str) -> CliOutput {
        self.run(&[
            command,
            "--tree",
            self.tree.to_str().unwrap(),
            "--allow",
            self.allow.to_str().unwrap(),
            "--repo",
            AMML_REPO,
            "--version",
            version,
            "--api-version",
            "2",
            "--game-versions",
            "1.26.70.5",
            "--now",
            Samples::NOW,
        ])
    }

    fn release_mod(&self, version: &str, amml: &str) -> CliOutput {
        self.run(&[
            "release-mod",
            "--tree",
            self.tree.to_str().unwrap(),
            "--allow",
            self.allow.to_str().unwrap(),
            "--repo",
            REPO,
            "--namespace",
            "alaydriem",
            "--name",
            "zoom",
            "--version",
            version,
            "--amml",
            amml,
            "--now",
            Samples::NOW,
        ])
    }

    fn publish_zoom_needing(&self, version: &str, amml: &str) {
        let manifest = ZipFixture::manifest("zoom", Some(version), None).replacen(
            "api_version = 2\n",
            &format!("api_version = 2\namml_version = \"{amml}\"\n"),
            1,
        );
        let zip = ZipFixture::new().file("@alaydriem/zoom/amml.hcl", manifest.as_bytes()).build();
        let asset = format!("zoom-{version}-windows-x64.zip");
        self.source().put_release(REPO, version, &asset, &zip);
    }

    // a public AMML and a held one
    fn staged() -> Self {
        let rig = Self::new();
        rig.publish_amml(PUBLIC, b"MZ1");
        rig.publish_amml(HELD, b"MZ1");
        assert_eq!(rig.amml("add-amml", PUBLIC).code, 0);
        assert_eq!(rig.amml("hold-amml", HELD).code, 0);
        rig
    }

    // the folder of the releases that the source serves for a repo
    fn releases_of(&self, repo: &str) -> PathBuf {
        self._dir.path().join("releases").join(repo)
    }

    fn held(&self) -> HeldFile {
        HeldStore::new(&self.tree).load().unwrap()
    }

    fn document(&self, path: &str) -> Option<ModDocument> {
        fs::read(self.tree.join(path)).ok().map(|bytes| serde_json::from_slice(&bytes).unwrap())
    }

    fn versions(&self, path: &str) -> Vec<String> {
        let listed = self.document(path).map(|document| document.versions).unwrap_or_default();
        listed.into_iter().map(|release| release.version).collect()
    }

    fn amml_versions(&self, path: &str) -> Vec<String> {
        let root: RegistryRoot = serde_json::from_slice(&fs::read(self.tree.join(path)).unwrap()).unwrap();
        root.amml.versions.into_iter().map(|release| release.version).collect()
    }
}

const DOCUMENT: &str = "mods/@alaydriem/zoom.json";
const PREVIEW_DOCUMENT: &str = "preview/mods/@alaydriem/zoom.json";

#[test]
fn hold_amml_leaves_every_public_file_byte_identical() {
    let rig = Rig::new();
    rig.publish_amml(PUBLIC, b"MZ1");
    rig.publish_amml(HELD, b"MZ1");
    assert_eq!(rig.amml("add-amml", PUBLIC).code, 0);
    let before = rig.public_snapshot();
    let output = rig.amml("hold-amml", HELD);
    assert_eq!(output.code, 0, "{}", output.stderr);
    assert!(output.stdout.starts_with("held amml 26.72.0\n"), "{}", output.stdout);
    assert_eq!(rig.public_snapshot(), before);
    assert_eq!(rig.amml_versions("preview/registry.json"), [HELD, PUBLIC]);
}

#[test]
fn add_amml_refuses_a_held_or_replaced_version() {
    let rig = Rig::staged();
    let before = rig.snapshot();
    let output = rig.amml("add-amml", HELD);
    assert_eq!(output.code, 1);
    assert!(output.stderr.contains("26.72.0 is held"), "{}", output.stderr);
    assert_eq!(rig.snapshot(), before);

    let mut file = rig.held();
    file.replaced.insert("26.70.0".to_string(), PUBLIC.to_string());
    HeldStore::new(&rig.tree).save(&file).unwrap();
    let before = rig.snapshot();
    let output = rig.amml("add-amml", "26.70.0");
    assert_eq!(output.code, 1);
    assert!(output.stderr.contains("replaced by 26.71.0"), "{}", output.stderr);
    assert_eq!(rig.snapshot(), before);
}

#[test]
fn a_mod_for_a_public_amml_is_public_and_in_the_preview() {
    let rig = Rig::staged();
    rig.publish_zoom("26.71.1", b"MZ");
    let output = rig.release_mod("26.71.1", PUBLIC);
    assert_eq!(output.code, 0, "{}", output.stderr);
    assert!(output.stdout.starts_with("added @alaydriem/zoom 26.71.1\n"), "{}", output.stdout);
    assert_eq!(rig.versions(DOCUMENT), ["26.71.1"]);
    assert_eq!(rig.versions(PREVIEW_DOCUMENT), ["26.71.1"]);
    assert!(rig.held().mods.is_empty());
}

#[test]
fn a_mod_for_a_held_amml_is_only_in_the_preview() {
    let rig = Rig::staged();
    let icon = ZipFixture::png(128, 128, 2000);
    rig.publish_zoom_with_icon(HELD, Some(&icon));
    let before = rig.public_snapshot();
    let output = rig.release_mod(HELD, HELD);
    assert_eq!(output.code, 0, "{}", output.stderr);
    assert!(output.stdout.starts_with("held @alaydriem/zoom 26.72.0 for amml 26.72.0\n"), "{}", output.stdout);
    assert!(!output.stdout.contains("warning: "), "{}", output.stdout);
    assert_eq!(rig.public_snapshot(), before);
    assert_eq!(rig.versions(PREVIEW_DOCUMENT), [HELD]);
    assert_eq!(rig.held().mods[0].amml, HELD);
    assert_eq!(fs::read(rig.tree.join("preview/icons/@alaydriem/zoom.png")).unwrap(), icon);
}

#[test]
fn build_tree_keeps_a_held_mod() {
    let rig = Rig::staged();
    rig.publish_zoom(HELD, b"MZ");
    assert_eq!(rig.release_mod(HELD, HELD).code, 0);
    let file = rig.held();
    let output = rig.run(&["build-tree", "--tree", rig.tree.to_str().unwrap(), "--allow", rig.allow.to_str().unwrap()]);
    assert_eq!(output.code, 0, "{}", output.stderr);
    assert_eq!(rig.held(), file);
    assert_eq!(rig.versions(PREVIEW_DOCUMENT), [HELD]);
    assert!(rig.versions(DOCUMENT).is_empty());
}

#[test]
fn a_mod_for_an_unknown_amml_is_refused_before_any_download() {
    let rig = Rig::staged();
    let before = rig.snapshot();
    // no release of the mod exists, so a download would fail with another message
    for tag in ["26.73.0", "master"] {
        let output = rig.release_mod("26.73.0", tag);
        assert_eq!(output.code, 1);
        assert!(output.stderr.contains(&format!("AMML `{tag}`")), "{}", output.stderr);
        assert!(output.stderr.contains("choose `public`"), "{}", output.stderr);
    }
    assert_eq!(rig.snapshot(), before);
}

#[test]
fn a_held_mod_that_needs_the_held_amml_is_accepted() {
    let rig = Rig::staged();
    rig.publish_zoom_needing(HELD, HELD);
    let before = rig.snapshot();
    let public = rig.release_mod(HELD, PUBLIC);
    assert_eq!(public.code, 1);
    assert!(public.stderr.contains("amml_version `26.72.0`"), "{}", public.stderr);
    assert_eq!(rig.snapshot(), before);

    let held = rig.release_mod(HELD, HELD);
    assert_eq!(held.code, 0, "{}", held.stderr);
    assert_eq!(rig.versions(PREVIEW_DOCUMENT), [HELD]);
}

#[test]
fn a_public_fix_above_a_held_version_gives_a_warning() {
    let rig = Rig::staged();
    rig.publish_zoom(HELD, b"MZ");
    rig.publish_zoom("26.72.1", b"MZ2");
    assert_eq!(rig.release_mod(HELD, HELD).code, 0);
    let output = rig.release_mod("26.72.1", PUBLIC);
    assert_eq!(output.code, 0, "{}", output.stderr);
    assert!(output.stdout.lines().any(|line| line.starts_with(WARNING)), "{}", output.stdout);
}

#[test]
fn holding_a_mod_below_its_public_version_gives_the_same_warning() {
    let rig = Rig::staged();
    rig.publish_zoom(HELD, b"MZ");
    rig.publish_zoom("26.72.1", b"MZ2");
    assert_eq!(rig.release_mod("26.72.1", PUBLIC).code, 0);
    let output = rig.release_mod(HELD, HELD);
    assert_eq!(output.code, 0, "{}", output.stderr);
    assert!(output.stdout.lines().any(|line| line.starts_with(WARNING)), "{}", output.stdout);
}

#[test]
fn a_higher_held_version_stops_the_warning_about_a_lower_one() {
    let rig = Rig::staged();
    rig.hold_zoom(HELD, HELD);
    rig.hold_zoom("26.72.2", HELD);
    rig.publish_zoom("26.72.1", b"MZ");
    let output = rig.release_mod("26.72.1", PUBLIC);
    assert_eq!(output.code, 0, "{}", output.stderr);
    assert!(!output.stdout.contains("warning:"), "{}", output.stdout);
}

#[test]
fn a_version_that_is_held_with_another_checksum_is_refused_as_public() {
    let rig = Rig::staged();
    rig.publish_zoom(HELD, b"MZ");
    assert_eq!(rig.release_mod(HELD, HELD).code, 0);
    rig.publish_zoom(HELD, b"MZ-different-build");
    let before = rig.snapshot();
    let output = rig.add_mod(HELD);
    assert_eq!(output.code, 1);
    assert!(output.stderr.contains("@alaydriem/zoom"), "{}", output.stderr);
    assert!(output.stderr.contains("different SHA-256"), "{}", output.stderr);
    assert_eq!(rig.snapshot(), before);
}

#[test]
fn add_mod_publishes_a_held_release_and_removes_the_held_entry() {
    let rig = Rig::staged();
    rig.publish_zoom_with_icon(HELD, Some(&ZipFixture::png(128, 128, 2000)));
    assert_eq!(rig.release_mod(HELD, HELD).code, 0);
    assert!(rig.tree.join(HELD_ICON).is_file());
    let output = rig.add_mod(HELD);
    assert_eq!(output.code, 0, "{}", output.stderr);
    assert_eq!(rig.versions(DOCUMENT), [HELD]);
    assert!(rig.held().mods.is_empty());
    assert!(!rig.tree.join(HELD_ICON).exists());
}

#[test]
fn add_mod_removes_the_held_entry_of_a_release_that_is_already_public() {
    let rig = Rig::staged();
    rig.publish_zoom_with_icon(HELD, Some(&ZipFixture::png(128, 128, 2000)));
    assert_eq!(rig.release_mod(HELD, HELD).code, 0);
    let file = rig.held();
    let icon = fs::read(rig.tree.join(HELD_ICON)).unwrap();
    assert_eq!(rig.add_mod(HELD).code, 0);
    HeldStore::new(&rig.tree).save(&file).unwrap();
    HeldStore::new(&rig.tree).write_icon(&file.mods[0], &icon).unwrap();
    let before = rig.public_snapshot();
    let output = rig.run(&[
        "add-mod",
        "--tree",
        rig.tree.to_str().unwrap(),
        "--allow",
        rig.allow.to_str().unwrap(),
        "--repo",
        REPO,
        "--namespace",
        "alaydriem",
        "--name",
        "zoom",
        "--version",
        HELD,
        "--now",
        "2026-11-09T00:00:00Z",
    ]);
    assert_eq!(output.code, 0, "{}", output.stderr);
    assert!(output.stdout.starts_with("removed the held entry of @alaydriem/zoom 26.72.0"), "{}", output.stdout);
    assert!(rig.held().mods.is_empty());
    assert!(!rig.tree.join(HELD_ICON).exists());
    assert_eq!(rig.public_snapshot(), before);
}

#[test]
fn a_held_release_sent_again_for_a_public_amml_is_refused_before_any_download() {
    let rig = Rig::staged();
    rig.publish_zoom(HELD, b"MZ");
    assert_eq!(rig.release_mod(HELD, HELD).code, 0);
    let before = rig.snapshot();
    // the release is gone, so a download would fail with another message
    fs::remove_dir_all(rig.releases_of(REPO)).unwrap();
    let output = rig.release_mod(HELD, PUBLIC);
    assert_eq!(output.code, 1);
    assert!(output.stderr.contains("@alaydriem/zoom 26.72.0 is held"), "{}", output.stderr);
    assert!(output.stderr.contains("`public`"), "{}", output.stderr);
    assert_eq!(rig.snapshot(), before);
}

#[test]
fn a_held_release_with_another_checksum_is_named_as_held() {
    let rig = Rig::staged();
    rig.publish_zoom(HELD, b"MZ");
    assert_eq!(rig.release_mod(HELD, HELD).code, 0);
    rig.publish_zoom(HELD, b"MZ-different-build");
    rig.publish_amml(HELD, b"MZ-different-build");
    let before = rig.snapshot();
    for (output, name) in [(rig.release_mod(HELD, HELD), "@alaydriem/zoom"), (rig.amml("hold-amml", HELD), "AMML")] {
        assert_eq!(output.code, 1);
        assert!(output.stderr.contains(&format!("{name}: held version 26.72.0")), "{}", output.stderr);
    }
    assert_eq!(rig.snapshot(), before);
}

#[test]
fn a_replaced_amml_tag_counts_as_its_replacement() {
    let rig = Rig::staged();
    let mut file = rig.held();
    file.replaced.insert("26.70.0".to_string(), PUBLIC.to_string());
    HeldStore::new(&rig.tree).save(&file).unwrap();
    rig.publish_zoom("26.71.1", b"MZ");
    let output = rig.release_mod("26.71.1", "26.70.0");
    assert_eq!(output.code, 0, "{}", output.stderr);
    assert_eq!(rig.versions(DOCUMENT), ["26.71.1"]);
    assert!(rig.held().mods.is_empty());
}

#[test]
fn the_same_release_twice_returns_10_and_changes_no_file() {
    let rig = Rig::staged();
    rig.publish_zoom(HELD, b"MZ");
    assert_eq!(rig.release_mod(HELD, HELD).code, 0);
    let before = rig.snapshot();
    for output in [rig.amml("hold-amml", HELD), rig.release_mod(HELD, HELD), rig.amml("hold-amml", PUBLIC)] {
        assert_eq!(output.code, 10, "{}", output.stderr);
    }
    assert_eq!(rig.snapshot(), before);
}

const LATER: &str = "2026-11-09T00:00:00Z";
const PUBLIC_ICON: &str = "icons/@alaydriem/zoom.png";
const TWO_MODS: &str = "amml { repo = \"alaydriem/amml\" }\n\nmod \"alaydriem\" \"servers\" {\n  repo = \"alaydriem/amml-servers\"\n}\n\nmod \"alaydriem\" \"zoom\" {\n  repo    = \"alaydriem/amml-zoom\"\n  default = true\n}\n";

impl Rig {
    fn promote(&self, version: &str) -> CliOutput {
        self.run(&[
            "promote",
            "--tree",
            self.tree.to_str().unwrap(),
            "--allow",
            self.allow.to_str().unwrap(),
            "--repo",
            AMML_REPO,
            "--version",
            version,
            "--now",
            LATER,
        ])
    }

    fn drop_held(&self, version: &str, extra: &[&str]) -> CliOutput {
        let mut args = vec![
            "drop-held",
            "--tree",
            self.tree.to_str().unwrap(),
            "--allow",
            self.allow.to_str().unwrap(),
            "--version",
            version,
            "--now",
            LATER,
        ];
        args.extend_from_slice(extra);
        self.run(&args)
    }

    // a second mod, held for an AMML release
    fn hold_servers(&self, version: &str, amml: &str) {
        fs::write(&self.allow, TWO_MODS).unwrap();
        let repo = "alaydriem/amml-servers";
        let manifest = ZipFixture::manifest("servers", Some(version), None);
        let zip = ZipFixture::new().file("@alaydriem/servers/amml.hcl", manifest.as_bytes()).build();
        let asset = format!("servers-{version}-windows-x64.zip");
        self.source().put_release(repo, version, &asset, &zip);
        let output = self.run(&[
            "release-mod",
            "--tree",
            self.tree.to_str().unwrap(),
            "--allow",
            self.allow.to_str().unwrap(),
            "--repo",
            repo,
            "--namespace",
            "alaydriem",
            "--name",
            "servers",
            "--version",
            version,
            "--amml",
            amml,
            "--now",
            Samples::NOW,
        ]);
        assert_eq!(output.code, 0, "{}", output.stderr);
    }

    fn hold_zoom(&self, version: &str, amml: &str) {
        self.publish_zoom(version, b"MZ");
        let output = self.release_mod(version, amml);
        assert_eq!(output.code, 0, "{}", output.stderr);
    }

    fn hold_another_amml(&self, version: &str) {
        self.publish_amml(version, b"MZ1");
        let output = self.amml("hold-amml", version);
        assert_eq!(output.code, 0, "{}", output.stderr);
    }

    fn published(&self, path: &str) -> String {
        let root: RegistryRoot = serde_json::from_slice(&fs::read(self.tree.join(path)).unwrap()).unwrap();
        root.published
    }

    fn refuses_to_promote(&self, version: &str) -> String {
        let before = self.snapshot();
        let output = self.promote(version);
        assert_eq!(output.code, 1, "{}", output.stdout);
        assert_eq!(self.snapshot(), before);
        output.stderr
    }
}

#[test]
fn promote_makes_amml_and_its_mods_public_together() {
    let rig = Rig::staged();
    let icon = ZipFixture::png(128, 128, 2000);
    rig.publish_zoom_with_icon(HELD, Some(&icon));
    assert_eq!(rig.release_mod(HELD, HELD).code, 0);
    rig.hold_servers(HELD, HELD);
    let held_document = rig.document(PREVIEW_DOCUMENT).unwrap();

    let output = rig.promote(HELD);
    assert_eq!(output.code, 0, "{}", output.stderr);
    assert_eq!(
        output.stdout,
        "promoted amml 26.72.0\npromoted @alaydriem/servers 26.72.0\npromoted @alaydriem/zoom 26.72.0\n"
    );
    assert_eq!(rig.amml_versions("registry.json"), [HELD, PUBLIC]);
    assert_eq!(rig.document(DOCUMENT).unwrap(), held_document);
    assert_eq!(rig.document(DOCUMENT).unwrap().versions[0].published, Samples::NOW);
    assert_eq!(rig.versions("mods/@alaydriem/servers.json"), [HELD]);
    assert_eq!(fs::read(rig.tree.join(PUBLIC_ICON)).unwrap(), icon);
    assert_eq!(rig.published("registry.json"), LATER);
    assert_eq!(rig.published("preview/registry.json"), LATER);
    for path in ["registry.json", "names.json", DOCUMENT, PUBLIC_ICON, "index/api-2/0001.json"] {
        let preview = fs::read(rig.tree.join("preview").join(path)).unwrap();
        assert_eq!(fs::read(rig.tree.join(path)).unwrap(), preview, "{path}");
    }
    let file = rig.held();
    assert!(file.amml.is_empty() && file.mods.is_empty() && file.replaced.is_empty());
    assert!(!rig.tree.join(HELD_ICON).exists());
}

#[test]
fn a_promoted_release_without_an_icon_removes_the_public_icon() {
    let rig = Rig::staged();
    rig.publish_zoom_with_icon("26.71.1", Some(&ZipFixture::png(128, 128, 2000)));
    assert_eq!(rig.release_mod("26.71.1", PUBLIC).code, 0);
    rig.hold_zoom(HELD, HELD);
    assert!(rig.tree.join(PUBLIC_ICON).is_file());
    assert_eq!(rig.promote(HELD).code, 0);
    assert!(!rig.tree.join(PUBLIC_ICON).exists());
    assert_eq!(rig.document(DOCUMENT).unwrap().listing.icon, None);
}

#[test]
fn promote_takes_mods_of_an_older_preview_in_the_series_and_never_lists_that_amml() {
    let rig = Rig::staged();
    rig.hold_another_amml("26.72.1");
    rig.hold_zoom(HELD, HELD);
    let output = rig.promote("26.72.1");
    assert_eq!(output.code, 0, "{}", output.stderr);
    assert_eq!(output.stdout, "promoted amml 26.72.1\ndropped amml 26.72.0\npromoted @alaydriem/zoom 26.72.0\n");
    for path in ["registry.json", "preview/registry.json"] {
        assert_eq!(rig.amml_versions(path), ["26.72.1", PUBLIC]);
    }
    assert_eq!(rig.versions(DOCUMENT), [HELD]);
    assert!(rig.held().amml.is_empty());

    rig.publish_zoom("26.72.1", b"MZ2");
    let late = rig.release_mod("26.72.1", HELD);
    assert_eq!(late.code, 0, "{}", late.stderr);
    assert_eq!(rig.versions(DOCUMENT), ["26.72.1", HELD]);
}

#[test]
fn promote_leaves_another_series_held() {
    let rig = Rig::staged();
    rig.hold_another_amml("26.73.0");
    rig.publish_zoom_with_icon("26.73.0", Some(&ZipFixture::png(128, 128, 2000)));
    assert_eq!(rig.release_mod("26.73.0", "26.73.0").code, 0);
    let output = rig.promote(HELD);
    assert_eq!(output.code, 0, "{}", output.stderr);
    assert_eq!(output.stdout, "promoted amml 26.72.0\n");
    assert_eq!(rig.amml_versions("registry.json"), [HELD, PUBLIC]);
    assert_eq!(rig.amml_versions("preview/registry.json"), ["26.73.0", HELD, PUBLIC]);
    assert!(rig.versions(DOCUMENT).is_empty());
    assert_eq!(rig.versions(PREVIEW_DOCUMENT), ["26.73.0"]);
    assert_eq!(rig.held().amml[0].version, "26.73.0");
    assert_eq!(rig.held().mods.len(), 1);
    assert!(rig.tree.join("preview/held-icons/@alaydriem/zoom-26.73.0.png").is_file());
}

#[test]
fn promote_stops_when_a_public_fix_has_a_higher_version() {
    let rig = Rig::staged();
    rig.hold_zoom(HELD, HELD);
    rig.hold_zoom("26.72.1", HELD);
    rig.hold_servers(HELD, HELD);
    rig.publish_zoom("26.72.2", b"MZ");
    assert_eq!(rig.release_mod("26.72.2", PUBLIC).code, 0);
    let error = rig.refuses_to_promote(HELD);
    assert!(error.contains("@alaydriem/zoom: held version 26.72.1"), "{error}");
    assert!(error.contains("public version 26.72.2"), "{error}");
    assert!(error.contains("higher version, or remove it"), "{error}");
}

#[test]
fn only_the_highest_held_version_is_compared_with_the_public_one() {
    let rig = Rig::staged();
    rig.hold_zoom(HELD, HELD);
    rig.hold_zoom("26.72.2", HELD);
    rig.publish_zoom("26.72.1", b"MZ");
    assert_eq!(rig.release_mod("26.72.1", PUBLIC).code, 0);
    let output = rig.promote(HELD);
    assert_eq!(output.code, 0, "{}", output.stderr);
    assert_eq!(rig.versions(DOCUMENT), ["26.72.2", "26.72.1", HELD]);
}

#[test]
fn promote_stops_when_a_mod_needs_a_newer_amml() {
    let rig = Rig::staged();
    rig.hold_another_amml("26.73.0");
    rig.hold_servers(HELD, HELD);
    rig.publish_zoom_needing(HELD, "26.73.0");
    assert_eq!(rig.release_mod(HELD, HELD).code, 0);
    let error = rig.refuses_to_promote(HELD);
    assert!(error.contains("amml_version `26.73.0`"), "{error}");
    assert!(error.contains("@alaydriem/zoom 26.72.0"), "{error}");
}

#[test]
fn promote_stops_when_a_mod_left_the_allow_list() {
    let rig = Rig::staged();
    rig.hold_zoom(HELD, HELD);
    rig.hold_servers(HELD, HELD);
    fs::write(&rig.allow, ALLOW).unwrap();
    let error = rig.refuses_to_promote(HELD);
    assert!(error.contains("@alaydriem/servers is not in the allow list"), "{error}");
}

#[test]
fn promote_stops_when_a_mod_that_stays_held_cannot_be_in_the_preview() {
    let rig = Rig::staged();
    rig.hold_another_amml("26.73.0");
    rig.hold_zoom(HELD, HELD);
    rig.hold_servers("26.73.0", "26.73.0");
    fs::write(&rig.allow, ALLOW).unwrap();
    let error = rig.refuses_to_promote(HELD);
    assert!(error.contains("@alaydriem/servers"), "{error}");
}

#[test]
fn promote_of_a_public_amml_returns_10() {
    let rig = Rig::staged();
    assert_eq!(rig.promote(HELD).code, 0);
    let before = rig.snapshot();
    let output = rig.promote(HELD);
    assert_eq!(output.code, 10, "{}", output.stderr);
    assert_eq!(rig.snapshot(), before);
}

#[test]
fn promote_of_a_replaced_amml_is_refused() {
    let rig = Rig::staged();
    rig.hold_another_amml("26.72.1");
    assert_eq!(rig.promote("26.72.1").code, 0);
    let error = rig.refuses_to_promote(HELD);
    assert!(error.contains("26.72.0 is replaced by 26.72.1"), "{error}");
}

#[test]
fn promote_of_a_version_that_is_not_held_names_it() {
    let rig = Rig::staged();
    let error = rig.refuses_to_promote("26.74.0");
    assert!(error.contains("26.74.0 is not held"), "{error}");
}

#[test]
fn drop_held_removes_one_mod() {
    let rig = Rig::staged();
    rig.publish_zoom_with_icon(HELD, Some(&ZipFixture::png(128, 128, 2000)));
    assert_eq!(rig.release_mod(HELD, HELD).code, 0);
    rig.hold_zoom("26.72.1", HELD);
    let before = rig.public_snapshot();
    let mod_args = ["--namespace", "alaydriem", "--name", "zoom"];
    let output = rig.drop_held(HELD, &mod_args);
    assert_eq!(output.code, 0, "{}", output.stderr);
    assert_eq!(output.stdout, "removed @alaydriem/zoom 26.72.0\n");
    assert_eq!(rig.public_snapshot(), before);
    assert_eq!(rig.versions(PREVIEW_DOCUMENT), ["26.72.1"]);
    assert!(!rig.tree.join(HELD_ICON).exists());

    let before = rig.snapshot();
    let again = rig.drop_held(HELD, &mod_args);
    assert_eq!(again.code, 1);
    assert!(again.stderr.contains("@alaydriem/zoom 26.72.0 is not held"), "{}", again.stderr);
    assert_eq!(rig.snapshot(), before);

    assert_eq!(rig.promote(HELD).code, 0);
    assert_eq!(rig.versions(DOCUMENT), ["26.72.1"]);
}

#[test]
fn drop_held_amml_removes_and_lists_its_mods() {
    let rig = Rig::staged();
    rig.publish_zoom_with_icon(HELD, Some(&ZipFixture::png(128, 128, 2000)));
    assert_eq!(rig.release_mod(HELD, HELD).code, 0);
    rig.hold_servers(HELD, HELD);
    let before = rig.public_snapshot();
    let output = rig.drop_held(HELD, &[]);
    assert_eq!(output.code, 0, "{}", output.stderr);
    assert_eq!(
        output.stdout,
        "removed amml 26.72.0\nremoved @alaydriem/servers 26.72.0\nremoved @alaydriem/zoom 26.72.0\n"
    );
    assert_eq!(rig.public_snapshot(), before);
    assert_eq!(rig.amml_versions("preview/registry.json"), [PUBLIC]);
    assert!(rig.versions(PREVIEW_DOCUMENT).is_empty());
    assert!(!rig.tree.join(HELD_ICON).exists());

    let before = rig.snapshot();
    let again = rig.drop_held(HELD, &[]);
    assert_eq!(again.code, 1);
    assert!(again.stderr.contains("26.72.0 is not held"), "{}", again.stderr);
    assert_eq!(rig.snapshot(), before);
    let error = rig.refuses_to_promote(HELD);
    assert!(error.contains("26.72.0 is not held"), "{error}");
}

#[test]
fn drop_held_can_remove_the_entry_that_blocks_the_preview() {
    let rig = Rig::staged();
    rig.hold_servers(HELD, HELD);
    fs::write(&rig.allow, ALLOW).unwrap();
    let output = rig.drop_held(HELD, &["--namespace", "alaydriem", "--name", "servers"]);
    assert_eq!(output.code, 0, "{}", output.stderr);
    assert!(rig.held().mods.is_empty());
}

#[test]
fn drop_held_needs_both_the_namespace_and_the_name() {
    let rig = Rig::staged();
    let before = rig.snapshot();
    for half in [["--namespace", "alaydriem"], ["--name", "zoom"]] {
        assert_eq!(rig.drop_held(HELD, &half).code, 1);
    }
    assert_eq!(rig.snapshot(), before);
}

#[test]
fn drop_held_leaves_out_the_other_entries_that_cannot_be_in_the_preview() {
    let rig = Rig::staged();
    rig.publish_zoom("26.71.1", b"MZ");
    assert_eq!(rig.release_mod("26.71.1", PUBLIC).code, 0);
    rig.hold_zoom(HELD, HELD);
    rig.hold_zoom("26.72.1", HELD);
    fs::write(&rig.allow, "amml { repo = \"alaydriem/amml\" }\n").unwrap();
    let mod_args = ["--namespace", "alaydriem", "--name", "zoom"];
    let public = rig.public_snapshot();

    let first = rig.drop_held(HELD, &mod_args);
    assert_eq!(first.code, 0, "{}", first.stderr);
    assert_eq!(
        first.stdout,
        "removed @alaydriem/zoom 26.72.0\n\
         warning: @alaydriem/zoom 26.72.1: not in the preview: @alaydriem/zoom is not in the allow list\n"
    );
    assert_eq!(rig.held().mods.len(), 1);
    assert_eq!(rig.versions(PREVIEW_DOCUMENT), ["26.71.1"]);
    assert_eq!(rig.public_snapshot(), public);

    let second = rig.drop_held("26.72.1", &mod_args);
    assert_eq!(second.code, 0, "{}", second.stderr);
    assert_eq!(second.stdout, "removed @alaydriem/zoom 26.72.1\n");
    assert!(rig.held().mods.is_empty());

    let promoted = rig.promote(HELD);
    assert_eq!(promoted.code, 0, "{}", promoted.stderr);
}

#[test]
fn drop_held_warns_about_a_missing_icon_and_a_checksum_conflict() {
    let rig = Rig::staged();
    rig.publish_zoom_with_icon("26.72.1", Some(&ZipFixture::png(128, 128, 2000)));
    assert_eq!(rig.release_mod("26.72.1", HELD).code, 0);
    rig.hold_zoom(HELD, HELD);
    rig.hold_servers(HELD, HELD);
    // another build of a held version becomes public while the held list does not have it
    let file = rig.held();
    let mut without = file.clone();
    without.mods.retain(|entry| entry.release.version != HELD || entry.name != "zoom");
    HeldStore::new(&rig.tree).save(&without).unwrap();
    rig.publish_zoom(HELD, b"MZ-different-build");
    assert_eq!(rig.add_mod(HELD).code, 0);
    HeldStore::new(&rig.tree).save(&file).unwrap();
    fs::remove_file(rig.tree.join("preview/held-icons/@alaydriem/zoom-26.72.1.png")).unwrap();

    let output = rig.drop_held(HELD, &["--namespace", "alaydriem", "--name", "servers"]);
    assert_eq!(output.code, 0, "{}", output.stderr);
    let warnings: Vec<&str> = output.stdout.lines().filter(|line| line.starts_with("warning: ")).collect();
    assert_eq!(warnings.len(), 2, "{}", output.stdout);
    assert!(warnings[0].starts_with("warning: @alaydriem/zoom 26.72.0: "), "{}", output.stdout);
    assert!(warnings[0].contains("different SHA-256"), "{}", output.stdout);
    assert!(warnings[1].starts_with("warning: @alaydriem/zoom 26.72.1: "), "{}", output.stdout);
    assert!(warnings[1].contains("the held icon is missing"), "{}", output.stdout);
    assert_eq!(rig.held().mods.len(), 2);
    assert_eq!(rig.versions(PREVIEW_DOCUMENT), [HELD]);
}

#[test]
fn the_highest_of_two_promoted_versions_owns_the_icon_and_the_listing() {
    let rig = Rig::staged();
    let (low, high) = (ZipFixture::png(128, 128, 2000), ZipFixture::png(128, 128, 3000));
    for (version, summary, icon) in [("26.72.1", "The newer one.", &high), (HELD, "The older one.", &low)] {
        let manifest =
            ZipFixture::manifest("zoom", Some(version), Some("icon.png")).replace("Hold a key to zoom.", summary);
        let zip = ZipFixture::new()
            .file("@alaydriem/zoom/amml.hcl", manifest.as_bytes())
            .file("@alaydriem/zoom/icon.png", icon)
            .build();
        rig.source().put_release(REPO, version, &format!("zoom-{version}-windows-x64.zip"), &zip);
        assert_eq!(rig.release_mod(version, HELD).code, 0);
    }
    let output = rig.promote(HELD);
    assert_eq!(output.code, 0, "{}", output.stderr);
    assert_eq!(rig.versions(DOCUMENT), ["26.72.1", HELD]);
    assert_eq!(rig.document(DOCUMENT).unwrap().listing.summary, "The newer one.");
    assert_eq!(fs::read(rig.tree.join(PUBLIC_ICON)).unwrap(), high);
}

#[test]
fn promote_stops_when_a_held_icon_is_missing() {
    let rig = Rig::staged();
    rig.publish_zoom_with_icon(HELD, Some(&ZipFixture::png(128, 128, 2000)));
    assert_eq!(rig.release_mod(HELD, HELD).code, 0);
    fs::remove_file(rig.tree.join(HELD_ICON)).unwrap();
    let error = rig.refuses_to_promote(HELD);
    assert!(error.contains("@alaydriem/zoom 26.72.0: the held icon is missing"), "{error}");
}

#[test]
fn promote_stops_when_the_amml_is_older_than_every_kept_release() {
    let rig = Rig::staged();
    let path = rig.tree.join("registry.json");
    let mut root: RegistryRoot = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let template = root.amml.versions[0].clone();
    root.amml.versions = (0..50)
        .rev()
        .map(|patch| {
            let mut release = template.clone();
            release.version = format!("26.80.{patch}");
            release
        })
        .collect();
    fs::write(&path, serde_json::to_vec_pretty(&root).unwrap()).unwrap();
    let error = rig.refuses_to_promote(HELD);
    assert!(error.contains("26.72.0 is older than every kept AMML release"), "{error}");
}

#[test]
fn a_public_fix_goes_out_when_an_unrelated_held_mod_cannot_be_in_the_preview() {
    let rig = Rig::staged();
    rig.hold_servers(HELD, HELD);
    fs::write(&rig.allow, ALLOW).unwrap();
    let left_out =
        "warning: @alaydriem/servers 26.72.0: not in the preview: @alaydriem/servers is not in the allow list";

    rig.publish_zoom("26.71.1", b"MZ");
    let released = rig.release_mod("26.71.1", PUBLIC);
    assert_eq!(released.code, 0, "{}", released.stderr);
    assert!(released.stdout.lines().any(|line| line == left_out), "{}", released.stdout);

    rig.publish_zoom("26.71.2", b"MZ2");
    let added = rig.add_mod("26.71.2");
    assert_eq!(added.code, 0, "{}", added.stderr);
    assert!(added.stdout.lines().any(|line| line == left_out), "{}", added.stdout);

    assert_eq!(rig.versions(DOCUMENT), ["26.71.2", "26.71.1"]);
    assert_eq!(rig.versions(PREVIEW_DOCUMENT), ["26.71.2", "26.71.1"]);
    assert!(rig.versions("preview/mods/@alaydriem/servers.json").is_empty());
    assert_eq!(rig.held().mods[0].name, "servers");
    let error = rig.refuses_to_promote(HELD);
    assert!(error.contains("@alaydriem/servers"), "{error}");
}

#[test]
fn a_public_fix_is_compared_with_each_held_series_on_its_own() {
    let rig = Rig::staged();
    rig.hold_another_amml("26.73.0");
    rig.hold_zoom(HELD, HELD);
    rig.hold_zoom("26.73.0", "26.73.0");
    rig.publish_zoom("26.72.1", b"MZ");
    let output = rig.release_mod("26.72.1", PUBLIC);
    assert_eq!(output.code, 0, "{}", output.stderr);
    let warnings: Vec<&str> = output.stdout.lines().filter(|line| line.starts_with("warning: ")).collect();
    assert_eq!(warnings.len(), 1, "{}", output.stdout);
    assert!(warnings[0].starts_with(WARNING), "{}", output.stdout);
}
