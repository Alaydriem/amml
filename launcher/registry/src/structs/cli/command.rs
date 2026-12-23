use clap::Subcommand;

use super::{
    AddAmmlArgs, AddModArgs, BuildTreeArgs, DropHeldArgs, LintManifestArgs, NextTagArgs, PromoteArgs, ReleaseModArgs,
};

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Checks a mod release and adds it to the tree. Exit 0 changed, 10 unchanged, 1 error
    AddMod(AddModArgs),
    /// Checks an AMML release and adds it to the tree. Exit 0 changed, 10 unchanged, 1 error
    AddAmml(AddAmmlArgs),
    /// Checks an AMML release and holds it for the preview. Exit 0 changed, 10 unchanged, 1 error
    HoldAmml(AddAmmlArgs),
    /// Adds a mod release to the tree, or holds it when its AMML is held. Exit 0 changed, 10 unchanged, 1 error
    ReleaseMod(ReleaseModArgs),
    /// Makes a held AMML release and its held mods public. Exit 0 changed, 10 unchanged, 1 error
    Promote(PromoteArgs),
    /// Removes a held AMML release or a held mod release. Exit 0 changed, 1 error
    DropHeld(DropHeldArgs),
    /// Prints the next free registry release tag for a date
    NextTag(NextTagArgs),
    /// Checks the listing in a mod amml.hcl, as the release workflow does
    LintManifest(LintManifestArgs),
    /// Regenerates registry.json, names.json and the index pages from the mod documents
    BuildTree(BuildTreeArgs),
}
