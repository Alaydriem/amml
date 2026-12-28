use super::{
    AnalyticsSchedule, AnalyticsSetup, AppUsage, HubHost, HubSlot, ImportInbox, LanguagePacks, LaunchArgs,
    LaunchRequest, LauncherUpdater, LogSetup, PanicReport, RegistrySchedule, TauriJobSink, WindowFocus,
};
use crate::agents::AgentAccess;
use crate::commands;
use crate::controls::ControlsAccess;
use crate::hub::{AppLauncherPort, LauncherNode};
use amml_gdk::{AmmlPaths, CancelFlag, PackageContext};
use amml_hub::{GateEntry, HubGate};
use amml_launcher_analytics::{AnalyticsService, UsageEvent};
use amml_launcher_bridge::{BridgeError, LauncherSession};
use amml_launcher_core::{CoreServices, LauncherPaths};
use std::sync::Arc;
use tauri::path::BaseDirectory;
use tauri::{Emitter, Manager, RunEvent, Wry};
use tauri_plugin_keyring::KeyringExt;

// The session every command reaches through Tauri's managed state.
pub type Session = LauncherSession<TauriJobSink>;

// Builds and runs the launcher window.
pub struct LauncherApp;

impl LauncherApp {
    // tells the window that import files are waiting in the inbox
    pub const IMPORT_EVENT: &'static str = "launcher://import-files";
    // tells the window that a launch from outside it failed and its fault waits
    pub const LAUNCH_FAULT_EVENT: &'static str = "launcher://launch-fault";
    // tells the window that a launch from outside it started a game
    pub const LAUNCHED_EVENT: &'static str = "launcher://launched";

    pub fn run() {
        Self::install_crypto();
        let context = tauri::generate_context!();
        match Self::builder().build(context) {
            Ok(app) => app.run(|handle, event| Self::on_run_event(handle, &event)),
            Err(error) => curia::error!("the launcher stopped", { error: error.to_string() }),
        }
    }

    // http clients (the updater plugin, the hub) are built with rustls, which needs a default crypto provider; a
    // provider that is already installed is no error
    fn install_crypto() {
        let _ = rustls::crypto::ring::default_provider().install_default();
    }

    // the last usage events of a run go out as the app exits
    fn on_run_event(handle: &tauri::AppHandle, event: &RunEvent) {
        if !matches!(event, RunEvent::Exit) {
            return;
        }
        if let Some(slot) = handle.try_state::<HubSlot>() {
            slot.stop();
        }
        if let Some(analytics) = handle.try_state::<Arc<AnalyticsService>>() {
            analytics.track(UsageEvent::new("app_exited").with("session_seconds", analytics.session_seconds()));
            analytics.flush_within(std::time::Duration::from_secs(2));
        }
    }

    fn builder() -> tauri::Builder<Wry> {
        tauri::Builder::default()
            .plugin(tauri_plugin_single_instance::init(|app, args, cwd| Self::second_start(app, &args, &cwd)))
            .manage(ImportInbox::new())
            .plugin(tauri_plugin_curia::init())
            .plugin(tauri_plugin_keyring::init())
            .plugin(tauri_plugin_opener::init())
            .plugin(tauri_plugin_dialog::init())
            .plugin(tauri_plugin_updater::Builder::new().build())
            .setup(|app| Self::setup(app))
            .invoke_handler(tauri::generate_handler![
                commands::agents::agents_status,
                commands::agents::agents_set_enabled,
                commands::agents::agents_rotate,
                commands::controls::controls_status,
                commands::controls::controls_set_enabled,
                commands::controls::controls_rotate,
                commands::hub::hub_status,
                commands::i18n::i18n_locales,
                commands::i18n::i18n_load,
                commands::instances::instances_list,
                commands::instances::instance_get,
                commands::instances::instance_create,
                commands::instances::new_instance_mods,
                commands::instances::settings_copy_preview,
                commands::instances::settings_copy,
                commands::instances::data_targets,
                commands::instances::instance_worlds,
                commands::instances::instance_packs,
                commands::instances::import_review,
                commands::instances::import_start,
                commands::instances::export_default,
                commands::instances::export_start,
                commands::import::export_pick_path,
                commands::import::import_pick_files,
                commands::import::import_inbox_take,
                commands::instances::instance_delete,
                commands::instances::instance_launch,
                commands::instances::launch_fault_take,
                commands::catalog::mods_list,
                commands::catalog::mod_set_enabled,
                commands::catalog::mod_remove,
                commands::jobs::mods_install,
                commands::jobs::mods_update,
                commands::jobs::amml_update,
                commands::catalog::url_inspect,
                commands::jobs::url_install,
                commands::catalog::catalog_layout,
                commands::catalog::catalog_page,
                commands::catalog::catalog_search,
                commands::catalog::catalog_sorted,
                commands::catalog::catalog_detail,
                commands::catalog::registries_refresh,
                commands::catalog::registries_get,
                commands::catalog::registry_add,
                commands::catalog::registry_remove,
                commands::catalog::versions_list,
                commands::catalog::versions_on_disk,
                commands::catalog::version_remove,
                commands::system::checks_run,
                commands::jobs::game_input_install,
                commands::system::setup_get,
                commands::system::adopt_candidates,
                commands::jobs::setup_run,
                commands::settings::data_overview,
                commands::jobs::worlds_copy,
                commands::settings::downloads_get,
                commands::settings::download_remove,
                commands::settings::downloads_remove_unfinished,
                commands::settings::settings_get,
                commands::settings::settings_set_preview,
                commands::settings::settings_set_early_amml,
                commands::settings::settings_set_default_instance,
                commands::jobs::job_get,
                commands::jobs::job_cancel,
                commands::jobs::job_retry,
                commands::jobs::job_retry_developer_mode,
                commands::settings::about_get,
                commands::settings::name_problem,
                commands::settings::startup_fault,
                commands::system::open_path,
                commands::system::open_url,
                commands::update::update_check,
                commands::update::update_install,
                commands::analytics::analytics_get,
                commands::analytics::analytics_set,
                commands::analytics::usage_page,
            ])
    }

    // Starts a game and counts the launch: the Launch button, the command line and the controls come here. The
    // `launcher_launch` tool and route start one through the session alone.
    pub fn launch_instance(session: &Session, usage: &AppUsage, name: &str) -> Result<(), BridgeError> {
        let before = usage.instance(name);
        let result = session.launch(name).map(|_| ());
        usage.launch_done(before.as_ref(), &result);
        result
    }

    // blocks until the launch is done, so it never runs on the window thread
    fn launch_requested(app: &tauri::AppHandle, request: LaunchRequest) {
        let (Some(session), Some(usage)) = (app.try_state::<Arc<Session>>(), app.try_state::<Arc<AppUsage>>()) else {
            curia::error!("a launch was asked for before the launcher was ready");
            return;
        };
        let name = match request {
            LaunchRequest::Named(name) => Ok(session.listed_name(&name)),
            LaunchRequest::Default => session.default_instance(),
        };
        Self::launch_unasked(app, &session, &usage, name);
    }

    // A launch the window did not ask for, from the command line or a control: the window reads its list again, or
    // shows why the launch failed. Blocks until the launch is done.
    pub fn launch_unasked(
        app: &tauri::AppHandle,
        session: &Session,
        usage: &AppUsage,
        name: Result<String, BridgeError>,
    ) {
        let event = match name.and_then(|name| Self::launch_instance(session, usage, &name)) {
            Ok(()) => Self::LAUNCHED_EVENT,
            Err(error) => {
                curia::error!("a launch from outside the window failed", { error: error.to_string() });
                session.hold_launch_fault(&error);
                Self::LAUNCH_FAULT_EVENT
            }
        };
        if app.emit(event, ()).is_err() {
            curia::warn!("the window was not told about a launch");
        }
    }

    // A second start with a launch flag launches and leaves the window where it is. Any other second start (Explorer
    // "Open with", or a double-click once the launcher is the default) brings the window forward and hands it the
    // files it was given.
    fn second_start(app: &tauri::AppHandle, args: &[String], cwd: &str) {
        if let Some(request) = LaunchArgs::parse(args) {
            let app = app.clone();
            tauri::async_runtime::spawn_blocking(move || Self::launch_requested(&app, request));
            return;
        }
        WindowFocus::main(app);
        let added = app.state::<ImportInbox>().push_args(args, std::path::Path::new(cwd));
        if added > 0 && app.emit(Self::IMPORT_EVENT, ()).is_err() {
            curia::warn!("the window was not told about import files");
        }
    }

    fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
        let root = AmmlPaths::default_root()?;
        LogSetup::install(root.join("launcher").join("logs"))?;
        curia::info!("the launcher starts", { version: env!("CARGO_PKG_VERSION") });
        // a cold start from Explorer: the window takes the files when it is ready
        let args: Vec<String> = std::env::args().collect();
        let cwd = std::env::current_dir().unwrap_or_default();
        app.state::<ImportInbox>().push_args(&args, &cwd);

        let packs = app.path().resolve("resources/i18n", BaseDirectory::Resource)?;
        app.manage(LanguagePacks::new(packs));

        let kind = LauncherUpdater::detect_kind();
        let paths = LauncherPaths::new(AmmlPaths::new(root.clone()));
        // read before anything of this run can create the settings file
        let settings_existed = paths.settings().exists();
        let analytics = AnalyticsSetup::open(&root, &kind);
        app.manage(Arc::clone(&analytics));
        let usage = Arc::new(AppUsage::new(Arc::clone(&analytics), paths.clone()));
        app.manage(Arc::clone(&usage));
        PanicReport::install(Arc::clone(&analytics));
        analytics.track(UsageEvent::new("app_started"));
        if let Some(upgrade) = analytics.launcher_upgrade(env!("CARGO_PKG_VERSION"), settings_existed) {
            analytics.track(upgrade);
        }
        if let Err(error) = AnalyticsSchedule::start(Arc::clone(&analytics)) {
            curia::warn!("the usage schedule did not start", { error: error.to_string() });
        }

        let cancel = CancelFlag::new();
        let services = CoreServices::new(paths, None, cancel.clone());
        let session: Arc<Session> = Arc::new(LauncherSession::new(
            services,
            TauriJobSink::new(app.handle().clone(), Arc::clone(&usage)),
            cancel,
        ));
        app.manage(Arc::clone(&session));

        // the plugin sets the process default keyring store; the service name is set once, here. The launcher starts
        // without it: agent and Stream Deck access then read as off.
        if let Err(error) = app.keyring().initialize_service(GateEntry::SERVICE.to_string()) {
            curia::warn!("the keyring service did not start, so agent and Stream Deck access may not work", { error: error.to_string() });
        }
        app.manage(AgentAccess::new(HubHost::url_for(HubHost::PORT)));
        let local_app_data = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from);
        let launcher = ControlsAccess::launcher_path(
            PackageContext::new().is_packaged(),
            &std::env::current_exe().unwrap_or_default(),
            local_app_data.as_deref(),
        );
        app.manage(ControlsAccess::new(HubHost::controls_url_for(HubHost::PORT), launcher));

        let controls_gate = HubGate::controls_shared();
        let hub = match HubHost::start(
            HubHost::PORT,
            LauncherNode::new_shared(AppLauncherPort::new_shared(
                app.handle().clone(),
                Arc::clone(&session),
                Arc::clone(&usage),
                Arc::clone(&controls_gate),
            )),
            HubGate::windows_shared(),
            controls_gate,
        ) {
            Ok(host) => Some(host),
            Err(error) => {
                curia::warn!("the hub node did not start", { error: error.to_string() });
                None
            }
        };
        app.manage(HubSlot::new(hub));

        app.manage(LauncherUpdater::new(app.handle().clone(), kind));

        RegistrySchedule::start(Arc::clone(&session))?;

        // finishing a cut-off install can take a while, so it runs off the window thread; a launch from the command
        // line waits for it
        let request = LaunchArgs::parse(&args);
        let handle = app.handle().clone();
        std::thread::Builder::new().name("launcher-recover".to_string()).spawn(move || {
            session.recover_install();
            if let Some(request) = request {
                Self::launch_requested(&handle, request);
            }
        })?;
        Ok(())
    }
}
