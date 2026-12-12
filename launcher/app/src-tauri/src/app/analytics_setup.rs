use amml_gdk::AmmlPaths;
use amml_launcher_analytics::{
    AnalyticsService, AnalyticsStore, CommonProperties, EventPoster, IsoTime, PostHogClient, UreqPoster,
};
use amml_launcher_bridge::{InstallKind, SystemInfo};
use amml_launcher_core::LauncherPaths;
use std::path::Path;
use std::sync::Arc;

// Opens the analytics service for one launcher run. The key and host come from the build; a build without a key has no
// client, so the service does nothing.
pub struct AnalyticsSetup;

impl AnalyticsSetup {
    const STATE_FILE: &'static str = "analytics.hcl";

    pub fn open(root: &Path, install_kind: &InstallKind) -> Arc<AnalyticsService> {
        Self::open_with(
            root,
            install_kind,
            option_env!("AMML_POSTHOG_KEY"),
            option_env!("AMML_POSTHOG_HOST"),
            Arc::new(UreqPoster::new()),
        )
    }

    // `settings_existed` is read here, before anything of this run can create the settings file.
    pub fn open_with(
        root: &Path,
        install_kind: &InstallKind,
        key: Option<&str>,
        host: Option<&str>,
        poster: Arc<dyn EventPoster>,
    ) -> Arc<AnalyticsService> {
        let paths = LauncherPaths::new(AmmlPaths::new(root.to_path_buf()));
        let settings_existed = paths.settings().exists();
        let store = AnalyticsStore::new(root.join("launcher").join(Self::STATE_FILE));
        let common = CommonProperties {
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            built_on: env!("AMML_LAUNCHER_BUILT_ON").to_string(),
            install_kind: format!("{install_kind:?}").to_lowercase(),
            os_version: SystemInfo::windows_version(),
            is_debug: cfg!(debug_assertions),
        };
        AnalyticsService::new_shared(
            Self::client(key, host, poster),
            store,
            settings_existed,
            &IsoTime::date_from_unix_millis(IsoTime::now_millis()),
            common,
        )
    }

    // An absent or empty key gives no client; so does a key without a host, because the region is unknown.
    pub fn client(key: Option<&str>, host: Option<&str>, poster: Arc<dyn EventPoster>) -> Option<PostHogClient> {
        let key = key.map(str::trim).filter(|key| !key.is_empty())?;
        let Some(host) = host.map(str::trim).filter(|host| !host.is_empty()) else {
            curia::warn!("analytics is off: a key is set but no host");
            return None;
        };
        Some(PostHogClient::new(host.to_string(), key.to_string(), poster))
    }
}
