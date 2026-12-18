/// The rule that sends the Servers tab's HTTP calls to the base URL a mod holds, and the headers that never go with
/// such a call.
pub struct ServerListRoute;

impl ServerListRoute {
    const LAYOUT_HOST: &'static str = "layout.mktpl.minecraft-services.net";
    const GATHERINGS_PREFIX: &'static str = "gatherings";
    const GATHERINGS_SUFFIX: &'static str = ".franchise.minecraft-services.net";
    const PATHS: [&'static str; 7] = [
        "/api/v2.0/discovery/blob/client",
        "/api/v2.0/join/experience",
        "/api/v2.0/dataquery/playercounts",
        "/api/v1.0/layout/ServerTab",
        "/api/v1.0/layout/MainMenu",
        "/api/v1.0/layout/fabs",
        "/api/v1.0/layout/mcd_experiencepdp_",
    ];
    const CATALOG_PATH: &'static str = "/api/v2.0/discovery/blob/client";
    const MAIN_MENU_PATH: &'static str = "/api/v1.0/layout/MainMenu";
    const EXPERIENCE_PATH: &'static str = "/api/v2.0/join/experience";
    const LAYOUT_PATHS: [&'static str; 3] =
        ["/api/v1.0/layout/ServerTab", "/api/v1.0/layout/fabs", "/api/v1.0/layout/mcd_experiencepdp_"];
    const DROPPED_HEADERS: [&'static str; 2] = ["authorization", "session-id"];

    /// The URL to call instead of `url`: `base` without a trailing `/`, then the path and query of `url`. `None` when
    /// `url` is not an `https://` call of a Servers tab host and path, or when `base` is not an accepted base.
    pub fn rewrite(url: &str, base: &str) -> Option<String> {
        if !Self::accepts_base(base) {
            return None;
        }
        let rest = url.strip_prefix("https://")?;
        let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let (authority, tail) = rest.split_at(authority_end);
        if !Self::is_tab_host(authority) {
            return None;
        }
        let path_end = tail.find(['?', '#']).unwrap_or(tail.len());
        let path = &tail[..path_end];
        if !Self::PATHS.iter().any(|prefix| path.starts_with(prefix)) {
            return None;
        }
        Some(format!("{}{}", base.trim_end_matches('/'), tail))
    }

    /// Whether `url` is an `https://` call for the game's discovery catalog on a Servers tab host.
    pub fn is_catalog_call(url: &str) -> bool {
        let Some(rest) = url.strip_prefix("https://") else { return false };
        let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let (authority, tail) = rest.split_at(authority_end);
        Self::is_tab_host(authority) && tail.starts_with(Self::CATALOG_PATH)
    }

    /// Whether `url` is an `https://` call for a Servers tab layout (the tab, its fabs or a detail page) on a Servers
    /// tab host.
    pub fn is_layout_call(url: &str) -> bool {
        let Some(rest) = url.strip_prefix("https://") else { return false };
        let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let (authority, tail) = rest.split_at(authority_end);
        Self::is_tab_host(authority) && Self::LAYOUT_PATHS.iter().any(|path| tail.starts_with(path))
    }

    /// Whether `url` is an `https://` call for the start screen's `MainMenu` layout on a Servers tab host, with or
    /// without a query.
    pub fn is_main_menu_call(url: &str) -> bool {
        let Some(rest) = url.strip_prefix("https://") else { return false };
        let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let (authority, tail) = rest.split_at(authority_end);
        let path = tail.split(['?', '#']).next().unwrap_or("");
        Self::is_tab_host(authority) && path == Self::MAIN_MENU_PATH
    }

    /// Whether `url` is an `https://` call for a featured join's `join/experience` on a Servers tab host.
    pub fn is_experience_call(url: &str) -> bool {
        let Some(rest) = url.strip_prefix("https://") else { return false };
        let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let (authority, tail) = rest.split_at(authority_end);
        let path = tail.split(['?', '#']).next().unwrap_or("");
        Self::is_tab_host(authority) && path == Self::EXPERIENCE_PATH
    }

    /// Whether the header `name` is never passed on a rewritten call (any case).
    pub fn drops_header(name: &str) -> bool {
        Self::DROPPED_HEADERS.iter().any(|dropped| name.eq_ignore_ascii_case(dropped))
    }

    /// Whether `base` is `http://127.0.0.1:<port>`, `http://localhost:<port>` or `https://<host>[:<port>][/<path>]`.
    pub fn accepts_base(base: &str) -> bool {
        if let Some(rest) = base.strip_prefix("http://") {
            let (authority, _) = Self::split_authority(rest);
            return match authority.split_once(':') {
                Some((host, port)) => (host == "127.0.0.1" || host == "localhost") && Self::is_port(port),
                None => false,
            } && Self::clean_tail(rest);
        }
        if let Some(rest) = base.strip_prefix("https://") {
            let (authority, _) = Self::split_authority(rest);
            let (host, port) = match authority.split_once(':') {
                Some((host, port)) => (host, Some(port)),
                None => (authority, None),
            };
            let host_ok = !host.is_empty()
                && !host.starts_with(['.', '-'])
                && host.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
            return host_ok && port.is_none_or(Self::is_port) && Self::clean_tail(rest);
        }
        false
    }

    fn is_tab_host(authority: &str) -> bool {
        let host = authority.to_ascii_lowercase();
        if host == Self::LAYOUT_HOST {
            return true;
        }
        match host.strip_prefix(Self::GATHERINGS_PREFIX).and_then(|rest| rest.strip_suffix(Self::GATHERINGS_SUFFIX)) {
            Some(middle) => middle.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.'),
            None => false,
        }
    }

    fn split_authority(rest: &str) -> (&str, &str) {
        rest.split_at(rest.find('/').unwrap_or(rest.len()))
    }

    // No query, fragment, userinfo or whitespace anywhere in the base.
    fn clean_tail(rest: &str) -> bool {
        !rest.chars().any(|c| matches!(c, '?' | '#' | '@') || c.is_whitespace() || c.is_control())
    }

    fn is_port(port: &str) -> bool {
        !port.is_empty()
            && port.len() <= 5
            && port.bytes().all(|b| b.is_ascii_digit())
            && matches!(port.parse::<u16>(), Ok(value) if value != 0)
    }
}
