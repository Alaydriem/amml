use amml_abi::{AmmlImageView, AmmlNetworkTable, AmmlPlayerListEntry, AmmlStatus, AmmlStr};

use crate::{Boundary, LoaderState, NetworkAdapter};

const TABLE_VERSION: u32 = 5;

pub(crate) static NETWORK: AmmlNetworkTable = AmmlNetworkTable {
    size: AmmlNetworkTable::SIZE_V5,
    version: TABLE_VERSION,
    player_list_entry: NetworkTable::player_list_entry,
    player_list_text: NetworkTable::player_list_text,
    player_skin: NetworkTable::player_skin,
    skin_image: NetworkTable::skin_image,
    skin_animated_count: NetworkTable::skin_animated_count,
    skin_animated: NetworkTable::skin_animated,
    skin_is_persona: NetworkTable::skin_is_persona,
    skin_geometry_name: NetworkTable::skin_geometry_name,
    skin_geometry_json: NetworkTable::skin_geometry_json,
    skin_is_premium: NetworkTable::skin_is_premium,
    skin_resource_patch: NetworkTable::skin_resource_patch,
    protocol_version: Some(NetworkTable::protocol_version),
    set_client_chunk_cache: Some(NetworkTable::set_client_chunk_cache),
    set_server_list_source: Some(NetworkTable::set_server_list_source),
    set_server_catalog: Some(NetworkTable::set_server_catalog),
    set_main_menu: Some(NetworkTable::set_main_menu),
};

/// The network table behind `AmmlServices::network`, and its `extern "C"` functions. Each function checks its output
/// pointers (`INVALID_ARGUMENT`), then delegates to `NetworkAdapter` inside the boundary. The player list and skin
/// reads answer only on the thread that runs a network event, inside the dispatch of that event (`REFUSED` otherwise);
/// `protocol_version`, `set_server_list_source`, `set_server_catalog` and `set_main_menu` answer on any thread and `set_client_chunk_cache` on the game thread. With no network adapter
/// every call gives `NOT_AVAILABLE`.
pub struct NetworkTable;

impl NetworkTable {
    unsafe extern "C" fn player_list_entry(index: u32, out: *mut AmmlPlayerListEntry) -> AmmlStatus {
        Self::write(out, |adapter| adapter.entry(index))
    }

    unsafe extern "C" fn player_list_text(index: u32, field: u8, out: *mut AmmlStr) -> AmmlStatus {
        Self::write(out, |adapter| adapter.entry_text(index, field))
    }

    unsafe extern "C" fn player_skin(out_uuid: *mut [u8; 16], out_skin: *mut u64) -> AmmlStatus {
        Boundary::guard(|| {
            if out_uuid.is_null() || out_skin.is_null() {
                return AmmlStatus::INVALID_ARGUMENT;
            }
            match NetworkAdapter::with(Err(AmmlStatus::NOT_AVAILABLE), NetworkAdapter::skin_event) {
                Ok((uuid, skin)) => {
                    // SAFETY: both outputs are non-null and the caller promises they are writable.
                    unsafe {
                        out_uuid.write(uuid);
                        out_skin.write(skin);
                    }
                    AmmlStatus::OK
                }
                Err(status) => status,
            }
        })
    }

    unsafe extern "C" fn skin_image(skin: u64, out: *mut AmmlImageView) -> AmmlStatus {
        Self::write(out, |adapter| adapter.skin_image(skin))
    }

    unsafe extern "C" fn skin_animated_count(skin: u64, out: *mut u32) -> AmmlStatus {
        Self::write(out, |adapter| adapter.skin_animated_count(skin))
    }

    unsafe extern "C" fn skin_animated(
        skin: u64,
        index: u32,
        out_kind: *mut u32,
        out: *mut AmmlImageView,
    ) -> AmmlStatus {
        Boundary::guard(|| {
            if out_kind.is_null() || out.is_null() {
                return AmmlStatus::INVALID_ARGUMENT;
            }
            match NetworkAdapter::with(Err(AmmlStatus::NOT_AVAILABLE), |adapter| adapter.skin_animated(skin, index)) {
                Ok((kind, view)) => {
                    // SAFETY: both outputs are non-null and the caller promises they are writable.
                    unsafe {
                        out_kind.write(kind);
                        out.write(view);
                    }
                    AmmlStatus::OK
                }
                Err(status) => status,
            }
        })
    }

    unsafe extern "C" fn skin_is_persona(skin: u64, out: *mut u8) -> AmmlStatus {
        Self::write(out, |adapter| adapter.skin_is_persona(skin).map(u8::from))
    }

    unsafe extern "C" fn skin_geometry_name(skin: u64, out: *mut AmmlStr) -> AmmlStatus {
        Self::write(out, |adapter| adapter.skin_geometry_name(skin))
    }

    unsafe extern "C" fn skin_geometry_json(skin: u64, out: *mut AmmlStr) -> AmmlStatus {
        Self::write(out, |adapter| adapter.skin_geometry_json(skin))
    }

    unsafe extern "C" fn skin_is_premium(skin: u64, out: *mut u8) -> AmmlStatus {
        Self::write(out, |adapter| adapter.skin_is_premium(skin).map(u8::from))
    }

    unsafe extern "C" fn skin_resource_patch(skin: u64, out: *mut AmmlStr) -> AmmlStatus {
        Self::write(out, |adapter| adapter.skin_resource_patch(skin))
    }

    unsafe extern "C" fn protocol_version(out: *mut u32) -> AmmlStatus {
        Self::write(out, NetworkAdapter::protocol_version)
    }

    unsafe extern "C" fn set_client_chunk_cache(module: AmmlStr, enabled: u8) -> AmmlStatus {
        Boundary::guard(|| {
            let Some(state) = LoaderState::get() else { return AmmlStatus::FAILED };
            // SAFETY: the caller promises `module` is valid for the call.
            let owner = match unsafe { module.as_str() }.and_then(|module| state.live_mod(module)) {
                Ok(owner) => owner,
                Err(status) => return status,
            };
            match NetworkAdapter::with(Err(AmmlStatus::NOT_AVAILABLE), |adapter| {
                adapter.set_client_chunk_cache(owner, enabled != 0)
            }) {
                Ok(()) => AmmlStatus::OK,
                Err(status) => status,
            }
        })
    }

    unsafe extern "C" fn set_server_list_source(module: AmmlStr, base: AmmlStr) -> AmmlStatus {
        Boundary::guard(|| {
            let Some(state) = LoaderState::get() else { return AmmlStatus::FAILED };
            // SAFETY: the caller promises `module` is valid for the call.
            let owner = match unsafe { module.as_str() }.and_then(|module| state.live_mod(module)) {
                Ok(owner) => owner,
                Err(status) => return status,
            };
            // SAFETY: the caller promises `base` is valid for the call.
            let base = match unsafe { base.as_str() } {
                Ok(base) => base,
                Err(status) => return status,
            };
            match NetworkAdapter::with(Err(AmmlStatus::NOT_AVAILABLE), |adapter| {
                adapter.set_server_list_source(owner, base)
            }) {
                Ok(()) => AmmlStatus::OK,
                Err(status) => status,
            }
        })
    }

    unsafe extern "C" fn set_server_catalog(module: AmmlStr, items: AmmlStr) -> AmmlStatus {
        Boundary::guard(|| {
            let Some(state) = LoaderState::get() else { return AmmlStatus::FAILED };
            // SAFETY: the caller promises `module` is valid for the call.
            let owner = match unsafe { module.as_str() }.and_then(|module| state.live_mod(module)) {
                Ok(owner) => owner,
                Err(status) => return status,
            };
            // SAFETY: the caller promises `items` is valid for the call.
            let items = match unsafe { items.as_str() } {
                Ok(items) => items,
                Err(status) => return status,
            };
            match NetworkAdapter::with(Err(AmmlStatus::NOT_AVAILABLE), |adapter| {
                adapter.set_server_catalog(owner, items)
            }) {
                Ok(()) => AmmlStatus::OK,
                Err(status) => status,
            }
        })
    }

    unsafe extern "C" fn set_main_menu(module: AmmlStr, enabled: u8) -> AmmlStatus {
        Boundary::guard(|| {
            let Some(state) = LoaderState::get() else { return AmmlStatus::FAILED };
            // SAFETY: the caller promises `module` is valid for the call.
            let owner = match unsafe { module.as_str() }.and_then(|module| state.live_mod(module)) {
                Ok(owner) => owner,
                Err(status) => return status,
            };
            match NetworkAdapter::with(Err(AmmlStatus::NOT_AVAILABLE), |adapter| {
                adapter.set_main_menu(owner, enabled != 0)
            }) {
                Ok(()) => AmmlStatus::OK,
                Err(status) => status,
            }
        })
    }

    // Checks `out`, runs `read` on the adapter and writes its value to `out`, all inside the boundary.
    fn write<T>(out: *mut T, read: impl FnOnce(&NetworkAdapter) -> Result<T, AmmlStatus>) -> AmmlStatus {
        Boundary::guard(|| {
            if out.is_null() {
                return AmmlStatus::INVALID_ARGUMENT;
            }
            match NetworkAdapter::with(Err(AmmlStatus::NOT_AVAILABLE), read) {
                Ok(value) => {
                    // SAFETY: `out` is non-null and the caller promises it is writable.
                    unsafe { out.write(value) };
                    AmmlStatus::OK
                }
                Err(status) => status,
            }
        })
    }
}
