/// Which row a long list scrolls to on the next pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DropdownReveal {
    /// The highlighted row in the middle of the list, as it opens or as the filter changes.
    Centre,
    /// The highlighted row just inside the list, as the keyboard moves it.
    Nearest,
}
