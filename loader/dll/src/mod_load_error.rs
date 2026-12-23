use std::path::PathBuf;

use amml_abi::AmmlStatus;
use amml_runtime::AmmlVersion;

/// Why a mod did not load or enable, or was not disabled.
#[derive(Debug, thiserror::Error)]
pub enum ModLoadError {
    #[error("cannot load {path}: {source}")]
    Library { path: PathBuf, source: std::io::Error },
    #[error("the DLL has no export `{0}`")]
    MissingExport(&'static str),
    #[error("the mod needs API version {needs} and this loader has version {loader}")]
    VersionMismatch { needs: u32, loader: u32 },
    #[error("the mod needs AMML {needs} or newer and this loader is {loader}")]
    AmmlTooOld { needs: AmmlVersion, loader: AmmlVersion },
    #[error("the mod was built for an older loader (API {found}), this loader needs API 2")]
    OlderMod { found: u32 },
    #[error("the manifest says `{manifest}` but the mod reports `{reported}`")]
    IdMismatch { manifest: String, reported: String },
    #[error("`{call}` returned status {status:?}")]
    Call { call: &'static str, status: AmmlStatus },
    #[error("`amml_mod_load` returned OK but left the info block empty")]
    EmptyInfo,
    #[error("a folder path of the mod is not valid UTF-8")]
    PathNotUtf8,
    #[error("the loader already holds {0} mods")]
    TooMany(usize),
    #[error("feature `{feature}` requires the event `{event}`, which this game build does not offer")]
    RequiredEvent { feature: String, event: String },
    #[error("feature `{feature}` requires the area `{area}`, which this game build does not offer")]
    RequiredArea { feature: String, area: String },
    #[error("`amml_mod_disable` was not called, the GPU may still use the objects of the mod")]
    GpuBusy,
}

impl ModLoadError {
    /// The status that describes this error.
    pub fn status(&self) -> AmmlStatus {
        match self {
            Self::VersionMismatch { .. } | Self::AmmlTooOld { .. } | Self::OlderMod { .. } => {
                AmmlStatus::VERSION_MISMATCH
            }
            Self::Call { status, .. } => *status,
            Self::RequiredEvent { .. } | Self::RequiredArea { .. } => AmmlStatus::NOT_AVAILABLE,
            Self::Library { .. }
            | Self::MissingExport(_)
            | Self::IdMismatch { .. }
            | Self::EmptyInfo
            | Self::PathNotUtf8
            | Self::TooMany(_)
            | Self::GpuBusy => AmmlStatus::FAILED,
        }
    }
}
