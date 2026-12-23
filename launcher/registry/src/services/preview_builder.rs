use std::collections::BTreeMap;
use std::path::Path;

use crate::errors::RegistryError;
use crate::services::{Clock, HeldStore, JsonText, RegistryUpdater, TreeBuilder, TreeStore};
use crate::structs::{
    AllowList, AmmlRelease, AmmlSection, HeldFile, HeldMod, PreviewTree, RegistryContent, ReleaseVersion, UpdateResult,
};

/// Derives `preview/`: the public tree plus the held releases.
pub struct PreviewBuilder;

impl PreviewBuilder {
    /// Writes `preview/held.json` and replaces the derived files. Nothing is written when the build fails.
    /// The publish time is `published`, else the one of the old preview, else the public one.
    pub fn write(
        tree: &Path,
        allow: &AllowList,
        held: &HeldFile,
        published: Option<&str>,
    ) -> Result<(), RegistryError> {
        Self::replace(tree, allow, held, published, None)
    }

    /// As `write`, but a held mod that cannot be in the preview is left out of it and stays held.
    /// Returns one warning line for each.
    pub fn write_what_fits(
        tree: &Path,
        allow: &AllowList,
        held: &HeldFile,
        published: Option<&str>,
    ) -> Result<Vec<String>, RegistryError> {
        let mut warnings = Vec::new();
        Self::replace(tree, allow, held, published, Some(&mut warnings))?;
        Ok(warnings)
    }

    fn replace(
        tree: &Path,
        allow: &AllowList,
        held: &HeldFile,
        published: Option<&str>,
        left_out: Option<&mut Vec<String>>,
    ) -> Result<(), RegistryError> {
        let public = TreeStore::new(tree.to_path_buf());
        let root = public.load_root()?;
        // the old preview is read only when it is needed, so a damaged derived file can be replaced
        let published = match published {
            Some(published) => published.to_string(),
            None => match (TreeStore::new(tree.join(HeldStore::FOLDER)).load_root()?, root) {
                (Some(old), _) => old.published,
                (None, Some(root)) => root.published,
                (None, None) => Clock::now(),
            },
        };
        let content = Self::load_public(&public, allow)?;
        Self::save(tree, &Self::assemble(tree, allow, held, &published, content, left_out)?)
    }

    /// The content of the public tree as it is on disk.
    pub fn load_public(public: &TreeStore, allow: &AllowList) -> Result<RegistryContent, RegistryError> {
        let (name, amml) = match public.load_root()? {
            Some(root) => (root.name, root.amml),
            None => (
                TreeBuilder::DEFAULT_NAME.to_string(),
                AmmlSection { repo: allow.amml_repo.clone(), versions: Vec::new() },
            ),
        };
        let mut mods = BTreeMap::new();
        let mut icons = BTreeMap::new();
        for document in public.load_documents()? {
            let key = (document.namespace.clone(), document.name.clone());
            if let Some(icon) = public.read_icon(&document.namespace, &document.name)? {
                icons.insert(key.clone(), icon);
            }
            mods.insert(key, document);
        }
        Ok(RegistryContent { name, amml, mods, icons })
    }

    /// Builds the preview of `public` without a write. Held icons are the only files it reads.
    pub fn build(
        tree: &Path,
        allow: &AllowList,
        held: &HeldFile,
        published: &str,
        public: RegistryContent,
    ) -> Result<PreviewTree, RegistryError> {
        Self::assemble(tree, allow, held, published, public, None)
    }

    // a held mod that cannot be added is an error, unless `left_out` collects it
    fn assemble(
        tree: &Path,
        allow: &AllowList,
        held: &HeldFile,
        published: &str,
        public: RegistryContent,
        left_out: Option<&mut Vec<String>>,
    ) -> Result<PreviewTree, RegistryError> {
        let mut content = public;
        Self::add_amml(&mut content.amml, &held.amml)?;
        Self::add_each(&mut content, &HeldStore::new(tree), allow, &held.mods, left_out)?;
        let documents: Vec<_> = content.mods.into_values().collect();
        let derived = TreeBuilder::build(&content.name, published, &content.amml, &documents)?;
        let mut texts = Vec::with_capacity(documents.len());
        for document in documents {
            let text = JsonText::pretty(&document)?;
            texts.push((document, text));
        }
        Ok(PreviewTree { held: held.clone(), documents: texts, icons: content.icons, derived })
    }

    /// Writes a built preview.
    pub fn save(tree: &Path, built: &PreviewTree) -> Result<(), RegistryError> {
        let preview = TreeStore::new(tree.join(HeldStore::FOLDER));
        HeldStore::new(tree).save(&built.held)?;
        preview.clear_derived()?;
        for (document, bytes) in &built.documents {
            preview.write_document(document, bytes)?;
        }
        for ((namespace, name), bytes) in &built.icons {
            preview.write_icon(namespace, name, bytes)?;
        }
        preview.write_tree(&built.derived)
    }

    // adds held AMML releases to an AMML section
    fn add_amml(section: &mut AmmlSection, releases: &[AmmlRelease]) -> Result<(), RegistryError> {
        // the held releases come from the repo of the section, which must stay as it is
        let repo = section.repo.clone();
        let policy = AllowList { amml_repo: repo.clone(), mods: Vec::new() };
        for release in releases {
            RegistryUpdater::add_amml(section, &policy, &repo, release.clone())?;
        }
        Ok(())
    }

    /// Adds held mod releases, with their listings and icons.
    pub fn add_mods(
        content: &mut RegistryContent,
        store: &HeldStore,
        allow: &AllowList,
        mods: &[HeldMod],
    ) -> Result<(), RegistryError> {
        Self::add_each(content, store, allow, mods, None)
    }

    fn add_each(
        content: &mut RegistryContent,
        store: &HeldStore,
        allow: &AllowList,
        mods: &[HeldMod],
        mut left_out: Option<&mut Vec<String>>,
    ) -> Result<(), RegistryError> {
        let mut rising: Vec<(ReleaseVersion, &HeldMod)> = Vec::with_capacity(mods.len());
        for entry in mods {
            rising.push((ReleaseVersion::parse(&entry.release.version)?, entry));
        }
        rising.sort_by_key(|(version, _)| *version);

        for (_, entry) in rising {
            let Err(error) = Self::add_one(content, store, allow, entry) else {
                continue;
            };
            match (&mut left_out, &error) {
                (
                    Some(warnings),
                    RegistryError::NotAllowed(_) | RegistryError::HeldConflict { .. } | RegistryError::BadTree(_),
                ) => warnings.push(format!(
                    "warning: {} {}: not in the preview: {error}",
                    entry.id(),
                    entry.release.version
                )),
                _ => return Err(error),
            }
        }
        Ok(())
    }

    // `content` does not change when this fails
    fn add_one(
        content: &mut RegistryContent,
        store: &HeldStore,
        allow: &AllowList,
        entry: &HeldMod,
    ) -> Result<(), RegistryError> {
        let allowed = allow.find(&entry.namespace, &entry.name).ok_or_else(|| RegistryError::NotAllowed(entry.id()))?;
        let key = (entry.namespace.clone(), entry.name.clone());
        let mut document = content.mods.get(&key).cloned();
        let result = RegistryUpdater::add_mod(
            &mut document,
            allow,
            &allowed.repo,
            &entry.namespace,
            &entry.name,
            entry.release.clone(),
            &entry.listing,
        )
        .map_err(|error| match error {
            RegistryError::Conflict { version } => RegistryError::HeldConflict { id: entry.id(), version },
            other => other,
        })?;
        // only the newest release owns the icon
        if result == UpdateResult::Added {
            if entry.listing.icon.is_some() {
                let icon = store.read_icon(entry)?.ok_or_else(|| {
                    RegistryError::BadTree(format!(
                        "{} {}: the held icon is missing",
                        entry.id(),
                        entry.release.version
                    ))
                })?;
                content.icons.insert(key.clone(), icon);
            } else {
                content.icons.remove(&key);
            }
        }
        if let Some(document) = document {
            content.mods.insert(key, document);
        }
        Ok(())
    }
}
