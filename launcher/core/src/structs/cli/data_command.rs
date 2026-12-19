use clap::Subcommand;
use std::path::PathBuf;

#[derive(Debug, Subcommand)]
pub enum DataCommand {
    /// The world folders that can be copied
    Candidates,
    /// Copy a world folder into the shared data folder
    Copy { source: PathBuf },
    /// Import .mcpack, .mcaddon and .mcworld files into a data folder; prints the review, writes only with --yes
    Import {
        files: Vec<PathBuf>,
        /// `shared`, or the name of an instance with its own data folder
        #[arg(long)]
        target: String,
        #[arg(long)]
        yes: bool,
    },
}
