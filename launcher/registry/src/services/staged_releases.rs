use std::fs;
use std::path::Path;

use crate::errors::RegistryError;
use crate::services::{
    AllowListReader, Clock, HeldStore, JsonText, PreviewBuilder, RegistryUpdater, ReleaseSource, ReleaseVerifier,
    StageRules, TreeBuilder, TreeStore,
};
use crate::structs::{
    AddAmmlArgs, AddModArgs, AllowList, AmmlSection, AmmlState, BuildTreeArgs, CliOutput, DropHeldArgs, HeldFile,
    HeldMod, ModDocument, ReleaseModArgs, UpdateResult,
};

/// The commands that put a release in the public tree or hold it for the preview.
pub struct StagedReleases<S: ReleaseSource> {
    verifier: ReleaseVerifier<S>,
}

impl<S: ReleaseSource> StagedReleases<S> {
    pub fn new(source: S) -> Self {
        Self { verifier: ReleaseVerifier::new(source) }
    }

    /// Publishes a mod release. A held entry of the same release goes, because it is public now.
    pub fn add_mod(&self, args: AddModArgs) -> Result<CliOutput, RegistryError> {
        let now = args.now.unwrap_or_else(Clock::now);
        let allow = Self::read_allow(&args.allow)?;
        // the allow list is checked before any download, and its repo spelling is the one that is stored
        let repo = RegistryUpdater::authorize_mod(&allow, &args.repo, &args.namespace, &args.name)?.repo.clone();
        let held_store = HeldStore::new(&args.tree);
        let mut held = held_store.load()?;
        let store = TreeStore::new(args.tree);
        let mut document = store.load_document(&args.namespace, &args.name)?;
        let verified = self.verifier.check_mod(&repo, &args.namespace, &args.name, &args.version, &now)?;
        // a mod that needs a newer AMML than any listed one would be unusable for every user
        RegistryUpdater::check_min_amml(&verified.release, store.load_root()?.as_ref().map(|root| &root.amml))?;
        let (sha256, asset) = (verified.release.sha256.clone(), verified.release.asset.clone());
        let waiting = held.mods.iter().position(|entry| {
            entry.namespace == args.namespace && entry.name == args.name && entry.release.version == args.version
        });
        if let Some(index) = waiting
            && !held.mods[index].release.sha256.eq_ignore_ascii_case(&sha256)
        {
            return Err(RegistryError::HeldConflict { id: held.mods[index].id(), version: args.version });
        }
        let result = RegistryUpdater::add_mod(
            &mut document,
            &allow,
            &repo,
            &args.namespace,
            &args.name,
            verified.release,
            &verified.listing,
        )?;
        let id = format!("@{}/{}", args.namespace, args.name);
        // an unchanged result can also mean the release is too old to be kept, so it is not public then
        let listed =
            document.iter().flat_map(|document| &document.versions).any(|release| release.version == args.version);
        let released = waiting.filter(|_| listed).map(|index| held.mods.remove(index));
        if result == UpdateResult::Unchanged {
            let Some(entry) = released else {
                return Ok(CliOutput::with_code(
                    CliOutput::UNCHANGED,
                    format!("{id} {} is already listed\n", args.version),
                ));
            };
            // the release is public already, so only the preview changes
            let left_out = PreviewBuilder::write_what_fits(store.root(), &allow, &held, Some(&now))?;
            held_store.remove_icon(&entry)?;
            let warnings = Self::warning_lines(left_out) + &Self::overtaken(&held, document.as_ref(), &id)?;
            return Ok(CliOutput::with_code(
                CliOutput::CHANGED,
                format!(
                    "removed the held entry of {id} {}, which is already public\nsha256 {sha256}\nasset {asset}\n{warnings}",
                    args.version
                ),
            ));
        }
        if let Some(document) = &document {
            store.write_document(document, &JsonText::pretty(document)?)?;
            // only the newest release owns the listing, so an older backfill keeps the current icon
            if result == UpdateResult::Added {
                match &verified.icon {
                    Some(icon) => store.write_icon(&args.namespace, &args.name, icon)?,
                    None => store.remove_icon(&args.namespace, &args.name)?,
                }
            }
        }
        Self::rebuild(&store, &allow, TreeBuilder::DEFAULT_NAME, Some(&now))?;
        // a public release does not wait for a held mod that cannot be in the preview
        let left_out = PreviewBuilder::write_what_fits(store.root(), &allow, &held, Some(&now))?;
        if let Some(entry) = &released {
            held_store.remove_icon(entry)?;
        }
        let warnings = Self::warning_lines(left_out) + &Self::overtaken(&held, document.as_ref(), &id)?;
        Ok(CliOutput::with_code(
            CliOutput::CHANGED,
            format!("added {id} {}\nsha256 {sha256}\nasset {asset}\n{warnings}", args.version),
        ))
    }

    /// Publishes an AMML release. A held or replaced version is refused.
    pub fn add_amml(&self, args: AddAmmlArgs) -> Result<CliOutput, RegistryError> {
        let now = args.now.unwrap_or_else(Clock::now);
        let allow = Self::read_allow(&args.allow)?;
        let held = HeldStore::new(&args.tree).load()?;
        let store = TreeStore::new(args.tree);
        let mut section = Self::public_amml(&store, &allow)?;
        let repo = RegistryUpdater::authorize_amml(&allow, &args.repo)?.to_string();
        if let Some(by) = held.replaced.get(&args.version) {
            return Err(RegistryError::Superseded { version: args.version, by: by.clone() });
        }
        if held.amml.iter().any(|known| known.version == args.version) {
            return Err(RegistryError::Usage(format!("AMML {} is held: only a promote makes it public", args.version)));
        }
        let release = self.verifier.check_amml(&repo, &args.version, args.api_version, &args.game_versions)?;
        let (sha256, asset) = (release.sha256.clone(), release.asset.clone());
        let result = RegistryUpdater::add_amml(&mut section, &allow, &repo, release)?;
        if result == UpdateResult::Unchanged {
            return Ok(CliOutput::with_code(
                CliOutput::UNCHANGED,
                format!("amml {} is already listed\n", args.version),
            ));
        }
        let name = store.load_root()?.map(|root| root.name).unwrap_or_else(|| TreeBuilder::DEFAULT_NAME.to_string());
        let documents = store.load_documents()?;
        let tree = TreeBuilder::build(&name, &now, &section, &documents)?;
        store.write_tree(&tree)?;
        PreviewBuilder::write(store.root(), &allow, &held, Some(&now))?;
        Ok(CliOutput::with_code(
            CliOutput::CHANGED,
            format!("added amml {}\nsha256 {sha256}\nasset {asset}\n", args.version),
        ))
    }

    /// Holds an AMML release: only the preview lists it.
    pub fn hold_amml(&self, args: AddAmmlArgs) -> Result<CliOutput, RegistryError> {
        let now = args.now.unwrap_or_else(Clock::now);
        let allow = Self::read_allow(&args.allow)?;
        let mut held = HeldStore::new(&args.tree).load()?;
        let store = TreeStore::new(args.tree);
        let section = Self::public_amml(&store, &allow)?;
        let repo = RegistryUpdater::authorize_amml(&allow, &args.repo)?.to_string();
        let release = self.verifier.check_amml(&repo, &args.version, args.api_version, &args.game_versions)?;
        let (sha256, asset) = (release.sha256.clone(), release.asset.clone());
        let waiting = held.amml.iter().any(|known| known.version == args.version);
        let result = StageRules::hold_amml(&mut held, &section, release)
            .map_err(|error| Self::name_held(error, waiting, "AMML"))?;
        if result == UpdateResult::Unchanged {
            return Ok(CliOutput::with_code(
                CliOutput::UNCHANGED,
                format!("amml {} is already held or listed\n", args.version),
            ));
        }
        PreviewBuilder::write(store.root(), &allow, &held, Some(&now))?;
        Ok(CliOutput::with_code(
            CliOutput::CHANGED,
            format!("held amml {}\nsha256 {sha256}\nasset {asset}\n", args.version),
        ))
    }

    /// Publishes a mod built against a public AMML, and holds one built against a held AMML.
    pub fn release_mod(&self, args: ReleaseModArgs) -> Result<CliOutput, RegistryError> {
        let ReleaseModArgs { release: args, amml } = args;
        let allow = Self::read_allow(&args.allow)?;
        RegistryUpdater::authorize_mod(&allow, &args.repo, &args.namespace, &args.name)?;
        let held = HeldStore::new(&args.tree).load()?;
        let section = Self::public_amml(&TreeStore::new(args.tree.clone()), &allow)?;
        match StageRules::resolve(&held, &section, &amml)? {
            AmmlState::Public(_) => {
                let waiting = held.mods.iter().find(|entry| {
                    entry.namespace == args.namespace
                        && entry.name == args.name
                        && entry.release.version == args.version
                });
                match waiting {
                    Some(entry) => Err(RegistryError::HeldRelease { id: entry.id(), version: args.version }),
                    None => self.add_mod(args),
                }
            }
            AmmlState::Held(version) => self.hold_mod(args, &allow, held, section, version),
        }
    }

    pub fn build_tree(args: BuildTreeArgs) -> Result<CliOutput, RegistryError> {
        let held = HeldStore::new(&args.tree).load()?;
        // without the allow list the held mods cannot be put in the preview
        if args.allow.is_none() && !held.mods.is_empty() {
            return Err(RegistryError::Usage("mods are held: give --allow".to_string()));
        }
        let store = TreeStore::new(args.tree);
        let allow = match &args.allow {
            Some(path) => Some(Self::read_allow(path)?),
            None => None,
        };
        let allow = allow.unwrap_or(AllowList { amml_repo: String::new(), mods: Vec::new() });
        Self::rebuild(&store, &allow, &args.name, args.published.as_deref())?;
        PreviewBuilder::write(store.root(), &allow, &held, args.published.as_deref())?;
        Ok(CliOutput::with_code(CliOutput::CHANGED, "tree rebuilt\n".to_string()))
    }

    /// Removes a held release, so no promote can make it public.
    pub fn drop_held(args: DropHeldArgs) -> Result<CliOutput, RegistryError> {
        let now = args.now.unwrap_or_else(Clock::now);
        let allow = Self::read_allow(&args.allow)?;
        let held_store = HeldStore::new(&args.tree);
        let mut held = held_store.load()?;
        let mut lines = String::new();
        let removed = match (&args.namespace, &args.name) {
            (Some(namespace), Some(name)) => vec![StageRules::drop_mod(&mut held, namespace, name, &args.version)?],
            (None, None) => {
                let mods = StageRules::drop_amml(&mut held, &args.version)?;
                lines.push_str(&format!("removed amml {}\n", args.version));
                mods
            }
            _ => return Err(RegistryError::Usage("give both --namespace and --name, or neither".to_string())),
        };
        // the entry is gone before the preview is built, so an entry that blocks the preview can be removed
        // another entry that cannot be in the preview must not stop the removal of this one
        let warnings = PreviewBuilder::write_what_fits(&args.tree, &allow, &held, Some(&now))?;
        for entry in &removed {
            held_store.remove_icon(entry)?;
            lines.push_str(&format!("removed {} {}\n", entry.id(), entry.release.version));
        }
        for warning in warnings {
            lines.push_str(&format!("{warning}\n"));
        }
        Ok(CliOutput::with_code(CliOutput::CHANGED, lines))
    }

    fn hold_mod(
        &self,
        args: AddModArgs,
        allow: &AllowList,
        mut held: HeldFile,
        mut section: AmmlSection,
        amml: String,
    ) -> Result<CliOutput, RegistryError> {
        let now = args.now.unwrap_or_else(Clock::now);
        let repo = RegistryUpdater::authorize_mod(allow, &args.repo, &args.namespace, &args.name)?.repo.clone();
        let held_store = HeldStore::new(&args.tree);
        let store = TreeStore::new(args.tree);
        let document = store.load_document(&args.namespace, &args.name)?;
        let verified = self.verifier.check_mod(&repo, &args.namespace, &args.name, &args.version, &now)?;
        // the preview lists the held AMML releases too, so the mod may need one of them
        section.versions.extend(held.amml.iter().cloned());
        RegistryUpdater::check_min_amml(&verified.release, Some(&section))?;
        let (sha256, asset) = (verified.release.sha256.clone(), verified.release.asset.clone());
        let entry = HeldMod {
            namespace: args.namespace,
            name: args.name,
            amml,
            release: verified.release,
            listing: verified.listing,
        };
        let id = entry.id();
        let waiting = held.mods.iter().any(|known| known.id() == id && known.release.version == args.version);
        let result = StageRules::hold_mod(&mut held, document.as_ref(), entry.clone())
            .map_err(|error| Self::name_held(error, waiting, &id))?;
        if result == UpdateResult::Unchanged {
            return Ok(CliOutput::with_code(
                CliOutput::UNCHANGED,
                format!("{id} {} is already held or listed\n", args.version),
            ));
        }
        // the preview reads the icon from the held store, so it is stored first
        if let Some(icon) = &verified.icon {
            held_store.write_icon(&entry, icon)?;
        }
        PreviewBuilder::write(store.root(), allow, &held, Some(&now))?;
        let warnings = Self::overtaken(&held, document.as_ref(), &id)?;
        Ok(CliOutput::with_code(
            CliOutput::CHANGED,
            format!("held {id} {} for amml {}\nsha256 {sha256}\nasset {asset}\n{warnings}", args.version, entry.amml),
        ))
    }

    // a checksum conflict with a held release says so, and names what is held
    fn name_held(error: RegistryError, waiting: bool, id: &str) -> RegistryError {
        match error {
            RegistryError::Conflict { version } if waiting => {
                RegistryError::HeldConflict { id: id.to_string(), version }
            }
            other => other,
        }
    }

    // a warning for each held series that a public version hides
    fn overtaken(held: &HeldFile, document: Option<&ModDocument>, id: &str) -> Result<String, RegistryError> {
        Ok(StageRules::overtaken(&held.mods, document, id)?
            .into_iter()
            .map(|(version, public)| {
                format!(
                    "warning: {id}: held version {version} is lower than public version {public}: release the held mod \
                     again with a higher version, or remove it\n"
                )
            })
            .collect())
    }

    fn warning_lines(warnings: Vec<String>) -> String {
        warnings.into_iter().map(|warning| warning + "\n").collect()
    }

    // the public AMML section, empty for a registry without registry.json
    fn public_amml(store: &TreeStore, allow: &AllowList) -> Result<AmmlSection, RegistryError> {
        Ok(match store.load_root()? {
            Some(root) => root.amml,
            None => AmmlSection { repo: allow.amml_repo.clone(), versions: Vec::new() },
        })
    }

    // regenerates the public derived files; `published` replaces the old time only when given
    fn rebuild(store: &TreeStore, allow: &AllowList, name: &str, published: Option<&str>) -> Result<(), RegistryError> {
        let root = store.load_root()?;
        let (name, old_published, amml) = match root {
            Some(root) => (root.name, root.published, root.amml),
            None => (
                name.to_string(),
                published.map(str::to_string).unwrap_or_else(Clock::now),
                AmmlSection { repo: allow.amml_repo.clone(), versions: Vec::new() },
            ),
        };
        let mut documents = store.load_documents()?;
        for document in &mut documents {
            RegistryUpdater::sync_policy(document, allow);
            store.write_document(document, &JsonText::pretty(document)?)?;
        }
        let tree = TreeBuilder::build(&name, published.unwrap_or(&old_published), &amml, &documents)?;
        store.write_tree(&tree)
    }

    fn read_allow(path: &Path) -> Result<AllowList, RegistryError> {
        AllowListReader::parse(&fs::read_to_string(path)?)
    }
}
