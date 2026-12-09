/// Why the server catalog refuses a call.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CatalogRefusal {
    #[error("another mod holds the server catalog")]
    HeldByOther,
    #[error("the items are not a JSON array of catalog items with an Id, or are too many or too large")]
    BadItems,
}
