use crate::{AmmlEvent, AmmlEventHeader};

/// The game draws a screen view and has not drawn the item on the cursor yet (`ui.screen_render_under_cursor`,
/// Before that item). What a listener draws lies on top of the screen and under the held item. With nothing on the
/// cursor the event comes after the draw of the view. Each draw of a view raises it once, always before the
/// `ScreenRender` of the same draw. `screen`, `view` and `tick` are as in `ScreenRender`. The `ui` table answers
/// questions about `view` only while this event's dispatch runs, and refuses the calls that move items: the game
/// is in the middle of its draw.
///
/// Raised on the thread that draws the view: `GAME` when it is the game thread, else `RENDER`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ScreenRenderUnderCursor {
    pub header: AmmlEventHeader,
    pub screen: u64,
    pub view: u64,
    pub tick: u64,
}

impl AmmlEvent for ScreenRenderUnderCursor {
    const ID: &'static str = "ui.screen_render_under_cursor";
}

const _: () = assert!(core::mem::size_of::<ScreenRenderUnderCursor>() == 40);
