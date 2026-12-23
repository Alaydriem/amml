use super::UnixMillis;
use crate::{
    DataModeView, DataTargetView, FileReviewView, ImportReviewView, InstanceView, ModOriginView, ModView,
    NeedsAmmlView, NewInstanceModView, NotCopiedReasonView, NotCopiedRowView, PackKindView, PackPlaceView, PackView,
    RegistryStatusView, RegistryView, ReviewItemView, ReviewStatusView, SettingsCopyPreviewView, SettingsCopyRowView,
    UpdateStatusView, WorldPackView, WorldView,
};
use amml_launcher_core::{
    DataTarget, DefaultMods, ImportReview, InstalledMod, InstanceState, LauncherPaths, LauncherSettings, ModId,
    ModSource, NotCopiedReason, PackEntry, PackKind, PackManifest, PackPlace, PathKey, RegistryRef, RegistryStatus,
    ResolvedMod, ReviewItem, ReviewStatus, RunningGame, SettingsCopyPlan, UpdateChecker, UpdateRow, UpdateStatus,
    WorldEntry,
};
use amml_registry::RegistryRoot;
use std::time::SystemTime;

// Turns core types into the facts the UI reads. It words nothing.
pub struct ViewMapper;

impl ViewMapper {
    // `running` names the instances whose game runs
    pub fn data_target(target: &DataTarget, running: &[String]) -> DataTargetView {
        DataTargetView {
            id: target.id.clone(),
            folder: target.folder.display().to_string(),
            shared: target.shared,
            instances: target.instances.clone(),
            running: target.instances.iter().filter(|name| running.contains(name)).cloned().collect(),
        }
    }

    // `packs` names the packs a world lists
    pub fn world(world: &WorldEntry, packs: &[PackEntry]) -> WorldView {
        WorldView {
            id: world.id.clone(),
            name: world.name.clone(),
            folder: world.folder.display().to_string(),
            mode: world.mode.clone(),
            bytes: world.bytes,
            last_played: world.last_played.map(UnixMillis::of),
            packs: world
                .packs
                .iter()
                .map(|listed| WorldPackView {
                    uuid: listed.uuid.clone(),
                    name: packs
                        .iter()
                        .filter_map(|pack| pack.manifest.as_ref())
                        .find(|manifest| manifest.uuid == listed.uuid)
                        .map(|manifest| manifest.name.clone()),
                    version: PackManifest::version_text(listed.version),
                    kind: Self::pack_kind(listed.kind),
                    place: listed.place.as_ref().map(Self::pack_place),
                })
                .collect(),
            readable: world.readable,
        }
    }

    pub fn pack(pack: &PackEntry) -> PackView {
        PackView {
            folder: pack.folder.display().to_string(),
            folder_name: pack.folder.file_name().map(|name| name.to_string_lossy().to_string()).unwrap_or_default(),
            name: pack.manifest.as_ref().map(|manifest| manifest.name.clone()),
            version: pack.manifest.as_ref().map(|manifest| PackManifest::version_text(manifest.version)),
            kind: pack.manifest.as_ref().map(|manifest| Self::pack_kind(manifest.kind)),
            place: Self::pack_place(&pack.place),
            world: match &pack.place {
                PackPlace::World(name) => Some(name.clone()),
                _ => None,
            },
            used_by: pack.used_by,
        }
    }

    pub fn import_review(review: &ImportReview, target: DataTargetView) -> ImportReviewView {
        let (packs, worlds) = review.writes();
        let running = target.running.first().cloned();
        ImportReviewView {
            target,
            files: review
                .files
                .iter()
                .map(|file| FileReviewView {
                    file: file.file.display().to_string(),
                    name: file.file.file_name().map(|name| name.to_string_lossy().to_string()).unwrap_or_default(),
                    items: file.items.iter().map(Self::review_item).collect(),
                    refused: file.refused.clone(),
                })
                .collect(),
            packs,
            worlds,
            bytes: review.bytes(),
            running,
        }
    }

    fn review_item(item: &ReviewItem) -> ReviewItemView {
        match item {
            ReviewItem::Pack { manifest, status, bytes, .. } => {
                let (status, old_version, worlds) = match status {
                    ReviewStatus::New => (ReviewStatusView::New, None, Vec::new()),
                    ReviewStatus::Replaces { old, worlds } => {
                        (ReviewStatusView::Replaces, Some(PackManifest::version_text(*old)), worlds.clone())
                    }
                    ReviewStatus::AlreadyThere => (ReviewStatusView::AlreadyThere, None, Vec::new()),
                    ReviewStatus::AlreadyThereDevelopment => {
                        (ReviewStatusView::AlreadyThereDevelopment, None, Vec::new())
                    }
                    ReviewStatus::StaysInWorld => (ReviewStatusView::StaysInWorld, None, Vec::new()),
                };
                ReviewItemView {
                    world: false,
                    name: manifest.name.clone(),
                    version: Some(PackManifest::version_text(manifest.version)),
                    pack_kind: Some(Self::pack_kind(manifest.kind)),
                    status,
                    old_version,
                    worlds,
                    bytes: *bytes,
                    mode: None,
                    name_taken: false,
                }
            }
            ReviewItem::World { name, bytes, mode, name_taken, .. } => ReviewItemView {
                world: true,
                name: name.clone(),
                version: None,
                pack_kind: None,
                status: ReviewStatusView::NewWorld,
                old_version: None,
                worlds: Vec::new(),
                bytes: *bytes,
                mode: mode.clone(),
                name_taken: *name_taken,
            },
        }
    }

    fn pack_kind(kind: PackKind) -> PackKindView {
        match kind {
            PackKind::Resource => PackKindView::Resource,
            PackKind::Behavior => PackKindView::Behavior,
        }
    }

    fn pack_place(place: &PackPlace) -> PackPlaceView {
        match place {
            PackPlace::Global => PackPlaceView::Global,
            PackPlace::Development => PackPlaceView::Development,
            PackPlace::World(_) => PackPlaceView::World,
        }
    }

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
        let shared = settings.data_dir(paths);
        let data_dir = state.data_dir.clone().unwrap_or_else(|| shared.clone());
        // any folder but the shared one is the instance's own, a test-data folder too
        let own = PathKey::of(&data_dir) != PathKey::of(&shared);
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
            below_floor: None,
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
                below_floor: row.and_then(|row| row.below_floor.clone()),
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
