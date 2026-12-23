use std::fs;
use std::path::{Path, PathBuf};

use amml_registry::{CliOutput, RegistryCli};
use tempfile::TempDir;

use crate::support::{DirReleaseSource, Samples, ZipFixture};

pub const ALLOW: &str = "amml { repo = \"alaydriem/amml\" }\n\nmod \"alaydriem\" \"zoom\" {\n  repo    = \"alaydriem/amml-zoom\"\n  default = true\n}\n";
pub const REPO: &str = "alaydriem/amml-zoom";

/// A registry tree, an allow list and a folder of releases, driven through the command line.
pub struct Rig {
    pub _dir: TempDir,
    releases: PathBuf,
    pub tree: PathBuf,
    pub allow: PathBuf,
}

impl Rig {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let releases = dir.path().join("releases");
        let tree = dir.path().join("tree");
        let allow = dir.path().join("mods.hcl");
        fs::create_dir_all(&tree).unwrap();
        fs::write(&allow, ALLOW).unwrap();
        Self { _dir: dir, releases, tree, allow }
    }

    pub fn source(&self) -> DirReleaseSource {
        DirReleaseSource::new(self.releases.clone())
    }

    pub fn publish_zoom(&self, version: &str, extra_file: &[u8]) {
        let manifest = ZipFixture::manifest("zoom", Some(version), None);
        let zip = ZipFixture::new()
            .file("@alaydriem/zoom/amml.hcl", manifest.as_bytes())
            .file("@alaydriem/zoom/alaydriem_zoom.dll", extra_file)
            .build();
        let asset = format!("zoom-{version}-windows-x64.zip");
        self.source().put_release(REPO, version, &asset, &zip);
    }

    pub fn publish_zoom_with_icon(&self, version: &str, icon: Option<&[u8]>) {
        let manifest = ZipFixture::manifest("zoom", Some(version), icon.map(|_| "icon.png"));
        let mut zip = ZipFixture::new().file("@alaydriem/zoom/amml.hcl", manifest.as_bytes());
        if let Some(bytes) = icon {
            zip = zip.file("@alaydriem/zoom/icon.png", bytes);
        }
        let asset = format!("zoom-{version}-windows-x64.zip");
        self.source().put_release(REPO, version, &asset, &zip.build());
    }

    pub fn run(&self, args: &[&str]) -> CliOutput {
        let mut full = vec!["amml-registry".to_string()];
        full.extend(args.iter().map(|arg| arg.to_string()));
        RegistryCli::new(self.source()).run(&full)
    }

    pub fn add_mod(&self, version: &str) -> CliOutput {
        self.run(&[
            "add-mod",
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
            "--now",
            Samples::NOW,
        ])
    }

    pub fn snapshot(&self) -> Vec<(PathBuf, Vec<u8>)> {
        let mut files = Vec::new();
        Self::collect(&self.tree, &mut files);
        files.sort();
        files
    }

    pub fn public_snapshot(&self) -> Vec<(PathBuf, Vec<u8>)> {
        let mut files = self.snapshot();
        files.retain(|(path, _)| !path.starts_with(self.tree.join("preview")));
        files
    }

    fn collect(dir: &Path, out: &mut Vec<(PathBuf, Vec<u8>)>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                Self::collect(&path, out);
            } else {
                let bytes = fs::read(&path).unwrap();
                out.push((path, bytes));
            }
        }
    }
}
