use std::fs;

use crate::errors::RegistryError;
use crate::services::{
    AllowListReader, Clock, HeldStore, JsonText, PreviewBuilder, RegistryUpdater, StageRules, TreeBuilder, TreeStore,
};
use crate::structs::{CliOutput, HeldMod, PromoteArgs, RegistryContent, UpdateResult};

/// Makes a held AMML release public, together with the mods held for it.
pub struct Promoter;

impl Promoter {
    /// Every check runs and every byte of both trees is built before the first write.
    pub fn promote(args: PromoteArgs) -> Result<CliOutput, RegistryError> {
        let now = args.now.unwrap_or_else(Clock::now);
        let allow = AllowListReader::parse(&fs::read_to_string(&args.allow)?)?;
        let held_store = HeldStore::new(&args.tree);
        let held = held_store.load()?;
        let store = TreeStore::new(args.tree.clone());
        let repo = RegistryUpdater::authorize_amml(&allow, &args.repo)?.to_string();
        let mut content = PreviewBuilder::load_public(&store, &allow)?;
        let Some(promotion) = StageRules::plan_promotion(&held, &content.amml, &args.version)? else {
            return Ok(CliOutput::with_code(
                CliOutput::UNCHANGED,
                format!("amml {} is already listed\n", args.version),
            ));
        };
        Self::check_overtaken(&content, &promotion.mods)?;
        // unchanged here means the list has no room: the mods would be public without their AMML
        if RegistryUpdater::add_amml(&mut content.amml, &allow, &repo, promotion.amml)? == UpdateResult::Unchanged {
            return Err(RegistryError::Usage(format!("{} is older than every kept AMML release", args.version)));
        }
        for entry in &promotion.mods {
            Self::check_min_amml(entry, &content)?;
        }
        PreviewBuilder::add_mods(&mut content, &held_store, &allow, &promotion.mods)?;

        let mut documents = Vec::with_capacity(content.mods.len());
        let mut texts = Vec::with_capacity(content.mods.len());
        for document in content.mods.values_mut() {
            RegistryUpdater::sync_policy(document, &allow);
            texts.push(JsonText::pretty(document)?);
            documents.push(document.clone());
        }
        let public = TreeBuilder::build(&content.name, &now, &content.amml, &documents)?;
        let preview = PreviewBuilder::build(&args.tree, &allow, &promotion.held, &now, content.clone())?;

        for (document, bytes) in documents.iter().zip(&texts) {
            store.write_document(document, bytes)?;
        }
        for entry in &promotion.mods {
            match content.icons.get(&(entry.namespace.clone(), entry.name.clone())) {
                Some(icon) => store.write_icon(&entry.namespace, &entry.name, icon)?,
                None => store.remove_icon(&entry.namespace, &entry.name)?,
            }
        }
        store.write_tree(&public)?;
        PreviewBuilder::save(&args.tree, &preview)?;
        for entry in &promotion.mods {
            held_store.remove_icon(entry)?;
        }

        let mut lines = format!("promoted amml {}\n", args.version);
        for version in &promotion.dropped {
            lines.push_str(&format!("dropped amml {version}\n"));
        }
        for entry in &promotion.mods {
            lines.push_str(&format!("promoted {} {}\n", entry.id(), entry.release.version));
        }
        Ok(CliOutput::with_code(CliOutput::CHANGED, lines))
    }

    // a public fix above the newest held release would hide it from every user
    fn check_overtaken(public: &RegistryContent, mods: &[HeldMod]) -> Result<(), RegistryError> {
        for entry in mods {
            let id = entry.id();
            let listed = public.mods.get(&(entry.namespace.clone(), entry.name.clone()));
            if let Some(&(held, newest)) = StageRules::overtaken(mods, listed, &id)?.first() {
                return Err(RegistryError::Overtaken { id, held: held.to_string(), public: newest.to_string() });
            }
        }
        Ok(())
    }

    // the refusal names the mod, so the operator knows what to remove or release again
    fn check_min_amml(entry: &HeldMod, content: &RegistryContent) -> Result<(), RegistryError> {
        RegistryUpdater::check_min_amml(&entry.release, Some(&content.amml)).map_err(|error| match error {
            RegistryError::MinAmml { got, reason } => RegistryError::MinAmml {
                got,
                reason: format!("{} {} needs it, and {reason}", entry.id(), entry.release.version),
            },
            other => other,
        })
    }
}
