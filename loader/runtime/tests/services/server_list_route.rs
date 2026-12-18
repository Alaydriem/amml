use amml_runtime::ServerListRoute;

const BASE: &str = "http://127.0.0.1:9000/";

#[test]
fn rewrites_each_servers_tab_path() {
    let paths = [
        "/api/v2.0/discovery/blob/client",
        "/api/v2.0/join/experience",
        "/api/v2.0/dataquery/playercounts",
        "/api/v1.0/layout/ServerTab",
        "/api/v1.0/layout/fabs",
        "/api/v1.0/layout/mcd_experiencepdp_abc",
    ];
    let hosts = ["layout.mktpl.minecraft-services.net", "gatherings.franchise.minecraft-services.net"];
    for host in hosts {
        for path in paths {
            let url = format!("https://{host}{path}?x=1");
            assert_eq!(ServerListRoute::rewrite(&url, BASE), Some(format!("http://127.0.0.1:9000{path}?x=1")), "{url}");
        }
    }
    assert_eq!(
        ServerListRoute::rewrite(
            "https://layout.mktpl.minecraft-services.net/api/v1.0/layout/fabs",
            "http://localhost:1"
        ),
        Some("http://localhost:1/api/v1.0/layout/fabs".to_string())
    );
}

#[test]
fn rewrites_the_main_menu_layout() {
    let url = "https://layout.mktpl.minecraft-services.net/api/v1.0/layout/MainMenu?x=1";
    assert_eq!(
        ServerListRoute::rewrite(url, "http://127.0.0.1:5000"),
        Some("http://127.0.0.1:5000/api/v1.0/layout/MainMenu?x=1".to_string())
    );
    assert!(!ServerListRoute::is_layout_call(url));
}

#[test]
fn leaves_other_hosts_and_paths() {
    for url in [
        "https://layout.mktpl.minecraft-services.net/api/v1.0/session/start",
        "https://authorization.franchise.minecraft-services.net/api/v1.0/layout/fabs",
        "http://gatherings.franchise.minecraft-services.net/api/v2.0/join/experience",
        "https://evilminecraft-services.net/api/v1.0/layout/fabs",
        "https://layout.mktpl.minecraft-services.net.example.com/api/v1.0/layout/fabs",
        "",
    ] {
        assert_eq!(ServerListRoute::rewrite(url, BASE), None, "{url}");
    }
}

#[test]
fn layout_calls_are_only_the_three_layout_paths_on_a_tab_host() {
    let paths = ["/api/v1.0/layout/ServerTab", "/api/v1.0/layout/fabs", "/api/v1.0/layout/mcd_experiencepdp_abc"];
    for host in ["layout.mktpl.minecraft-services.net", "gatherings.franchise.minecraft-services.net"] {
        for path in paths {
            let url = format!("https://{host}{path}?x=1");
            assert!(ServerListRoute::is_layout_call(&url), "{url}");
        }
    }
    for url in [
        "https://gatherings.franchise.minecraft-services.net/api/v2.0/discovery/blob/client",
        "https://gatherings.franchise.minecraft-services.net/api/v2.0/join/experience",
        "https://gatherings.franchise.minecraft-services.net/api/v2.0/dataquery/playercounts",
        "http://layout.mktpl.minecraft-services.net/api/v1.0/layout/ServerTab",
        "https://evilminecraft-services.net/api/v1.0/layout/fabs",
    ] {
        assert!(!ServerListRoute::is_layout_call(url), "{url}");
    }
}

#[test]
fn drops_token_headers_in_any_case() {
    assert!(ServerListRoute::drops_header("authorization"));
    assert!(ServerListRoute::drops_header("Authorization"));
    assert!(ServerListRoute::drops_header("SESSION-ID"));
    assert!(!ServerListRoute::drops_header("client-version"));
}

#[test]
fn accepts_only_loopback_http_or_https() {
    for base in ["http://127.0.0.1:1", "http://localhost:8787", "https://example.net/x"] {
        assert!(ServerListRoute::accepts_base(base), "{base}");
    }
    for base in
        ["http://example.net", "ftp://127.0.0.1", "", "http://127.0.0.1", "http://127.0.0.1:", "http://127.0.0.1:x"]
    {
        assert!(!ServerListRoute::accepts_base(base), "{base}");
    }
}

#[test]
fn main_menu_calls_are_only_the_main_menu_layout() {
    for url in [
        "https://layout.mktpl.minecraft-services.net/api/v1.0/layout/MainMenu?x=1",
        "https://layout.mktpl.minecraft-services.net/api/v1.0/layout/MainMenu",
    ] {
        assert!(ServerListRoute::is_main_menu_call(url), "{url}");
    }
    for url in [
        "https://layout.mktpl.minecraft-services.net/api/v1.0/layout/ServerTab",
        "http://layout.mktpl.minecraft-services.net/api/v1.0/layout/MainMenu",
        "https://evilminecraft-services.net/api/v1.0/layout/MainMenu",
        "https://layout.mktpl.minecraft-services.net/api/v1.0/layout/MainMenuX",
    ] {
        assert!(!ServerListRoute::is_main_menu_call(url), "{url}");
    }
}

#[test]
fn experience_calls_are_only_the_join_experience_path() {
    assert!(ServerListRoute::is_experience_call(
        "https://gatherings.franchise.minecraft-services.net/api/v2.0/join/experience"
    ));
    for url in [
        "http://gatherings.franchise.minecraft-services.net/api/v2.0/join/experience",
        "https://evilminecraft-services.net/api/v2.0/join/experience",
        "https://gatherings.franchise.minecraft-services.net/api/v2.0/join/experiences",
        "https://tbs8.example.gg:19132/v1/join/1",
    ] {
        assert!(!ServerListRoute::is_experience_call(url), "{url}");
    }
}
