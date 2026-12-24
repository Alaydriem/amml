use amml_msvc::MsvcString;

use crate::{LoaderState, ObjectRead};

/// Finds the item on the cursor in a mesh batch of the UI: the container screens draw it as the one custom component
/// whose control is named `selected_item_icon`.
///
/// `components` is the offset of the component vector in a `ComponentRenderBatch`, `owner` the offset of the control
/// in a component and `name` the offset of the name in a control.
pub struct HeldItemBatch {
    components: usize,
    owner: usize,
    name: usize,
}

impl HeldItemBatch {
    const CONTROL: &'static [u8] = b"selected_item_icon";
    // More components than any batch of the game has; a vector that claims more is not walked past it.
    const MAX_COMPONENTS: usize = 4096;

    /// The reader with the resolved offsets; `None` when one is missing.
    pub fn new(state: &LoaderState) -> Option<Self> {
        let value = |name: &str| state.resolve(name).ok().and_then(|value| usize::try_from(value).ok());
        Some(Self {
            components: value("ComponentRenderBatch.mComponents")?,
            owner: value("UIComponent.mOwner")?,
            name: value("UIControl.mName")?,
        })
    }

    /// Whether the batch at `batch` draws the item on the cursor.
    ///
    /// # Safety
    /// `batch` is the address of a live `ComponentRenderBatch`, and so are its components and their controls for the
    /// call.
    #[allow(unsafe_code)]
    pub unsafe fn holds_held_item(&self, batch: usize) -> bool {
        // SAFETY: the caller guarantees a live batch, which holds a vector (first, last) at the entry's offset.
        let ends = unsafe {
            (
                ObjectRead::pointer(batch, self.components),
                ObjectRead::pointer(batch, self.components + size_of::<usize>()),
            )
        };
        let (Some(first), Some(last)) = ends else { return false };
        (first..last).step_by(size_of::<usize>()).take(Self::MAX_COMPONENTS).any(|at| {
            // SAFETY: `at` is inside the vector of live components, whose owner member is a live control or null.
            let control = unsafe { ObjectRead::pointer(at, 0).and_then(|each| ObjectRead::pointer(each, self.owner)) };
            // SAFETY: as above.
            control.is_some_and(|control| unsafe { self.is_held_item(control) })
        })
    }

    // Whether `control` is the control of the item on the cursor.
    //
    // Safety: `control` is the address of a live control.
    unsafe fn is_held_item(&self, control: usize) -> bool {
        let Some(address) = control.checked_add(self.name) else { return false };
        // SAFETY: a live control holds an MSVC `std::string` at its `mName` offset.
        let name = unsafe { std::ptr::with_exposed_provenance::<MsvcString>(address).as_ref() };
        name.is_some_and(|name| name.as_bytes() == Self::CONTROL)
    }
}
