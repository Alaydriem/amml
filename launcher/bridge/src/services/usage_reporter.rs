use crate::{BridgeError, FaultKindView, FaultMapper, JobKind, JobSnapshot, JobStateView};
use amml_gdk::GameVersion;
use amml_launcher_analytics::UsageEvent;
use amml_launcher_core::{InstalledMod, InstanceState, LauncherSettings, ModSource};

// Turns ended jobs and direct actions into usage events. An event holds names a person cannot have chosen (ids of
// listed mods, game versions, fault kinds) and counts; never an instance name, a URL, a path or an error text.
pub struct UsageReporter;

impl UsageReporter {
    const AMML_ID: &'static str = "@alaydriem/amml";
    // the source a first run passes when no world source is chosen
    const NO_WORLD_SOURCE: &'static str = "scratch";
    const UNLISTED: &'static str = "unlisted";
    const ROUTE_LIMIT: usize = 100;
    const LOCALE_LIMIT: usize = 35;

    pub fn job_ended(
        kind: &JobKind,
        last: &JobSnapshot,
        before: Option<&InstanceState>,
        after: Option<&InstanceState>,
        now_millis: u64,
    ) -> Vec<UsageEvent> {
        match last.state {
            JobStateView::Cancelled => vec![UsageEvent::new("job_cancelled").with("job", kind.slug())],
            JobStateView::Failed => vec![Self::job_failed(kind, last)],
            JobStateView::Done => Self::job_done(kind, last, before, after, now_millis),
            JobStateView::Running => Vec::new(),
        }
    }

    pub fn launched(instance: &InstanceState) -> UsageEvent {
        UsageEvent::new("game_launched")
            .with("game_version", Self::version_text(&instance.game.to_string()))
            .with("preview", instance.preview)
            .with("amml_version", instance.amml.version.clone())
            .with("mod_count", instance.mods.len())
            .with("enabled_mod_count", instance.mods.iter().filter(|installed| installed.enabled).count())
    }

    pub fn launch_failed(error: &BridgeError) -> UsageEvent {
        let fault = FaultMapper::from_bridge(error);
        let event = UsageEvent::new("launch_failed").with("fault_kind", Self::kind_name(fault.kind));
        match error {
            BridgeError::GameExited(Some(code)) => event.with("exit_code", *code),
            _ => event,
        }
    }

    pub fn mod_removed(id: &str, source: Option<&ModSource>) -> UsageEvent {
        UsageEvent::new("mod_removed")
            .with("mod_id", Self::shown_id(id, source))
            .with("source", Self::source_name(source))
    }

    pub fn mod_toggled(id: &str, source: Option<&ModSource>, enabled: bool) -> UsageEvent {
        UsageEvent::new("mod_toggled")
            .with("mod_id", Self::shown_id(id, source))
            .with("source", Self::source_name(source))
            .with("enabled", enabled)
    }

    pub fn version_removed(version: &str) -> UsageEvent {
        UsageEvent::new("game_version_removed").with("game_version", Self::version_text(version))
    }

    pub fn registry_added(url: &str) -> UsageEvent {
        UsageEvent::new("registry_added").with("official", url == LauncherSettings::OFFICIAL_REGISTRY)
    }

    pub fn registry_removed(base: &str) -> UsageEvent {
        UsageEvent::new("registry_removed").with("official", base == LauncherSettings::OFFICIAL_REGISTRY)
    }

    // a route id such as `/instances/[name]`; anything else could carry typed text
    pub fn page_viewed(route: &str, locale: &str) -> Option<UsageEvent> {
        if !route.starts_with('/') || route.chars().count() > Self::ROUTE_LIMIT {
            return None;
        }
        let locale: String = locale.chars().take(Self::LOCALE_LIMIT).collect();
        Some(UsageEvent::new("page_viewed").with("route", route).with("locale", locale))
    }

    // a mod with no known source is one found on disk
    pub fn source_name(source: Option<&ModSource>) -> &'static str {
        match source {
            Some(ModSource::Registry(base)) if base == LauncherSettings::OFFICIAL_REGISTRY => "official",
            Some(ModSource::Registry(_)) => "registry",
            Some(ModSource::Url(_)) => "url",
            Some(ModSource::Local) | None => "local",
        }
    }

    fn job_failed(kind: &JobKind, last: &JobSnapshot) -> UsageEvent {
        let mut event = UsageEvent::new("job_failed").with("job", kind.slug());
        if let Some(fault) = &last.fault {
            event = event.with("fault_kind", Self::kind_name(fault.kind));
        }
        match kind.version() {
            Some(version) => event.with("game_version", Self::version_text(&version)),
            None => event,
        }
    }

    fn job_done(
        kind: &JobKind,
        last: &JobSnapshot,
        before: Option<&InstanceState>,
        after: Option<&InstanceState>,
        now_millis: u64,
    ) -> Vec<UsageEvent> {
        let duration = now_millis.saturating_sub(last.started);
        match kind {
            JobKind::CreateInstance { game, preview, own_data, mods, copy_from, .. } => {
                let download_needed =
                    last.steps.iter().any(|step| step.id.starts_with("version-download") && !step.cached);
                let mut events = vec![
                    UsageEvent::new("instance_created")
                        .with("game_version", Self::version_text(game))
                        .with("preview", *preview)
                        .with("own_data", *own_data)
                        .with("copied_settings", copy_from.is_some())
                        .with("mod_count", mods.len())
                        .with("download_needed", download_needed)
                        .with("duration_ms", duration),
                ];
                if let Some(state) = after {
                    events.extend(
                        state
                            .mods
                            .iter()
                            .filter(|installed| installed.id.as_str() != Self::AMML_ID)
                            .map(|installed| Self::mod_installed(installed, "new_instance", duration)),
                    );
                }
                events
            }
            JobKind::InstallMods { ids, .. } => {
                Self::found(ids, after).map(|installed| Self::mod_installed(installed, "add", duration)).collect()
            }
            JobKind::UpdateMods { ids, .. } => {
                let mut events: Vec<UsageEvent> = Self::found(ids, after)
                    .map(|installed| {
                        let from = before
                            .and_then(|state| state.mods.iter().find(|old| old.id == installed.id))
                            .and_then(|old| old.version.clone());
                        UsageEvent::new("mods_updated")
                            .with("mod_id", Self::shown_id(&installed.id.as_str(), Some(&installed.source)))
                            .with("from_version", from)
                            .with("to_version", installed.version.clone())
                            .with("source", Self::source_name(Some(&installed.source)))
                            .with("duration_ms", duration)
                    })
                    .collect();
                if ids.iter().any(|id| id == Self::AMML_ID) {
                    events.push(Self::amml_updated(before, after));
                }
                events
            }
            JobKind::InstallUrl { .. } => vec![
                UsageEvent::new("mods_installed")
                    .with("mod_id", Self::UNLISTED)
                    .with("source", "url")
                    .with("flow", "url")
                    .with("duration_ms", duration),
            ],
            JobKind::UpdateAmml { .. } => vec![Self::amml_updated(before, after)],
            JobKind::SetupData { source } => {
                vec![UsageEvent::new("first_run_completed").with("adopted", source != Self::NO_WORLD_SOURCE)]
            }
            JobKind::CopySettings { .. } => vec![UsageEvent::new("settings_copied").with("duration_ms", duration)],
            // no file names and no paths: only how long it took and how many files
            JobKind::Import { files, .. } => {
                vec![UsageEvent::new("data_imported").with("duration_ms", duration).with("files", files.len() as u64)]
            }
            JobKind::Export { .. } => vec![UsageEvent::new("data_exported").with("duration_ms", duration)],
            JobKind::CopyWorlds { .. } | JobKind::InstallGameInput => Vec::new(),
        }
    }

    // the mods of the job that the instance holds after it, in the order the job named them; the AMML row is no mod
    fn found<'a>(ids: &'a [String], after: Option<&'a InstanceState>) -> impl Iterator<Item = &'a InstalledMod> {
        ids.iter().filter(|id| id.as_str() != Self::AMML_ID).filter_map(move |id| {
            after.and_then(|state| state.mods.iter().find(|installed| installed.id.as_str() == *id))
        })
    }

    fn mod_installed(installed: &InstalledMod, flow: &str, duration: u64) -> UsageEvent {
        UsageEvent::new("mods_installed")
            .with("mod_id", Self::shown_id(&installed.id.as_str(), Some(&installed.source)))
            .with("mod_version", installed.version.clone())
            .with("source", Self::source_name(Some(&installed.source)))
            .with("flow", flow)
            .with("duration_ms", duration)
    }

    fn amml_updated(before: Option<&InstanceState>, after: Option<&InstanceState>) -> UsageEvent {
        UsageEvent::new("amml_updated")
            .with("from_version", before.and_then(|state| state.amml.version.clone()))
            .with("to_version", after.and_then(|state| state.amml.version.clone()))
    }

    // only a mod of a registry is a name that many people share
    fn shown_id(id: &str, source: Option<&ModSource>) -> String {
        match Self::source_name(source) {
            "official" | "registry" => id.to_string(),
            _ => Self::UNLISTED.to_string(),
        }
    }

    // one spelling of a game version for every event, so a chart groups them; text that is no version stays as it is
    fn version_text(raw: &str) -> String {
        GameVersion::parse(raw).map(|version| version.to_string()).unwrap_or_else(|_| raw.to_string())
    }

    fn kind_name(kind: FaultKindView) -> serde_json::Value {
        serde_json::to_value(kind).unwrap_or(serde_json::Value::Null)
    }
}
