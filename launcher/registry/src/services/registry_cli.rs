use std::fs;

use clap::Parser;

use crate::errors::RegistryError;
use crate::services::{ListingCheck, ManifestReader, Promoter, ReleaseSource, StagedReleases, TagNamer};
use crate::structs::{CliArgs, CliOutput, Command, LintManifestArgs, NextTagArgs};

/// The `amml-registry` command line. `main` only parses the process arguments and calls `run`.
pub struct RegistryCli<S: ReleaseSource> {
    releases: StagedReleases<S>,
}

impl<S: ReleaseSource> RegistryCli<S> {
    pub fn new(source: S) -> Self {
        Self { releases: StagedReleases::new(source) }
    }

    /// `args[0]` is the program name.
    pub fn run(&self, args: &[String]) -> CliOutput {
        let parsed = match CliArgs::try_parse_from(args) {
            Ok(parsed) => parsed,
            Err(error) if error.use_stderr() => return CliOutput::failure(error.to_string().trim_end()),
            Err(error) => return CliOutput::with_code(CliOutput::CHANGED, error.to_string()),
        };
        match self.dispatch(parsed.command) {
            Ok(output) => output,
            Err(error) => CliOutput::failure(&error.to_string()),
        }
    }

    fn dispatch(&self, command: Command) -> Result<CliOutput, RegistryError> {
        match command {
            Command::AddMod(args) => self.releases.add_mod(args),
            Command::AddAmml(args) => self.releases.add_amml(args),
            Command::HoldAmml(args) => self.releases.hold_amml(args),
            Command::ReleaseMod(args) => self.releases.release_mod(args),
            Command::Promote(args) => Promoter::promote(args),
            Command::DropHeld(args) => StagedReleases::<S>::drop_held(args),
            Command::NextTag(args) => Self::next_tag(args),
            Command::LintManifest(args) => Self::lint_manifest(args),
            Command::BuildTree(args) => StagedReleases::<S>::build_tree(args),
        }
    }

    fn next_tag(args: NextTagArgs) -> Result<CliOutput, RegistryError> {
        let tag = TagNamer::next(&args.date, &args.existing)?;
        Ok(CliOutput::with_code(CliOutput::CHANGED, format!("{tag}\n")))
    }

    fn lint_manifest(args: LintManifestArgs) -> Result<CliOutput, RegistryError> {
        let text = fs::read_to_string(&args.manifest)?;
        let manifest = ManifestReader::parse(&text)?;
        ManifestReader::check_floor(&manifest)?;
        let listing = manifest.listing.ok_or_else(|| RegistryError::Listing {
            field: "listing",
            reason: "the amml.hcl has no listing block".to_string(),
        })?;
        ListingCheck::check(&listing)?;
        for (field, expected, got) in
            [("namespace", &args.namespace, &manifest.namespace), ("name", &args.name, &manifest.name)]
        {
            if let Some(expected) = expected
                && expected != got
            {
                return Err(RegistryError::ManifestMismatch { field, expected: expected.clone(), got: got.clone() });
            }
        }
        if let Some(version) = &args.version
            && &manifest.version != version
        {
            return Err(RegistryError::ManifestMismatch {
                field: "version",
                expected: version.clone(),
                got: manifest.version,
            });
        }
        if let Some(icon) = &listing.icon {
            let folder = args.manifest.parent().map(|parent| parent.to_path_buf()).unwrap_or_default();
            let bytes = fs::read(folder.join(icon)).map_err(|_| RegistryError::Listing {
                field: "icon",
                reason: format!("`{icon}` is not in the mod folder"),
            })?;
            ListingCheck::check_icon(&bytes)?;
        }
        Ok(CliOutput::with_code(CliOutput::CHANGED, format!("ok: @{}/{}\n", manifest.namespace, manifest.name)))
    }
}
