use std::collections::BTreeMap;

use super::{HeldFile, ModDocument, PublishedTree};

/// Every byte of `preview/`, ready to be written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewTree {
    pub held: HeldFile,
    // each document with its file text
    pub documents: Vec<(ModDocument, Vec<u8>)>,
    pub icons: BTreeMap<(String, String), Vec<u8>>,
    pub derived: PublishedTree,
}
