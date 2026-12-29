/// The text typed over a long list. An option matches when it holds that text anywhere, in either
/// case; spaces at the ends of the typed text do not count.
#[derive(PartialEq, Eq)]
pub(crate) struct DropdownFilter {
    needle: String,
}

impl DropdownFilter {
    pub(crate) fn new(typed: &str) -> Self {
        Self { needle: typed.trim().to_lowercase() }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.needle.is_empty()
    }

    pub(crate) fn matches(&self, text: &str) -> bool {
        text.to_lowercase().contains(&self.needle)
    }
}
