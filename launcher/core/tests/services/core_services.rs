use crate::support::{FakeServer, RegistryTree, Roots};
use amml_gdk::CancelFlag;
use amml_launcher_core::{CoreServices, LauncherError, LauncherSettings, RegistryRef, RegistryStatus, SettingsStore};

#[test]
fn settings_name_the_official_override_first_when_one_is_given() -> Result<(), LauncherError> {
    let root = tempfile::tempdir().map_err(LauncherError::from)?;
    let services =
        CoreServices::new(Roots::paths(root.path()), Some("https://127.0.0.1:1/".to_string()), CancelFlag::new());
    let settings = services.settings()?;
    assert!(settings.registries[0].is_official());
    assert_eq!(settings.registries[0].base, "https://127.0.0.1:1/");
    Ok(())
}

#[test]
fn settings_keep_the_real_official_registry_without_an_override() -> Result<(), LauncherError> {
    let root = tempfile::tempdir().map_err(LauncherError::from)?;
    let services = CoreServices::new(Roots::paths(root.path()), None, CancelFlag::new());
    let settings = services.settings()?;
    assert_eq!(settings.registries[0].base, amml_launcher_core::LauncherSettings::OFFICIAL_REGISTRY);
    Ok(())
}

// the official registry is served by `server`; the settings file holds `early_amml`
fn early_services(
    root: &std::path::Path,
    server: &FakeServer,
    early_amml: bool,
) -> Result<CoreServices, LauncherError> {
    let paths = Roots::paths(root);
    let other = RegistryRef::parse(&format!("{}mine/", LauncherSettings::OFFICIAL_REGISTRY))?;
    let mut settings = LauncherSettings::new(vec![other], false, None);
    settings.early_amml = early_amml;
    SettingsStore::new(paths.clone()).save(&settings)?;
    Ok(CoreServices::new(paths, Some(server.base()), CancelFlag::new()))
}

fn official_status(services: &CoreServices) -> Result<RegistryStatus, LauncherError> {
    let mut catalogue = services.catalogue()?;
    let client = catalogue.registries_mut().official_mut().ok_or_else(|| LauncherError::UnknownMod("none".into()))?;
    Ok(client.refresh())
}

#[test]
fn only_the_official_registry_is_read_early() -> Result<(), LauncherError> {
    let root = tempfile::tempdir().map_err(LauncherError::from)?;
    let server = FakeServer::start(vec![]);
    let tree = RegistryTree::build("Early", &RegistryTree::amml(Vec::new()), &[]);
    RegistryTree::serve_below(&server, "preview/", &tree);
    let services = early_services(root.path(), &server, true)?;

    let settings = services.settings()?;
    assert_eq!(settings.registries[0].url("registry.json"), format!("{}registry.json", server.base()));

    let mut catalogue = services.catalogue()?;
    let urls: Vec<String> =
        catalogue.registries_mut().clients_mut().iter().map(|client| client.registry().url("registry.json")).collect();
    assert_eq!(
        urls,
        vec![
            format!("{}preview/registry.json", server.base()),
            format!("{}mine/registry.json", LauncherSettings::OFFICIAL_REGISTRY),
        ]
    );
    assert_eq!(official_status(&services)?, RegistryStatus::Ok);
    assert_eq!(server.count("/preview/registry.json"), 1);
    assert_eq!(server.count("/registry.json"), 0);
    Ok(())
}

#[test]
fn an_early_registry_that_cannot_be_read_does_not_fall_back_to_the_public_one() -> Result<(), LauncherError> {
    let root = tempfile::tempdir().map_err(LauncherError::from)?;
    let server = FakeServer::start(vec![]);
    RegistryTree::publish(&server, "Public", &RegistryTree::amml(Vec::new()), &[]);
    let services = early_services(root.path(), &server, true)?;

    assert!(matches!(official_status(&services)?, RegistryStatus::Broken { .. }));
    assert_eq!(server.count("/registry.json"), 0);
    Ok(())
}

#[test]
fn the_early_and_the_public_copy_do_not_share_a_cache() -> Result<(), LauncherError> {
    for read_early in [true, false] {
        let root = tempfile::tempdir().map_err(LauncherError::from)?;
        let server = FakeServer::start(vec![]);
        let tree = RegistryTree::publish(&server, "Public", &RegistryTree::amml(Vec::new()), &[]);
        RegistryTree::serve_below(&server, "preview/", &tree);
        let services = early_services(root.path(), &server, read_early)?;
        assert_eq!(official_status(&services)?, RegistryStatus::Ok);
        let base = server.base();
        drop(server);

        let paths = Roots::paths(root.path());
        let store = SettingsStore::new(paths.clone());
        assert!(matches!(official_status(&services)?, RegistryStatus::Stale { .. }));
        let mut settings = store.load()?;
        settings.early_amml = !read_early;
        store.save(&settings)?;
        let other = CoreServices::new(paths, Some(base), CancelFlag::new());
        assert_eq!(official_status(&other)?, RegistryStatus::Offline, "read early first: {read_early}");
    }
    Ok(())
}
