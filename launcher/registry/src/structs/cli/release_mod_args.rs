use clap::Args;

use super::AddModArgs;

#[derive(Debug, Args)]
pub struct ReleaseModArgs {
    #[command(flatten)]
    pub release: AddModArgs,
    /// The AMML tag the mod was built against
    #[arg(long)]
    pub amml: String,
}
