use crate::services::ServerListRoute;
use crate::structs::SourceRefusal;

/// The base URL of the Servers tab's data: one mod holds it at a time; a mod that is disabled loses it. The holder
/// also decides whether the start screen's `MainMenu` layout goes to the base: off until it asks, and off again when
/// the source ends.
pub struct ServerListSource {
    // (mod index, base) of the holder.
    held: Option<(usize, String)>,
    // Whether the holder wants the `MainMenu` layout sent to the base.
    main_menu: bool,
}

impl ServerListSource {
    pub fn new() -> Self {
        Self { held: None, main_menu: false }
    }

    /// The mod at `owner` sets `base`; an empty `base` withdraws the source when `owner` holds it.
    pub fn set(&mut self, owner: usize, base: &str) -> Result<(), SourceRefusal> {
        if matches!(&self.held, Some((holder, _)) if *holder != owner) {
            return Err(SourceRefusal::HeldByOther);
        }
        if base.is_empty() {
            self.held = None;
            self.main_menu = false;
            return Ok(());
        }
        if !ServerListRoute::accepts_base(base) {
            return Err(SourceRefusal::BadBase);
        }
        if self.held.is_none() {
            self.main_menu = false;
        }
        self.held = Some((owner, base.to_string()));
        Ok(())
    }

    /// The holder at `owner` turns the `MainMenu` layout routing on or off. `NotHeld` when no source is held,
    /// `HeldByOther` when another mod holds it.
    pub fn set_main_menu(&mut self, owner: usize, enabled: bool) -> Result<(), SourceRefusal> {
        match &self.held {
            None => Err(SourceRefusal::NotHeld),
            Some((holder, _)) if *holder != owner => Err(SourceRefusal::HeldByOther),
            Some(_) => {
                self.main_menu = enabled;
                Ok(())
            }
        }
    }

    /// Whether the `MainMenu` layout goes to the base: a source is held and its holder asked for it.
    pub fn main_menu(&self) -> bool {
        self.held.is_some() && self.main_menu
    }

    /// The mod at `owner` ends its hold; whether it held the source.
    pub fn clear(&mut self, owner: usize) -> bool {
        if matches!(&self.held, Some((holder, _)) if *holder == owner) {
            self.held = None;
            self.main_menu = false;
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
