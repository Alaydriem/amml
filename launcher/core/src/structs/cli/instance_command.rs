use clap::Subcommand;

#[derive(Debug, Subcommand)]
pub enum InstanceCommand {
    /// One line per instance
    List,
    /// One instance with its mods
    Show { name: String },
    /// Make an instance with AMML, the core mods and the default mods
    New {
        /// The game version, for example 1.26.60.5
        game: String,
        name: String,
        #[arg(long)]
        preview: bool,
        /// An AMML version other than the newest one that fits
        #[arg(long)]
        amml: Option<String>,
        /// A local AMML release zip (with amml/amml-api.txt) instead of a registry release; makes a local build
        #[arg(long, conflicts_with = "amml")]
        amml_zip: Option<std::path::PathBuf>,
        /// Keep the game's data inside the instance instead of the shared data folder
        #[arg(long)]
        own_data: bool,
        /// Copy the mod settings and data of this instance; the new instance gets the source's listed mods
        #[arg(long)]
        copy_from: Option<String>,
    },
    /// Copy each mod's settings and data from one instance into the same mods of another
    CopySettings {
        from: String,
        to: String,
        /// Copy; without it the command only prints what it would copy
        #[arg(long)]
        yes: bool,
    },
    /// Delete an instance (its own data goes with it; the shared data folder stays)
    Delete {
        name: String,
        /// The instance name again
        #[arg(long)]
        confirm: String,
    },
    /// List the instances to adopt, or adopt one
    Adopt {
        name: Option<String>,
        #[arg(long)]
        own_data: bool,
    },
}
