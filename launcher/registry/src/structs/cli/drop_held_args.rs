use std::path::PathBuf;

use clap::Args;

#[derive(Debug, Args)]
pub struct DropHeldArgs {
    /// The registry tree folder (holds mods/, icons/, registry.json)
    #[arg(long)]
    pub tree: PathBuf,
    /// The allow list, mods.hcl
    #[arg(long)]
    pub allow: PathBuf,
    /// The held version to remove
    #[arg(long)]
    pub version: String,
    /// The mod to remove; without a mod, the AMML release of this version and its mods go
    #[arg(long, requires = "name")]
    pub namespace: Option<String>,
    #[arg(long, requires = "namespace")]
    pub name: Option<String>,
    /// The publish time of the preview, RFC 3339 UTC; default is the clock
    #[arg(long)]
    pub now: Option<String>,
}
