use crate::structs::{CatalogItems, CatalogRefusal};

/// The catalog items one mod adds to the game's discovery catalog answer; a mod that is disabled loses them.
#[derive(Default)]
pub struct ServerCatalog {
    // (mod index, items) of the holder.
    held: Option<(usize, CatalogItems)>,
}

impl ServerCatalog {
    pub fn new() -> Self {
        Self::default()
    }

    /// The mod at `owner` sets the items in `text`; an empty `text` withdraws them when `owner` holds them.
    pub fn set(&mut self, owner: usize, text: &str) -> Result<(), CatalogRefusal> {
        if matches!(&self.held, Some((holder, _)) if *holder != owner) {
            return Err(CatalogRefusal::HeldByOther);
        }
        if text.is_empty() {
            self.held = None;
            return Ok(());
        }
        self.held = Some((owner, CatalogItems::parse(text)?));
        Ok(())
    }

    /// The mod at `owner` ends its hold; whether it held the items.
    pub fn clear(&mut self, owner: usize) -> bool {
        if matches!(&self.held, Some((holder, _)) if *holder == owner) {
            self.held = None;
            return true;
        }
        false
    }

    /// The items now held, if any.
    pub fn items(&self) -> Option<&CatalogItems> {
        self.held.as_ref().map(|(_, items)| items)
    }
}
