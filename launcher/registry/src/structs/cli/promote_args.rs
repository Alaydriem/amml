use std::path::PathBuf;

use clap::Args;

#[derive(Debug, Args)]
pub struct PromoteArgs {
    /// The registry tree folder (holds mods/, icons/, registry.json)
    #[arg(long)]
    pub tree: PathBuf,
    /// The allow list, mods.hcl
    #[arg(long)]
    pub allow: PathBuf,
    /// The repo that made the release, owner/name
    #[arg(long)]
    pub repo: String,
    /// The held AMML version to make public
    #[arg(long)]
    pub version: String,
    /// The publish time, RFC 3339 UTC; default is the clock
    #[arg(long)]
    pub now: Option<String>,
}
