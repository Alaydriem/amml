use super::dropdown_reveal::DropdownReveal;

/// What an open list remembers between passes. It is dropped when the list closes.
#[derive(Debug, Clone)]
pub(crate) struct DropdownState {
    pub(crate) filter: String,
    /// The row the keyboard has reached, counted over the rows that match the filter.
    pub(crate) highlight: usize,
    /// How far down the list is scrolled.
    pub(crate) offset: f32,
    pub(crate) reveal: Option<DropdownReveal>,
    /// The field had the focus when the list opened, so it gets the focus back.
    pub(crate) from_keyboard: bool,
}

impl DropdownState {
    pub(crate) fn new(highlight: usize, from_keyboard: bool) -> Self {
        let reveal = Some(DropdownReveal::Centre);
        Self { filter: String::new(), highlight, offset: 0.0, reveal, from_keyboard }
    }

    /// Scrolls so that the highlighted row shows in a list `view` high with `count` rows `row` high.
    pub(crate) fn scroll_to_highlight(&mut self, reveal: DropdownReveal, row: f32, view: f32, count: usize) {
        let top = self.highlight as f32 * row;
        let offset = match reveal {
            DropdownReveal::Centre => top - ((view / row - 1.0) / 2.0).floor() * row,
            DropdownReveal::Nearest => self.offset.min(top).max(top + row - view),
        };
        self.offset = offset.min(count as f32 * row - view).max(0.0);
    }
}
