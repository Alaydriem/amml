use egui::{Key, Modifiers, Ui};

/// The keys an open list acts on, taken out of one pass of input.
#[derive(Debug, Clone, Copy)]
pub(crate) struct DropdownKeys {
    pub(crate) down: bool,
    pub(crate) up: bool,
    pub(crate) enter: bool,
    pub(crate) escape: bool,
}

impl DropdownKeys {
    /// Uses the keys up, so the filter field and whatever is behind the list do not act on them.
    pub(crate) fn take(ui: &Ui) -> Self {
        ui.input_mut(|input| Self {
            down: input.consume_key(Modifiers::NONE, Key::ArrowDown),
            up: input.consume_key(Modifiers::NONE, Key::ArrowUp),
            enter: input.consume_key(Modifiers::NONE, Key::Enter),
            escape: input.consume_key(Modifiers::NONE, Key::Escape),
        })
    }

    pub(crate) fn any(self) -> bool {
        self.down || self.up || self.enter || self.escape
    }
}
