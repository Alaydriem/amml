use std::collections::HashSet;

use crate::PingTarget;

/// What the game's server status pings showed about each address, and the scheme a join to it must use.
///
/// The game pings a listed server with `GET <scheme>://<host>:<port>/v1/join`, trying https first and http after. A
/// join from a featured entry always posts to `https://<host>:<port>/v1/join/<id>`; a server that only answered over
/// http cannot take it, so that join is sent over http instead, as the game itself does for a saved server.
///
/// Some builds ping only Microsoft's featured servers. So a join that comes right after a `join/experience` call the
/// mod answered is also sent over http, unless its address answered a ping over https.
#[derive(Debug, Default)]
pub struct JoinSchemeBook {
    plain: HashSet<String>,
    secure: HashSet<String>,
    routed_experience: bool,
}

impl JoinSchemeBook {
    const PING_PATH: &'static str = "/v1/join";
    const JOIN_PREFIX: &'static str = "/v1/join/";

    pub fn new() -> Self {
        Self::default()
    }

    // The scheme, the address and the path of an http or https URL, without its query.
    fn split(url: &str) -> Option<(bool, &str, &str)> {
        let (secure, rest) = if let Some(rest) = url.strip_prefix("https://") {
            (true, rest)
        } else {
            (false, url.strip_prefix("http://")?)
        };
        let rest = rest.split(['?', '#']).next().unwrap_or("");
        let (address, path) = rest.find('/').map_or((rest, ""), |at| (&rest[..at], &rest[at..]));
        if address.is_empty() {
            return None;
        }
        Some((secure, address, path))
    }

    /// The pinged address when `url` is a status ping.
    pub fn ping_of(url: &str) -> Option<PingTarget> {
        let (secure, address, path) = Self::split(url)?;
        (path == Self::PING_PATH).then(|| PingTarget { address: address.to_ascii_lowercase(), secure })
    }

    /// Notes that a ping to `target` was answered with a success status.
    pub fn record_answer(&mut self, target: &PingTarget) {
        let set = if target.secure { &mut self.secure } else { &mut self.plain };
        set.insert(target.address.clone());
    }

    /// Notes a featured join's `join/experience` call, and whether it went to the mod's base.
    pub fn note_experience_call(&mut self, routed: bool) {
        self.routed_experience = routed;
    }

    /// The http URL to post a join to instead of `url`, when `url` is an https join to an address that answered only
    /// over http, or that follows a routed `join/experience` call and never answered over https. An https join ends
    /// what the last `join/experience` call showed.
    pub fn join_url(&mut self, url: &str) -> Option<String> {
        let (secure, address, path) = Self::split(url)?;
        let id = path.strip_prefix(Self::JOIN_PREFIX)?;
        if !secure || id.is_empty() {
            return None;
        }
        let routed = std::mem::take(&mut self.routed_experience);
        let address = address.to_ascii_lowercase();
        if self.secure.contains(&address) || !(routed || self.plain.contains(&address)) {
            return None;
        }
        Some(format!("http://{}", &url["https://".len()..]))
    }
}
