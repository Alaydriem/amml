use crate::services::ServerListRoute;
use crate::structs::SourceRefusal;

/// The base URL of the Servers tab's data: one mod holds it at a time; a mod that is disabled loses it.
pub struct ServerListSource {
    // (mod index, base) of the holder.
    held: Option<(usize, String)>,
}

impl ServerListSource {
    pub fn new() -> Self {
        Self { held: None }
    }

    /// The mod at `owner` sets `base`; an empty `base` withdraws the source when `owner` holds it.
    pub fn set(&mut self, owner: usize, base: &str) -> Result<(), SourceRefusal> {
        if matches!(&self.held, Some((holder, _)) if *holder != owner) {
            return Err(SourceRefusal::HeldByOther);
        }
        if base.is_empty() {
            self.held = None;
            return Ok(());
        }
        if !ServerListRoute::accepts_base(base) {
            return Err(SourceRefusal::BadBase);
        }
        self.held = Some((owner, base.to_string()));
        Ok(())
    }

    /// The mod at `owner` ends its hold; whether it held the source.
    pub fn clear(&mut self, owner: usize) -> bool {
        if matches!(&self.held, Some((holder, _)) if *holder == owner) {
            self.held = None;
            return true;
        }
        false
    }

    /// The base URL now held, if any.
    pub fn base(&self) -> Option<&str> {
        self.held.as_ref().map(|(_, base)| base.as_str())
    }
}

impl Default for ServerListSource {
    fn default() -> Self {
        Self::new()
    }
}
