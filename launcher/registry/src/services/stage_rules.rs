use std::cmp::Reverse;

use crate::errors::RegistryError;
use crate::services::RegistryUpdater;
use crate::structs::{
    AmmlRelease, AmmlSection, AmmlState, HeldFile, HeldMod, ModDocument, ModRelease, Promotion, ReleaseVersion,
    UpdateResult,
};

/// The rules of held releases: what is held, what an approval makes public and what can be removed.
pub struct StageRules;

impl StageRules {
    pub fn resolve(held: &HeldFile, public: &AmmlSection, tag: &str) -> Result<AmmlState, RegistryError> {
        let unknown = |reason: &str| RegistryError::UnknownAmml { got: tag.to_string(), reason: reason.to_string() };
        ReleaseVersion::parse(tag).map_err(|_| unknown("it is not a MAJOR.MINOR.PATCH version"))?;
        // A version that was replaced is never listed or held, so its replacement answers for it.
        let version = held.replaced.get(tag).map_or(tag, String::as_str);
        if public.versions.iter().any(|known| known.version == version) {
            return Ok(AmmlState::Public(version.to_string()));
        }
        if held.amml.iter().any(|known| known.version == version) {
            return Ok(AmmlState::Held(version.to_string()));
        }
        Err(unknown("it is not a public or held AMML release"))
    }

    pub fn hold_amml(
        held: &mut HeldFile,
        public: &AmmlSection,
        release: AmmlRelease,
    ) -> Result<UpdateResult, RegistryError> {
        let version = ReleaseVersion::parse(&release.version)?;
        if let Some(known) = public.versions.iter().chain(&held.amml).find(|known| known.version == release.version) {
            return RegistryUpdater::duplicate(&known.sha256, &release.sha256, &release.version);
        }
        Self::check_not_superseded(public, version, &release.version)?;

        let mut keyed = vec![(version, release)];
        for known in &held.amml {
            keyed.push((ReleaseVersion::parse(&known.version)?, known.clone()));
        }
        keyed.sort_by_key(|entry| Reverse(entry.0));
        held.amml = keyed.into_iter().map(|(_, release)| release).collect();
        Ok(UpdateResult::Added)
    }

    pub fn hold_mod(
        held: &mut HeldFile,
        document: Option<&ModDocument>,
        entry: HeldMod,
    ) -> Result<UpdateResult, RegistryError> {
        let version = ReleaseVersion::parse(&entry.release.version)?;
        let listed = document.into_iter().flat_map(|document| &document.versions);
        let waiting = held
            .mods
            .iter()
            .filter(|other| other.namespace == entry.namespace && other.name == entry.name)
            .map(|other| &other.release);
        if let Some(known) = listed.chain(waiting).find(|known| known.version == entry.release.version) {
            return RegistryUpdater::duplicate(&known.sha256, &entry.release.sha256, &entry.release.version);
        }

        let mut keyed = vec![((entry.id(), Reverse(version)), entry)];
        for other in &held.mods {
            let parsed = ReleaseVersion::parse(&other.release.version)?;
            keyed.push(((other.id(), Reverse(parsed)), other.clone()));
        }
        keyed.sort_by(|left, right| left.0.cmp(&right.0));
        held.mods = keyed.into_iter().map(|(_, held_mod)| held_mod).collect();
        Ok(UpdateResult::Added)
    }

    /// `None` means the version is already public. Older held releases of the same series go with it.
    pub fn plan_promotion(
        held: &HeldFile,
        public: &AmmlSection,
        version: &str,
    ) -> Result<Option<Promotion>, RegistryError> {
        if public.versions.iter().any(|known| known.version == version) {
            return Ok(None);
        }
        if let Some(by) = held.replaced.get(version) {
            return Err(RegistryError::Superseded { version: version.to_string(), by: by.clone() });
        }
        let amml = held
            .amml
            .iter()
            .find(|known| known.version == version)
            .ok_or_else(|| RegistryError::NotHeld(version.to_string()))?;
        let wanted = ReleaseVersion::parse(version)?;
        Self::check_not_superseded(public, wanted, version)?;

        let mut dropped = Vec::new();
        for known in &held.amml {
            let other = ReleaseVersion::parse(&known.version)?;
            if other.same_series(&wanted) && other < wanted {
                dropped.push(known.version.clone());
            }
        }
        let leaves = |candidate: &str| candidate == version || dropped.iter().any(|old| old == candidate);

        let (mods, waiting): (Vec<_>, Vec<_>) = held.mods.iter().cloned().partition(|held_mod| leaves(&held_mod.amml));
        let mut replaced = held.replaced.clone();
        replaced.extend(dropped.iter().map(|old| (old.clone(), version.to_string())));
        let remaining = HeldFile {
            schema: held.schema,
            amml: held.amml.iter().filter(|known| !leaves(&known.version)).cloned().collect(),
            mods: waiting,
            replaced,
        };
        Ok(Some(Promotion { amml: amml.clone(), mods, dropped, held: remaining }))
    }

    /// Removes a held AMML release and returns the mods that were held for it.
    pub fn drop_amml(held: &mut HeldFile, version: &str) -> Result<Vec<HeldMod>, RegistryError> {
        let index = held
            .amml
            .iter()
            .position(|known| known.version == version)
            .ok_or_else(|| RegistryError::NotHeld(version.to_string()))?;
        held.amml.remove(index);
        let (removed, waiting): (Vec<_>, Vec<_>) =
            std::mem::take(&mut held.mods).into_iter().partition(|held_mod| held_mod.amml == version);
        held.mods = waiting;
        Ok(removed)
    }

    pub fn drop_mod(held: &mut HeldFile, namespace: &str, name: &str, version: &str) -> Result<HeldMod, RegistryError> {
        let index = held
            .mods
            .iter()
            .position(|held_mod| {
                held_mod.namespace == namespace && held_mod.name == name && held_mod.release.version == version
            })
            .ok_or_else(|| RegistryError::NotHeld(format!("@{namespace}/{name} {version}")))?;
        Ok(held.mods.remove(index))
    }

    /// For each held AMML series of the mod `id`: its highest held version and the highest public version, when
    /// the public one is the higher. Lower held versions of a series do not count: the highest one is what users
    /// of that series get after a promote.
    pub fn overtaken<'a>(
        mods: &'a [HeldMod],
        document: Option<&'a ModDocument>,
        id: &str,
    ) -> Result<Vec<(&'a str, &'a str)>, RegistryError> {
        let Some((newest, public)) = Self::highest(document.into_iter().flat_map(|document| &document.versions))?
        else {
            return Ok(Vec::new());
        };
        let mut waiting = Vec::new();
        for entry in mods.iter().filter(|entry| entry.id() == id) {
            waiting.push((ReleaseVersion::parse(&entry.amml)?, &entry.release));
        }
        waiting.sort_by_key(|(amml, _)| *amml);

        let mut found = Vec::new();
        for series in waiting.chunk_by(|left, right| left.0.same_series(&right.0)) {
            if let Some((highest, held)) = Self::highest(series.iter().map(|(_, release)| *release))?
                && newest > highest
            {
                found.push((held, public));
            }
        }
        Ok(found)
    }

    fn highest<'a>(
        releases: impl Iterator<Item = &'a ModRelease>,
    ) -> Result<Option<(ReleaseVersion, &'a str)>, RegistryError> {
        let mut highest: Option<(ReleaseVersion, &str)> = None;
        for release in releases {
            let parsed = ReleaseVersion::parse(&release.version)?;
            if highest.is_none_or(|(current, _)| parsed > current) {
                highest = Some((parsed, release.version.as_str()));
            }
        }
        Ok(highest)
    }

    /// A release may not arrive behind a public one of its series.
    fn check_not_superseded(public: &AmmlSection, version: ReleaseVersion, text: &str) -> Result<(), RegistryError> {
        let mut newest: Option<(ReleaseVersion, &str)> = None;
        for listed in &public.versions {
            let parsed = ReleaseVersion::parse(&listed.version)?;
            if parsed.same_series(&version) && parsed > version && newest.is_none_or(|(current, _)| parsed > current) {
                newest = Some((parsed, listed.version.as_str()));
            }
        }
        match newest {
            Some((_, by)) => Err(RegistryError::Superseded { version: text.to_string(), by: by.to_string() }),
            None => Ok(()),
        }
    }
}
