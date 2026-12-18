use amml_abi::{AmmlNetworkTable, AmmlStr};

use crate::ApiError;

/// The game's network settings (`Ctx::network`): the protocol number of the build and the client's chunk cache.
///
/// `protocol_version` needs `Area::NETWORK_PROTOCOL` and works on any thread. `set_client_chunk_cache` needs
/// `Area::NETWORK_CHUNK_CACHE` and runs on the game thread only. Without a network table of version 2 (a loader before
/// it) the first gives `None` and the second `NotAvailable`.
pub struct Network {
    table: Option<AmmlNetworkTable>,
    module: &'static str,
}

impl Network {
    pub(crate) fn new(table: Option<AmmlNetworkTable>, module: &'static str) -> Self {
        Self { table, module }
    }

    /// The network protocol number of the game build (for example 2225 on 26.63), the one the client sends in its first
    /// packet. `None` without the area.
    #[allow(unsafe_code)]
    pub fn protocol_version(&self) -> Option<u32> {
        let protocol_version = self.table.and_then(|table| table.protocol_version)?;
        let mut out = 0u32;
        // SAFETY: the table function is the loader's; `out` is a live local.
        let status = unsafe { protocol_version(&raw mut out) };
        status.is_ok().then_some(out)
    }

    /// Sets this mod's wish for the client's chunk (blob) cache. `false` asks that the client tells the server it has no
    /// cache: while any mod holds that wish, the loader writes `false` into every `ClientCacheStatusPacket` the client
    /// sends, before the game serializes it. `true` is the game's own behavior and does not override another mod's
    /// `false`. Calling again replaces the wish; this mod's disable ends it. The change applies to the next status packet
    /// the client sends; one already sent stays as it was. `Err(Refused)` off the game thread;
    /// `Err(NotReady)` before the first frame; `Err(NotAvailable)` without the area.
    #[allow(unsafe_code)]
    pub fn set_client_chunk_cache(&self, enabled: bool) -> Result<(), ApiError> {
        let Some(set) = self.table.and_then(|table| table.set_client_chunk_cache) else {
            return Err(ApiError::NotAvailable);
        };
        // SAFETY: the table function is the loader's; the module id lives for the call.
        let status = unsafe { set(AmmlStr::from_str(self.module), u8::from(enabled)) };
        ApiError::check(status)
    }

    /// Sets the base URL the Servers tab's data comes from: the loader sends the tab's calls to Microsoft's server
    /// list services to `base` (`http://127.0.0.1:<port>`, `http://localhost:<port>` or `https://<host>[:<port>][/<path>]`).
    /// An empty `base` withdraws it. One mod holds the source at a time; this mod's disable ends it. Works on any thread,
    /// also before the first frame. `Err(Loader(INVALID_ARGUMENT))` for a base that is not accepted; `Err(Refused)` when another mod
    /// holds the source; `Err(NotAvailable)` without the area `network.server_list`.
    #[allow(unsafe_code)]
    pub fn set_server_list_source(&self, base: &str) -> Result<(), ApiError> {
        let Some(set) = self.table.and_then(|table| table.set_server_list_source) else {
            return Err(ApiError::NotAvailable);
        };
        // SAFETY: the table function is the loader's; both strings live for the call.
        let status = unsafe { set(AmmlStr::from_str(self.module), AmmlStr::from_str(base)) };
        ApiError::check(status)
    }

    /// Sends the 26.71 start screen's `MainMenu` layout call to the `set_server_list_source` base (`true`) or leaves it to
    /// Microsoft (`false`, the default). Only the mod that holds the source can set it; withdrawing the source or this
    /// mod's disable turns it off. Any thread; the next `MainMenu` refresh follows it. `Err(Refused)` when this mod
    /// holds no source or another mod holds it; `Err(NotAvailable)` without the area `network.server_list` or on a
    /// loader before network table v5.
    #[allow(unsafe_code)]
    pub fn set_main_menu(&self, enabled: bool) -> Result<(), ApiError> {
        let Some(set) = self.table.and_then(|table| table.set_main_menu) else {
            return Err(ApiError::NotAvailable);
        };
        // SAFETY: the table function is the loader's; the module id lives for the call.
        let status = unsafe { set(AmmlStr::from_str(self.module), u8::from(enabled)) };
        ApiError::check(status)
    }

    /// Adds catalog items to the game's own discovery catalog: `items` is a JSON array of catalog items, each an object
    /// with a text `Id`. The game reads its catalog once, at start, and joins only experience ids it read then; items
    /// set before that read make their ids joinable for the whole session, whatever the Servers tab shows later. While
    /// items are held the catalog call goes to Microsoft (not to the `set_server_list_source` base) and the loader adds
    /// the items to its answer. An empty `items` withdraws them. One mod holds the catalog at a time; this mod's
    /// disable ends it. Any thread, also before the first frame. `Err(Loader(INVALID_ARGUMENT))` for items that are
    /// not such an array (at most 64 items, 256 KB); `Err(Refused)` when another mod holds the catalog;
    /// `Err(NotAvailable)` without the area `network.server_list` or on a loader before network table v4.
    #[allow(unsafe_code)]
    pub fn set_server_catalog(&self, items: &str) -> Result<(), ApiError> {
        let Some(set) = self.table.and_then(|table| table.set_server_catalog) else {
            return Err(ApiError::NotAvailable);
        };
        // SAFETY: the table function is the loader's; both strings live for the call.
        let status = unsafe { set(AmmlStr::from_str(self.module), AmmlStr::from_str(items)) };
        ApiError::check(status)
    }
}
