use super::UnixMillis;
use crate::{
    DataModeView, InstanceView, ModOriginView, ModView, NeedsAmmlView, NewInstanceModView, NotCopiedReasonView,
    NotCopiedRowView, RegistryStatusView, RegistryView, SettingsCopyPreviewView, SettingsCopyRowView, UpdateStatusView,
};
use amml_launcher_core::{
    DefaultMods, InstalledMod, InstanceState, LauncherPaths, LauncherSettings, ModId, ModSource, NotCopiedReason,
    RegistryRef, RegistryStatus, ResolvedMod, RunningGame, SettingsCopyPlan, UpdateChecker, UpdateRow, UpdateStatus,
};
use amml_registry::RegistryRoot;
use std::time::SystemTime;

// Turns core types into the facts the UI reads. It words nothing.
pub struct ViewMapper;

impl ViewMapper {
    // `source` gives the mod names; a mod without a listing is named by its id
    pub fn settings_copy_preview(plan: &SettingsCopyPlan, source: &InstanceState) -> SettingsCopyPreviewView {
        let name = |id: &ModId| {
            source
                .mods
                .iter()
                .find(|installed| installed.id == *id)
                .and_then(|installed| installed.listing.as_ref())
                .map_or_else(|| id.as_str(), |listing| listing.title.clone())
        };
        SettingsCopyPreviewView {
            copied: plan
                .copied
                .iter()
                .map(|row| SettingsCopyRowView {
                    id: row.id.as_str(),
                    name: name(&row.id),
                    parts: row.parts.iter().map(|part| (*part).to_string()).collect(),
                    bytes: row.bytes,
                })
                .collect(),
            not_copied: plan
                .not_copied
                .iter()
                .map(|(id, reason)| {
                    let (reason, detail) = match reason {
                        NotCopiedReason::NotInNewInstanceList => (NotCopiedReasonView::NotInNewInstanceList, None),
                        NotCopiedReason::NotInTarget => (NotCopiedReasonView::NotInTarget, None),
                        NotCopiedReason::FailedToInstall(error) => {
                            (NotCopiedReasonView::FailedToInstall, Some(error.clone()))
                        }
                    };
                    NotCopiedRowView { id: id.as_str(), name: name(id), reason, detail }
                })
                .collect(),
        }
    }

    pub fn instance(
        state: &InstanceState,
        settings: &LauncherSettings,
        paths: &LauncherPaths,
        running: &[RunningGame],
        updates: u32,
        last_played: Option<SystemTime>,
    ) -> InstanceView {
        let own = state.data_dir.as_ref().is_some_and(|dir| dir.starts_with(&state.folder));
        let data_dir = state.data_dir.clone().unwrap_or_else(|| settings.data_dir(paths));
        InstanceView {
            name: state.name.clone(),
            folder: state.folder.display().to_string(),
            game: state.game.instance_name(),
            preview: state.preview,
            amml_version: state.amml.version.clone(),
            amml_local: state.amml.local,
            amml_installed: state.amml.installed,
            mod_count: state.mods.len() as u32,
            data_mode: if own { DataModeView::Own } else { DataModeView::Shared },
            data_dir: Some(data_dir.display().to_string()),
            managed: state.managed,
            running_since: running
                .iter()
                .find(|game| game.instance == state.name)
                .map(|game| UnixMillis::of(game.started)),
            last_played: last_played.map(UnixMillis::of),
            update_count: updates,
        }
    }

    // the AMML row first, then each mod of the instance in the order the core read them
    pub fn mods(state: &InstanceState, rows: &[UpdateRow], core_ids: &[String]) -> Vec<ModView> {
        let mut views = Vec::with_capacity(state.mods.len() + 1);
        let amml_row = rows.iter().find(|row| row.id == UpdateChecker::AMML_ID);
        views.push(ModView {
            id: UpdateChecker::AMML_ID.to_string(),
            title: None,
            origin: ModOriginView::Core,
            registry_base: None,
            enabled: true,
            installed_version: state.amml.version.clone(),
            available_version: amml_row.and_then(|row| row.available.clone()),
            api: 0,
            update: amml_row.map_or(UpdateStatusView::Unknown, |row| Self::update_status(row.status)),
            needs_amml: None,
        });
        for installed in &state.mods {
            let id = installed.id.as_str();
            let row = rows.iter().find(|row| row.id == id);
            let update = Self::mod_update(installed, row);
            let needs_amml = match update {
                UpdateStatusView::NeedsAmml | UpdateStatusView::Available => {
                    row.and_then(|row| row.needs_amml.as_ref()).map(NeedsAmmlView::from)
                }
                _ => None,
            };
            views.push(ModView {
                origin: Self::origin(installed, core_ids.contains(&id)),
                registry_base: match &installed.source {
                    ModSource::Registry(base) => Some(base.clone()),
                    _ => None,
                },
                title: installed.listing.as_ref().map(|listing| listing.title.clone()),
                enabled: installed.enabled,
                installed_version: installed.version.clone(),
                available_version: row.and_then(|row| row.available.clone()),
                api: installed.api_version,
                update,
                needs_amml,
                id,
            });
        }
        views
    }

    // the mods found for a game, core first as the core sorted them, then the optional ones, then the ones that need a
    // newer AMML
    pub fn new_instance_mods(found: &DefaultMods) -> Vec<NewInstanceModView> {
        let view = |item: &ResolvedMod, optional: bool| NewInstanceModView {
            id: item.document.id.clone(),
            title: item.document.listing.title.clone(),
            summary: item.document.listing.summary.clone(),
            version: item.release.version.clone(),
            size: item.release.size,
            icon_url: Self::icon_url(&item.registry, &item.document),
            core: item.core,
            optional,
            needs_amml: None,
        };
        let resolved = found.mods.iter().map(|item| view(item, false));
        let optional = found.optional.iter().map(|item| view(item, true));
        let blocked = found.blocked.iter().map(|item| NewInstanceModView {
            id: item.document.id.clone(),
            title: item.document.listing.title.clone(),
            summary: item.document.listing.summary.clone(),
            version: item.document.versions.first().map(|release| release.version.clone()).unwrap_or_default(),
            size: item.document.versions.first().map_or(0, |release| release.size),
            icon_url: Self::icon_url(&item.registry, &item.document),
            core: item.document.core && item.registry.is_official(),
            optional: false,
            needs_amml: Some(NeedsAmmlView::from(&item.needs)),
        });
        resolved.chain(optional).chain(blocked).collect()
    }

    fn icon_url(registry: &RegistryRef, document: &amml_registry::ModDocument) -> Option<String> {
        document.listing.icon.as_ref().map(|icon| format!("{}{icon}", registry.base))
    }

    pub fn registry(
        client_ref: &RegistryRef,
        root: Option<&RegistryRoot>,
        status: &RegistryStatus,
        api: Option<u32>,
        fetched: Option<SystemTime>,
    ) -> RegistryView {
        let mod_count = root.map(|root| match api {
            Some(api) => root.index.apis.get(&api.to_string()).map_or(0, |summary| summary.mods),
            None => root.mod_count,
        });
        RegistryView {
            id: client_ref.cache_key(),
            base: client_ref.base.clone(),
            name: root.map(|root| root.name.clone()),
            official: client_ref.is_official(),
            status: match status {
                RegistryStatus::Ok => RegistryStatusView::Ok,
                RegistryStatus::Stale { .. } => RegistryStatusView::Stale,
                RegistryStatus::Offline => RegistryStatusView::Offline,
                RegistryStatus::Broken { .. } => RegistryStatusView::Broken,
            },
            mod_count,
            fetched: fetched.map(UnixMillis::of),
        }
    }

    pub fn update_status(status: UpdateStatus) -> UpdateStatusView {
        match status {
            UpdateStatus::UpToDate => UpdateStatusView::UpToDate,
            UpdateStatus::Available => UpdateStatusView::Available,
            UpdateStatus::Unknown => UpdateStatusView::Unknown,
            UpdateStatus::NotListed => UpdateStatusView::NotListed,
            UpdateStatus::Unofficial => UpdateStatusView::Unofficial,
            UpdateStatus::Offline => UpdateStatusView::Offline,
            UpdateStatus::LocalBuild => UpdateStatusView::LocalBuild,
            UpdateStatus::NeedsAmml => UpdateStatusView::NeedsAmml,
        }
    }

    fn origin(installed: &InstalledMod, core: bool) -> ModOriginView {
        if core {
            return ModOriginView::Core;
        }
        match installed.source {
            ModSource::Registry(_) => ModOriginView::Registry,
            ModSource::Url(_) => ModOriginView::Url,
            ModSource::Local => ModOriginView::Local,
        }
    }

    // a mod without a version is never "up to date"; a URL mod is never checked
    fn mod_update(installed: &InstalledMod, row: Option<&UpdateRow>) -> UpdateStatusView {
        if matches!(installed.source, ModSource::Url(_)) {
            return UpdateStatusView::Unofficial;
        }
        match row {
            Some(row) if installed.version.is_some() => Self::update_status(row.status),
            _ => UpdateStatusView::Unknown,
        }
    }
}
