use crate::{
    AmmlArchive, AmmlInstaller, AmmlLevel, AmmlState, AmmlUpdate, Compatibility, CoreProgress, DefaultMods, FileHash,
    HttpFetch, InstanceApi, InstanceGuard, InstanceHclFile, InstanceReader, InstanceState, LauncherBlock,
    LauncherBlockStore, LauncherError, LauncherPaths, ModCatalogue, ModChange, ModId, ModInstaller, ModSource,
    NewInstanceOutcome, NewInstanceRequest, NotCopiedReason, Patcher, ResolvedMod, SettingsCopier, SettingsCopyPlan,
    UpdateChecker, UpdateRow, UpdateStatus, UrlInspection, VerifiedFile, VersionJsonFile,
};
use amml_gdk::{
    Channel, GameVersion, InstallRequest, Installer, InstanceFolder, InstanceService, ProcessInspector, TreeOps,
    VersionStore,
};
use amml_registry::{AmmlRelease, RegistryRoot, ReleaseVersion};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

// Makes, updates and deletes instances, and installs mods into them.
pub struct InstanceManager<I: Installer, T: Patcher, P: ProcessInspector, H: HttpFetch> {
    paths: LauncherPaths,
    installer: I,
    instances: InstanceService,
    store: VersionStore,
    catalogue: ModCatalogue<H>,
    amml: AmmlInstaller<T, P>,
    mods: ModInstaller<P>,
    guard: InstanceGuard<P>,
}

impl<I: Installer, T: Patcher, P: ProcessInspector, H: HttpFetch> InstanceManager<I, T, P, H> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        paths: LauncherPaths,
        installer: I,
        instances: InstanceService,
        store: VersionStore,
        catalogue: ModCatalogue<H>,
        amml: AmmlInstaller<T, P>,
        mods: ModInstaller<P>,
        guard: InstanceGuard<P>,
    ) -> InstanceManager<I, T, P, H> {
        InstanceManager { paths, installer, instances, store, catalogue, amml, mods, guard }
    }

    pub fn catalogue_mut(&mut self) -> &mut ModCatalogue<H> {
        &mut self.catalogue
    }

    // Makes an instance: the game version (when it is not in the store yet), AMML, the core mods and the default mods.
    // A failure after the instance folder exists removes the folder again; the version store keeps what it got.
    pub fn create(
        &mut self,
        request: &NewInstanceRequest,
        progress: &mut impl FnMut(CoreProgress),
    ) -> Result<NewInstanceOutcome, LauncherError> {
        let folder_path = self.paths.checked_instance(&request.name)?;
        if folder_path.exists() {
            return Err(amml_gdk::GdkError::InstanceExists(request.name.clone()).into());
        }
        // read now, so the mods to copy are the ones the source has when the job starts
        let source = match &request.copy_from {
            Some(source) => Some(InstanceReader::read(&self.check_source(source, &request.name)?)?),
            None => None,
        };
        // a local zip stands in for the registry release; the registry is not asked
        let release = match &request.amml_zip {
            Some(_) => None,
            None => Some(self.pick_release(&request.game, request.amml.as_deref())?.1),
        };

        let version_installed = self.store.get(&request.game).is_none();
        if version_installed {
            let channel = if request.preview { Channel::Preview } else { Channel::Release };
            let install = InstallRequest { version: request.game, channel };
            self.installer.install(&install, &mut |step, download| {
                progress(CoreProgress::InstallingVersion { step, download });
            })?;
        }

        progress(CoreProgress::CreatingInstance);
        let folder = self.instances.create(&request.game, &request.name)?;
        let filled = self.populate(&folder, request, release.as_ref(), progress).and_then(|skipped_mods| {
            let not_copied = match &source {
                Some(source) => self.copy_into_new(&folder.path, &request.name, source, &skipped_mods, progress)?,
                None => Vec::new(),
            };
            Ok((skipped_mods, not_copied))
        });
        match filled {
            Ok((skipped_mods, not_copied)) => {
                progress(CoreProgress::Done);
                let state = InstanceReader::read(&folder.path)?;
                Ok(NewInstanceOutcome { state, version_installed, skipped_mods, not_copied })
            }
            Err(error) => {
                if let Err(cleanup) = TreeOps::remove(&folder.path) {
                    curia::error!("a failed instance was not removed", {
                        instance: request.name.clone(),
                        error: cleanup.to_string(),
                    });
                }
                Err(error)
            }
        }
    }

    // Installs the newest AMML for the game (or `to`) over the one in the instance, and updates the core mods with it.
    // Without `to`, a newer installed release is kept and nothing changes. A failure puts the old AMML back.
    pub fn update_amml(
        &mut self,
        name: &str,
        to: Option<String>,
        progress: &mut impl FnMut(CoreProgress),
    ) -> Result<AmmlUpdate, LauncherError> {
        let folder = self.instance_folder(name)?;
        self.guard.ensure_stopped(&folder, name)?;
        let state = InstanceReader::read(&folder)?;
        let (_, release) = self.pick_release(&state.game, to.as_deref())?;
        // with no named version, a release older than the installed one is not installed over it
        if to.is_none()
            && !state.amml.local
            && let Some(installed) = &state.amml.version
            && UpdateChecker::compare(Some(&release.version), installed) == UpdateStatus::Available
        {
            progress(CoreProgress::Done);
            return Ok(AmmlUpdate::KeptNewer { installed: installed.clone(), listed: release.version });
        }
        let zip = self.download_amml(&release, progress)?;
        let outcome = self.amml.place(&folder, name, &zip, progress);
        self.catalogue.discard(&zip);
        let placement = outcome?;
        let version = placement.version().to_string();
        let followed = self.update_core_mods(&folder, name, release.api_version, progress).and_then(|()| {
            if folder.join(InstanceReader::VERSION_JSON).is_file() {
                LauncherBlockStore::set_amml(&folder, &version)?;
            }
            Ok(())
        });
        if let Err(error) = followed {
            placement.undo();
            return Err(error);
        }
        placement.commit();
        progress(CoreProgress::Done);
        Ok(AmmlUpdate::Installed(version))
    }

    // Updates each core mod the instance holds from the registry that now offers a newer release for the AMML in it.
    fn update_core_mods(
        &mut self,
        folder: &Path,
        name: &str,
        api: u32,
        progress: &mut impl FnMut(CoreProgress),
    ) -> Result<(), LauncherError> {
        let state = InstanceReader::read(folder)?;
        let defaults = self.catalogue.defaults_for(api, &AmmlLevel::of(&state.amml))?;
        for resolved in defaults.mods.into_iter().filter(|resolved| resolved.core) {
            let source = ModSource::Registry(resolved.registry.base.clone());
            let outdated = state.mods.iter().any(|held| {
                held.id.as_str() == resolved.document.id
                    && held.source == source
                    && UpdateChecker::compare(held.version.as_deref(), &resolved.release.version)
                        == UpdateStatus::Available
            });
            if outdated {
                self.install_resolved(folder, name, &resolved, source, api, progress)?;
            }
        }
        Ok(())
    }

    // Removes `instances\<name>` and nothing else; the shared data folder is never touched.
    pub fn delete(&self, name: &str, confirm: &str) -> Result<(), LauncherError> {
        let folder = self.instance_folder(name)?;
        if confirm != name {
            return Err(LauncherError::ConfirmMismatch { name: name.to_string() });
        }
        if !folder.is_dir() {
            return Err(LauncherError::NotAnInstance(folder));
        }
        self.guard.ensure_stopped(&folder, name)?;
        TreeOps::remove(&folder)?;
        Ok(())
    }

    pub fn install_mod(
        &mut self,
        name: &str,
        resolved: &ResolvedMod,
        progress: &mut impl FnMut(CoreProgress),
    ) -> Result<ModChange, LauncherError> {
        let folder = self.instance_folder(name)?;
        self.guard.ensure_stopped(&folder, name)?;
        let state = InstanceReader::read(&folder)?;
        let api = self.instance_api(&state)?;
        if resolved.release.api_version != api {
            return Err(LauncherError::ApiMismatch {
                id: resolved.document.id.clone(),
                mod_api: resolved.release.api_version,
                amml_api: api,
            });
        }
        let source = ModSource::Registry(resolved.registry.base.clone());
        self.install_resolved(&folder, name, resolved, source, api, progress)
    }

    // installs the zip of an inspected URL; a zip no registry lists needs the caller's consent
    pub fn install_inspected(
        &mut self,
        name: &str,
        inspection: UrlInspection,
        consent: bool,
    ) -> Result<ModChange, LauncherError> {
        let folder = self.instance_folder(name)?;
        let outcome = (|| {
            let source = inspection.source(consent)?;
            self.guard.ensure_stopped(&folder, name)?;
            let state = InstanceReader::read(&folder)?;
            let api = self.instance_api(&state)?;
            let core = inspection.matched.as_ref().map(|resolved| resolved.core);
            self.mods.install(&folder, name, &inspection.file, source, api, None, core)
        })();
        self.catalogue.discard(&inspection.file);
        outcome.map(|(_, change)| change)
    }

    // The release of a mod that fits the instance's AMML API. With a registry as `source`, only that registry is asked,
    // so an update comes from the registry the mod came from.
    pub fn resolve_mod(
        &mut self,
        name: &str,
        id: &ModId,
        source: Option<&ModSource>,
    ) -> Result<ResolvedMod, LauncherError> {
        let folder = self.instance_folder(name)?;
        let state = InstanceReader::read(&folder)?;
        let api = self.instance_api(&state)?;
        let level = AmmlLevel::of(&state.amml);
        match source {
            Some(ModSource::Registry(base)) => self.catalogue.resolve_in(base, id, api, &level),
            _ => self.catalogue.resolve(id, api, &level),
        }
    }

    // Compares the instance with the registries; nothing is installed.
    pub fn check_updates(&mut self, name: &str) -> Result<Vec<UpdateRow>, LauncherError> {
        let folder = self.instance_folder(name)?;
        let state = InstanceReader::read(&folder)?;
        Ok(UpdateChecker::check(&mut self.catalogue, &state))
    }

    // Whether a mod is core. The official registry's document decides when it can be read (a cached copy counts). When
    // it cannot, the flag recorded at install time decides; a mod of the official registry with no record cannot be
    // judged, and that is an error, not a "no".
    fn is_core(&mut self, folder: &Path, id: &ModId) -> Result<bool, LauncherError> {
        let entry = LauncherBlockStore::read(folder).ok().and_then(|block| block.mods.get(&id.as_str()).cloned());
        let recorded = entry.as_ref().and_then(|entry| entry.core);
        let Some(client) = self.catalogue.registries_mut().official_mut() else {
            return Ok(recorded.unwrap_or(false));
        };
        let base = client.registry().base.clone();
        match client.document(id) {
            Ok(cached) => Ok(cached.value.core || recorded == Some(true)),
            Err(error) => match recorded {
                Some(core) => Ok(core),
                None if entry.is_some_and(|entry| entry.source == ModSource::Registry(base.clone())) => {
                    Err(match error {
                        offline @ LauncherError::Offline { .. } => offline,
                        _ => LauncherError::Offline { url: base },
                    })
                }
                None => Ok(false),
            },
        }
    }

    pub fn set_mod_enabled(&mut self, name: &str, id: &ModId, enabled: bool) -> Result<(), LauncherError> {
        let folder = self.instance_folder(name)?;
        let core = self.is_core(&folder, id)?;
        self.mods.set_enabled(&folder, name, id, enabled, core)
    }

    pub fn remove_mod(&mut self, name: &str, id: &ModId) -> Result<(), LauncherError> {
        let folder = self.instance_folder(name)?;
        let core = self.is_core(&folder, id)?;
        self.mods.remove(&folder, name, id, core)
    }

    // Installs each core mod of the official registry that the instance lacks; returns the ids installed.
    pub fn ensure_core_mods(
        &mut self,
        name: &str,
        progress: &mut impl FnMut(CoreProgress),
    ) -> Result<Vec<String>, LauncherError> {
        let folder = self.instance_folder(name)?;
        self.guard.ensure_stopped(&folder, name)?;
        let state = InstanceReader::read(&folder)?;
        let api = self.instance_api(&state)?;
        let mut installed = Vec::new();
        for resolved in self
            .catalogue
            .defaults_for(api, &AmmlLevel::of(&state.amml))?
            .mods
            .into_iter()
            .filter(|resolved| resolved.core)
        {
            if state.mods.iter().any(|held| held.id.as_str() == resolved.document.id) {
                continue;
            }
            let source = ModSource::Registry(resolved.registry.base.clone());
            self.install_resolved(&folder, name, &resolved, source, api, progress)?;
            installed.push(resolved.document.id.clone());
        }
        Ok(installed)
    }

    fn populate(
        &mut self,
        folder: &InstanceFolder,
        request: &NewInstanceRequest,
        release: Option<&AmmlRelease>,
        progress: &mut impl FnMut(CoreProgress),
    ) -> Result<Vec<(String, String)>, LauncherError> {
        let path = folder.path.clone();
        let mut version_json = VersionJsonFile::new_for(&request.name, &request.game, request.preview);
        version_json.set_launcher(&LauncherBlock::new(None, BTreeMap::new()));
        version_json.write(&path.join(InstanceReader::VERSION_JSON))?;

        let (api, level) = match (release, &request.amml_zip) {
            (Some(release), _) => {
                let zip = self.download_amml(release, progress)?;
                let outcome = self.amml.install(&path, &request.name, &zip, progress);
                self.catalogue.discard(&zip);
                let version = outcome?;
                LauncherBlockStore::set_amml(&path, &version)?;
                // the AMML of this instance is the release just installed
                (release.api_version, Self::level_of(release))
            }
            (None, Some(local)) => {
                let api = AmmlArchive::open(local)?.api().ok_or_else(|| LauncherError::BadArchive {
                    file: local.clone(),
                    reason: "has no amml/amml-api.txt".to_string(),
                })?;
                // the caller's file stays: it is neither verified against a registry nor discarded
                let zip = VerifiedFile { path: local.clone(), sha256: FileHash::sha256(local)? };
                let version =
                    format!("{}{}", self.amml.install(&path, &request.name, &zip, progress)?, AmmlState::LOCAL_SUFFIX);
                LauncherBlockStore::set_amml(&path, &version)?;
                // the same two files `install` of the AMML repo writes for a local build
                let amml_folder = path.join("amml");
                std::fs::write(amml_folder.join("amml-version.txt"), &version)?;
                std::fs::write(amml_folder.join("amml-api.txt"), api.to_string())?;
                (api, AmmlLevel::Local)
            }
            (None, None) => return Err(LauncherError::NotSupported { game: request.game.to_string() }),
        };
        InstanceHclFile::write(&InstanceReader::instance_hcl(&path), &request.data)?;

        let defaults = self.catalogue.defaults_for(api, &level)?;
        // a default mod is kept when no list was given or the list names it; core mods are always kept
        let mut wanted: Vec<ResolvedMod> = defaults
            .mods
            .into_iter()
            .filter(|resolved| {
                resolved.core || request.mods.as_ref().is_none_or(|picked| picked.contains(&resolved.document.id))
            })
            .collect();
        // core mods first; the sort keeps the registry order inside each group
        wanted.sort_by_key(|resolved| !resolved.core);
        // an optional mod comes only from a list that names it
        wanted.extend(
            defaults
                .optional
                .into_iter()
                .filter(|resolved| request.mods.as_ref().is_some_and(|picked| picked.contains(&resolved.document.id))),
        );
        let mut skipped = defaults.skipped;
        skipped.extend(
            defaults
                .blocked
                .iter()
                .map(|row| (row.document.id.clone(), format!("it needs AMML {}", row.needs.version))),
        );
        for resolved in wanted {
            let source = ModSource::Registry(resolved.registry.base.clone());
            match self.install_resolved(&path, &request.name, &resolved, source, api, progress) {
                Ok(_) => {}
                Err(error) if !resolved.core => {
                    curia::warn!("a default mod was not installed", {
                        mod_id: resolved.document.id.clone(),
                        error: error.to_string(),
                    });
                    skipped.push((resolved.document.id.clone(), error.to_string()));
                }
                Err(error) => return Err(error),
            }
        }
        Ok(skipped)
    }

    fn install_resolved(
        &mut self,
        folder: &Path,
        name: &str,
        resolved: &ResolvedMod,
        source: ModSource,
        api: u32,
        progress: &mut impl FnMut(CoreProgress),
    ) -> Result<ModChange, LauncherError> {
        let id = resolved.document.id.clone();
        progress(CoreProgress::InstallingMod { id: id.clone() });
        let zip = self.catalogue.fetch(resolved, &mut |download| {
            progress(CoreProgress::Downloading { file: id.clone(), progress: download });
        })?;
        progress(CoreProgress::Verifying { file: id });
        let outcome = match ModId::parse(&resolved.document.id) {
            Ok(expected) => self.mods.install(folder, name, &zip, source, api, Some(&expected), Some(resolved.core)),
            Err(error) => Err(error),
        };
        self.catalogue.discard(&zip);
        outcome.map(|(_, change)| change)
    }

    fn download_amml(
        &mut self,
        release: &AmmlRelease,
        progress: &mut impl FnMut(CoreProgress),
    ) -> Result<crate::VerifiedFile, LauncherError> {
        let file = format!("amml-{}", release.version);
        let zip = self.catalogue.fetch_amml(release, &mut |download| {
            progress(CoreProgress::Downloading { file: file.clone(), progress: download });
        })?;
        progress(CoreProgress::Verifying { file });
        Ok(zip)
    }

    // The core and default mods a new instance of the game would get, with the defaults that need a newer AMML.
    pub fn new_instance_mods(&mut self, game: &GameVersion) -> Result<DefaultMods, LauncherError> {
        let (_, release) = self.pick_release(game, None)?;
        let level = Self::level_of(&release);
        self.catalogue.defaults_for(release.api_version, &level)
    }

    // The ids of the mods of `source` that a new instance for `game` can get: core, default and optional mods.
    pub fn new_instance_mods_from(&mut self, source: &str, game: &GameVersion) -> Result<Vec<String>, LauncherError> {
        let state = InstanceReader::read(&self.instance_folder(source)?)?;
        let offered = self.new_instance_mods(game)?;
        let listed: Vec<&String> =
            offered.mods.iter().chain(offered.optional.iter()).map(|resolved| &resolved.document.id).collect();
        Ok(state.mods.iter().map(|installed| installed.id.as_str()).filter(|id| listed.contains(&id)).collect())
    }

    // the AMML of an instance made from this release is the release itself
    fn level_of(release: &AmmlRelease) -> AmmlLevel {
        ReleaseVersion::parse(&release.version).map_or(AmmlLevel::Unknown, AmmlLevel::Release)
    }

    // The official registry's AMML release for the game: the requested version when given and listed, else the newest.
    fn pick_release(
        &mut self,
        game: &GameVersion,
        requested: Option<&str>,
    ) -> Result<(RegistryRoot, AmmlRelease), LauncherError> {
        let root = self.official_root()?;
        let release = match requested {
            Some(version) => root
                .amml
                .versions
                .iter()
                .find(|release| {
                    release.version == version
                        && release
                            .game_versions
                            .iter()
                            .filter_map(|entry| GameVersion::parse(entry).ok())
                            .any(|listed| listed == *game)
                })
                .cloned(),
            None => Compatibility::amml_for(game, &root),
        };
        match release {
            Some(release) => Ok((root, release)),
            None => Err(LauncherError::NotSupported { game: game.to_string() }),
        }
    }

    fn official_root(&mut self) -> Result<RegistryRoot, LauncherError> {
        let Some(client) = self.catalogue.registries_mut().official_mut() else {
            return Err(LauncherError::Offline { url: "the official registry".to_string() });
        };
        client.refresh();
        match client.root() {
            Some(root) => Ok(root.clone()),
            None => Err(LauncherError::Offline { url: client.registry().base.clone() }),
        }
    }

    // The API of the AMML in the instance: from the official registry's entry for its version, else from a mod in it.
    fn instance_api(&mut self, state: &InstanceState) -> Result<u32, LauncherError> {
        let root = self.official_root().ok();
        InstanceApi::of(state, root.as_ref()).ok_or_else(|| LauncherError::UnknownApi(state.name.clone()))
    }

    fn instance_folder(&self, name: &str) -> Result<PathBuf, LauncherError> {
        self.paths.checked_instance(name)
    }

    // The folder of `source` when settings may be copied from it into `target`: another instance, existing and
    // stopped.
    pub fn check_source(&self, source: &str, target: &str) -> Result<PathBuf, LauncherError> {
        if source.eq_ignore_ascii_case(target) {
            return Err(LauncherError::SameInstance { name: source.to_string() });
        }
        let folder = self.instance_folder(source)?;
        if !folder.is_dir() {
            return Err(LauncherError::NotAnInstance(folder));
        }
        self.guard.ensure_stopped(&folder, source)?;
        Ok(folder)
    }

    // What `copy_settings` would copy. Reads both instances and changes nothing; a running instance is not refused.
    pub fn settings_copy_preview(&self, from: &str, to: &str) -> Result<SettingsCopyPlan, LauncherError> {
        let (source, target) = self.copy_pair(from, to)?;
        Ok(SettingsCopier::plan(&source, &target, |_| NotCopiedReason::NotInTarget))
    }

    // Copies the mod settings of `from` into the mods `to` already has; which mods are on or off does not change.
    // Gives the source mods `to` lacks.
    pub fn copy_settings(
        &mut self,
        from: &str,
        to: &str,
        progress: &mut impl FnMut(CoreProgress),
    ) -> Result<Vec<(String, NotCopiedReason)>, LauncherError> {
        let (source, target) = self.check_copy(from, to)?;
        let plan = SettingsCopier::plan(&source, &target, |_| NotCopiedReason::NotInTarget);
        SettingsCopier::copy(&plan, progress)?;
        progress(CoreProgress::Done);
        Ok(plan.not_copied.into_iter().map(|(id, reason)| (id.as_str(), reason)).collect())
    }

    // Both instances when settings may be copied from `from` into `to`: two instances, both existing and stopped.
    pub fn check_copy(&self, from: &str, to: &str) -> Result<(InstanceState, InstanceState), LauncherError> {
        let (source, target) = self.copy_pair(from, to)?;
        self.guard.ensure_stopped(&source.folder, from)?;
        self.guard.ensure_stopped(&target.folder, to)?;
        Ok((source, target))
    }

    fn copy_pair(&self, from: &str, to: &str) -> Result<(InstanceState, InstanceState), LauncherError> {
        if from.eq_ignore_ascii_case(to) {
            return Err(LauncherError::SameInstance { name: from.to_string() });
        }
        Ok((InstanceReader::read(&self.instance_folder(from)?)?, InstanceReader::read(&self.instance_folder(to)?)?))
    }

    // Copies the settings of `source` into a new instance and turns off the mods the source has off. A source mod
    // the new instance lacks is reported, with the install error when it failed to install.
    fn copy_into_new(
        &mut self,
        folder: &Path,
        name: &str,
        source: &InstanceState,
        skipped: &[(String, String)],
        progress: &mut impl FnMut(CoreProgress),
    ) -> Result<Vec<(String, NotCopiedReason)>, LauncherError> {
        // the install can take minutes: the source may have started since the first check
        self.guard.ensure_stopped(&source.folder, &source.name)?;
        let target = InstanceReader::read(folder)?;
        let plan = SettingsCopier::plan(source, &target, |id| {
            let id = id.as_str();
            match skipped.iter().find(|(skipped_id, _)| *skipped_id == id) {
                Some((_, reason)) => NotCopiedReason::FailedToInstall(reason.clone()),
                None => NotCopiedReason::NotInNewInstanceList,
            }
        });
        SettingsCopier::copy(&plan, progress)?;
        for off in source.mods.iter().filter(|found| !found.enabled) {
            if target.mods.iter().any(|installed| installed.id == off.id) && !self.is_core(folder, &off.id)? {
                self.mods.set_enabled(folder, name, &off.id, false, false)?;
            }
        }
        Ok(plan.not_copied.into_iter().map(|(id, reason)| (id.as_str(), reason)).collect())
    }
}
