use std::cell::{Cell, RefCell};

use crate::TintLines;

/// The biome tint side of a `FakeGame`: the tint the mod set, how many set calls the loader accepted, and whether set
/// calls are refused.
#[derive(Default)]
pub(crate) struct FakeBiomeTint {
    tint: RefCell<Option<(String, [u8; 3], TintLines)>>,
    calls: Cell<usize>,
    refused: Cell<bool>,
}

impl FakeBiomeTint {
    pub(crate) fn tint(&self) -> Option<(String, [u8; 3], TintLines)> {
        self.tint.borrow().clone()
    }

    pub(crate) fn set(&self, tint: Option<(String, [u8; 3], TintLines)>) {
        self.calls.set(self.calls.get() + 1);
        *self.tint.borrow_mut() = tint;
    }

    pub(crate) fn calls(&self) -> usize {
        self.calls.get()
    }

    pub(crate) fn refused(&self) -> bool {
        self.refused.get()
    }

    pub(crate) fn set_refused(&self, refused: bool) {
        self.refused.set(refused);
    }
}
