use std::any::TypeId;
use std::cell::RefCell;

use amml_abi::{AmmlInventoryTable, AmmlUiTable, ScreenRender, ScreenRenderUnderCursor};

use crate::lent_view::LentView;

thread_local! {
    // The `ScreenRender` and `ScreenRenderUnderCursor` calls running on this thread, innermost last.
    static LENT: RefCell<Vec<LentView>> = const { RefCell::new(Vec::new()) };
}

/// The ui table the listener trampoline lends for one `ScreenRender` or `ScreenRenderUnderCursor` call.
/// `ScreenRenderExt::view` builds a `ScreenView` only for the event of a running call, so a copy of the event, or one
/// kept past its call, gets none.
pub(crate) struct LentScope {
    // Whether `lend` pushed an entry that the drop pops.
    pushed: bool,
}

impl LentScope {
    /// For an `E` that is one of the two and a loader with a ui table, records `event` for the call until the
    /// returned guard drops; for any other event it records nothing.
    pub(crate) fn lend<E: 'static>(
        event: *const E,
        table: Option<AmmlUiTable>,
        inventory: Option<AmmlInventoryTable>,
        module: &'static str,
    ) -> Self {
        let Some(table) = table.filter(|_| Self::lends_a_view::<E>()) else {
            return Self { pushed: false };
        };
        let entry = LentView { event: event.addr(), table, inventory, module };
        let pushed = LENT.try_with(|lent| lent.borrow_mut().push(entry)).is_ok();
        Self { pushed }
    }

    // Whether a listener of `E` gets the view that is drawn.
    fn lends_a_view<E: 'static>() -> bool {
        let event = TypeId::of::<E>();
        event == TypeId::of::<ScreenRender>() || event == TypeId::of::<ScreenRenderUnderCursor>()
    }

    /// The ui table lent for the event at `event`, when its call runs on this thread.
    pub(crate) fn find<E>(event: *const E) -> Option<AmmlUiTable> {
        Self::find_view(event).map(|view| view.table)
    }

    /// Everything lent for the event at `event`, when its call runs on this thread.
    pub(crate) fn find_view<E>(event: *const E) -> Option<LentView> {
        let address = event.addr();
        LENT.try_with(|lent| lent.borrow().iter().rev().find(|entry| entry.event == address).copied()).ok().flatten()
    }
}

impl Drop for LentScope {
    fn drop(&mut self) {
        if self.pushed {
            let _ = LENT.try_with(|lent| lent.borrow_mut().pop());
        }
    }
}
