use std::ffi::c_void;
use std::sync::Mutex;

use amml::{
    LoaderState, ModListener, ScreenAdapter, ScreenDetours, SessionAdapter, TexturePump, UiFlags, UiScope,
    UnderCursorDetours,
};
use amml_abi::{
    AmmlApi, AmmlBand, AmmlEventContext, AmmlEventHeader, AmmlServices, AmmlSize, AmmlSlotAt, AmmlStatus,
    ContainerSlotHover, ContainerSlotUnhover, ScreenRender, ScreenRenderUnderCursor,
};
use amml_data::{EntryKind, Resolved};
use amml_msvc::{MsvcHeap, MsvcString};
use amml_runtime::UiScopeKind;

use crate::support::{Harness, SessionGame, TestHeap};

const CONTROLLER: usize = 0x5000;
const VIEW: usize = 0x6000;

// What the listener saw: the view id and the status of a table read made inside the call.
static SEEN: Mutex<Vec<(u64, AmmlStatus)>> = Mutex::new(Vec::new());

unsafe extern "C" fn on_render(event: *mut AmmlEventHeader, _: *const AmmlEventContext, _: *mut c_void) -> AmmlStatus {
    // SAFETY: the loader raises `ui.screen_render` with a `ScreenRender`.
    let view = unsafe { (*event.cast::<ScreenRender>()).view };
    SEEN.lock().unwrap().push((view, size_of_view(view)));
    AmmlStatus::OK
}

unsafe extern "C" fn on_changed(_: *mut AmmlEventHeader, _: *const AmmlEventContext, _: *mut c_void) -> AmmlStatus {
    AmmlStatus::OK
}

// The status of `view_size` for `view` now.
fn size_of_view(view: u64) -> AmmlStatus {
    let state = LoaderState::get().unwrap();
    // SAFETY: the loader's tables live for the process.
    let services = unsafe { AmmlApi::services(state.api()) }.unwrap();
    // SAFETY: as above.
    let table = unsafe { &*AmmlServices::ui(services).unwrap() };
    let mut out = AmmlSize { width: 0, height: 0 };
    // SAFETY: the table is live and `out` is a live local.
    unsafe { (table.view_size)(view, &mut out) }
}

fn start() -> Harness {
    let harness = Harness::start_with_entries(&SessionGame::entries(&[]));
    SessionAdapter::install(harness.state);
    ScreenAdapter::install(harness.state);
    harness.state.areas().offer(ScreenAdapter::SCREEN, 1);
    harness.state.events().offer("ui.screen_render", 1);
    harness.state.events().offer("ui.screen_changed", 1);
    SessionGame::frame();
    SEEN.lock().unwrap().clear();
    harness
}

fn listen(harness: &Harness, event: &str, callback: amml_abi::EventCallbackFn) -> amml_runtime::ListenerId {
    let listener = ModListener { owner: 0, callback, user: 0 };
    harness.state.events().listen(event, 1, AmmlBand::NORMAL, listener).unwrap()
}

#[test]
fn a_listener_gets_one_dispatch_with_a_scope_that_ends_with_it() {
    let harness = start();
    listen(&harness, "ui.screen_render", on_render);
    assert!(ScreenDetours::views_wanted());

    ScreenAdapter::get().unwrap().dispatch_view(CONTROLLER, VIEW, 0);

    let seen = SEEN.lock().unwrap().clone();
    assert_eq!(seen.len(), 1);
    let (view, inside) = seen[0];
    assert_ne!(view, 0);
    // Inside the scope the call is past the refusal (the test adapter has no game layout, so it is not served).
    assert_eq!(inside, AmmlStatus::NOT_AVAILABLE);
    assert!(!UiScope::runs_view(view));
    assert_eq!(size_of_view(view), AmmlStatus::REFUSED);
}

#[test]
fn an_unlisten_ends_the_dispatch_and_clears_the_flag() {
    let harness = start();
    let id = listen(&harness, "ui.screen_render", on_render);
    assert!(ScreenDetours::views_wanted());

    assert!(harness.state.events().unlisten(id));

    assert!(!ScreenDetours::views_wanted());
    ScreenAdapter::get().unwrap().dispatch_view(CONTROLLER, VIEW, 0);
    assert!(SEEN.lock().unwrap().is_empty());
}

#[test]
fn the_flag_stays_while_either_event_has_a_listener() {
    let harness = start();
    let render = listen(&harness, "ui.screen_render", on_render);
    let changed = listen(&harness, "ui.screen_changed", on_changed);

    harness.state.events().unlisten(render);
    assert!(ScreenDetours::views_wanted());
    harness.state.events().unlisten(changed);
    assert!(!ScreenDetours::views_wanted());
}

#[test]
fn another_thread_has_no_scope() {
    let _scope = UiScope::enter(UiScopeKind::ScreenRender { view: 7 });

    let seen = std::thread::spawn(|| (UiScope::current(), UiScope::runs_view(7))).join().unwrap();

    assert_eq!(seen, (None, false));
    assert!(UiScope::runs_view(7));
}

#[test]
fn the_idle_word_is_zero_so_the_detour_takes_the_early_return() {
    let harness = start();
    // No listener and nothing pending: the one word the detour loads is 0.
    assert_eq!(UiFlags::load(), 0);

    let id = listen(&harness, "ui.screen_render", on_render);
    assert_eq!(UiFlags::load(), UiFlags::VIEWS);
    TexturePump::request();
    assert_eq!(UiFlags::load(), UiFlags::VIEWS | UiFlags::DUE);
    // A texture bit written by the pump does not clear the listener bit.
    TexturePump::settle(|| (false, true));
    assert_eq!(UiFlags::load(), UiFlags::VIEWS | UiFlags::WAITING);

    harness.state.events().unlisten(id);
    assert_eq!(UiFlags::load(), UiFlags::WAITING);
    TexturePump::settle(|| (false, false));
    assert_eq!(UiFlags::load(), 0);
}

// What a hover listener saw: (screen, collection, index), and what an unhover listener saw.
static HOVERED: Mutex<Vec<(u64, u32, i32)>> = Mutex::new(Vec::new());
static UNHOVERED: Mutex<Vec<(u64, u32, i32)>> = Mutex::new(Vec::new());

unsafe extern "C" fn on_hover(event: *mut AmmlEventHeader, _: *const AmmlEventContext, _: *mut c_void) -> AmmlStatus {
    // SAFETY: the loader raises `ui.container_slot_hover` with a `ContainerSlotHover`.
    let event = unsafe { &*event.cast::<ContainerSlotHover>() };
    HOVERED.lock().unwrap().push((event.screen, event.slot.collection, event.slot.index));
    AmmlStatus::OK
}

unsafe extern "C" fn on_unhover(event: *mut AmmlEventHeader, _: *const AmmlEventContext, _: *mut c_void) -> AmmlStatus {
    // SAFETY: the loader raises `ui.container_slot_unhover` with a `ContainerSlotUnhover`.
    let event = unsafe { &*event.cast::<ContainerSlotUnhover>() };
    UNHOVERED.lock().unwrap().push((event.screen, event.slot.collection, event.slot.index));
    AmmlStatus::OK
}

// A game `std::string` that holds `text` inline, as the game passes a collection name by reference.
fn name(text: &str) -> MsvcString {
    extern "C" fn no_new(_: usize) -> *mut u8 {
        std::ptr::null_mut()
    }
    extern "C" fn no_delete(_: *mut u8, _: usize) {}
    // SAFETY: a text of at most 15 bytes stays in the inline buffer, so the heap functions are never called.
    unsafe { MsvcString::new_in(&MsvcHeap::new(no_new, no_delete), text) }.unwrap()
}

fn hover_start() -> Harness {
    let harness = start();
    harness.state.events().offer("ui.container_slot_hover", 1);
    harness.state.events().offer("ui.container_slot_unhover", 1);
    harness
}

#[test]
fn a_hover_listener_sets_the_hover_bit_and_an_unlisten_clears_it() {
    let harness = hover_start();
    assert!(!ScreenDetours::hover_wanted());

    let hover = listen(&harness, "ui.container_slot_hover", on_hover);
    assert!(ScreenDetours::hover_wanted());
    assert_eq!(UiFlags::load(), UiFlags::HOVER);
    let unhover = listen(&harness, "ui.container_slot_unhover", on_unhover);

    harness.state.events().unlisten(hover);
    assert!(ScreenDetours::hover_wanted());
    harness.state.events().unlisten(unhover);
    assert!(!ScreenDetours::hover_wanted());
    assert_eq!(UiFlags::load(), 0);
}

#[test]
fn a_hover_of_a_drawn_controller_raises_the_event_with_the_mapped_slot() {
    let harness = hover_start();
    listen(&harness, "ui.container_slot_hover", on_hover);
    listen(&harness, "ui.container_slot_unhover", on_unhover);
    let adapter = ScreenAdapter::get().unwrap();
    let (screen, _) = adapter.book().note(CONTROLLER, VIEW);
    let controller = std::ptr::with_exposed_provenance_mut::<c_void>(CONTROLLER);

    let hotbar = name("hotbar_items");
    adapter.hovered(ScreenDetours::HOVER, controller, std::ptr::from_ref(&hotbar).cast(), 3);
    let armor = name("armor_items");
    adapter.hovered(ScreenDetours::HOVER, controller, std::ptr::from_ref(&armor).cast(), 1);
    let container = name("container_items");
    adapter.hovered(ScreenDetours::UNHOVER, controller, std::ptr::from_ref(&container).cast(), 26);

    assert_eq!(*HOVERED.lock().unwrap(), [(screen, AmmlSlotAt::HOTBAR, 3), (screen, AmmlSlotAt::OTHER, 1)]);
    assert_eq!(*UNHOVERED.lock().unwrap(), [(screen, AmmlSlotAt::CONTAINER, 26)]);
}

#[test]
fn a_hover_before_the_first_draw_gives_the_controller_its_screen_id() {
    let harness = hover_start();
    listen(&harness, "ui.container_slot_hover", on_hover);
    let adapter = ScreenAdapter::get().unwrap();
    let hotbar = name("hotbar_items");
    let fresh = 0x7000;

    // The game hovers the slot under a still pointer in the first frame of a screen, before its first draw.
    adapter.hovered(
        ScreenDetours::HOVER,
        std::ptr::with_exposed_provenance_mut(fresh),
        std::ptr::from_ref(&hotbar).cast(),
        4,
    );

    let seen = HOVERED.lock().unwrap().clone();
    assert_eq!(seen.len(), 1);
    assert_ne!(seen[0].0, 0);
    assert_eq!(seen[0].1, AmmlSlotAt::HOTBAR);
    let (drawn, _) = adapter.book().note(fresh, 0x8000);
    assert_eq!(drawn, seen[0].0);
}

#[test]
fn a_hover_without_a_collection_name_raises_nothing() {
    let harness = hover_start();
    listen(&harness, "ui.container_slot_hover", on_hover);
    let adapter = ScreenAdapter::get().unwrap();

    adapter.hovered(ScreenDetours::HOVER, std::ptr::with_exposed_provenance_mut(CONTROLLER), std::ptr::null(), 0);

    assert!(HOVERED.lock().unwrap().is_empty());
}

#[test]
fn a_hover_with_no_listener_raises_nothing() {
    let harness = hover_start();
    let adapter = ScreenAdapter::get().unwrap();
    adapter.book().note(CONTROLLER, VIEW);
    let hotbar = name("hotbar_items");
    let listener = listen(&harness, "ui.container_slot_hover", on_hover);
    harness.state.events().unlisten(listener);

    adapter.hovered(
        ScreenDetours::HOVER,
        std::ptr::with_exposed_provenance_mut(CONTROLLER),
        std::ptr::from_ref(&hotbar).cast(),
        2,
    );

    assert!(HOVERED.lock().unwrap().is_empty());
}

// The two draw events in the order they came, each with its view id, and `item` where the stand-in game draws the item
// on the cursor.
static DRAWN: Mutex<Vec<(&str, u64)>> = Mutex::new(Vec::new());

unsafe extern "C" fn on_under(event: *mut AmmlEventHeader, _: *const AmmlEventContext, _: *mut c_void) -> AmmlStatus {
    // SAFETY: the loader raises `ui.screen_render_under_cursor` with a `ScreenRenderUnderCursor`.
    let view = unsafe { (*event.cast::<ScreenRenderUnderCursor>()).view };
    assert_eq!(UiScope::current(), Some(UiScopeKind::ScreenRenderUnderCursor { view }));
    DRAWN.lock().unwrap().push(("under", view));
    AmmlStatus::OK
}

unsafe extern "C" fn on_after(event: *mut AmmlEventHeader, _: *const AmmlEventContext, _: *mut c_void) -> AmmlStatus {
    // SAFETY: the loader raises `ui.screen_render` with a `ScreenRender`.
    DRAWN.lock().unwrap().push(("after", unsafe { (*event.cast::<ScreenRender>()).view }));
    AmmlStatus::OK
}

const RENDER_CONTEXT: usize = 0x9000;
// Where the stand-in objects hold their members, in pointers.
const CONTROLLER_AT: usize = 3;
const COMPONENTS_AT: usize = 2;
const OWNER_AT: usize = 1;
const NAME_AT: usize = 4;

// A stand-in batch: one component for each control name, each with its control. `None` is a component with no control.
struct Batch {
    head: [usize; COMPONENTS_AT + 2],
    _components: Vec<[usize; OWNER_AT + 1]>,
    _controls: Vec<([usize; NAME_AT], MsvcString)>,
    _vector: Vec<usize>,
}

impl Batch {
    fn new(names: &[Option<&str>]) -> Self {
        assert_eq!(std::mem::offset_of!(([usize; NAME_AT], MsvcString), 1), NAME_AT * 8);
        // SAFETY: the test heap serves the text of a name that is not inline.
        let text = |name: &str| unsafe { MsvcString::new_in(&TestHeap::heap(), name) }.unwrap();
        // Each list is complete before its addresses are taken, so it does not move after that.
        let controls: Vec<_> = names.iter().flatten().map(|name| ([0usize; NAME_AT], text(name))).collect();
        let mut owners = controls.iter().map(|control| std::ptr::from_ref(control).expose_provenance());
        let components: Vec<_> = names.iter().map(|name| [0, name.map_or(0, |_| owners.next().unwrap())]).collect();
        let vector: Vec<_> =
            components.iter().map(|component| std::ptr::from_ref(component).expose_provenance()).collect();
        let range = vector.as_ptr_range();
        let head = [0, 0, range.start.expose_provenance(), range.end.expose_provenance()];
        Self { head, _components: components, _controls: controls, _vector: vector }
    }

    fn address(&self) -> usize {
        self.head.as_ptr().expose_provenance()
    }

    // What the detour does before the game starts this batch.
    fn begin(&self, context: usize) {
        // SAFETY: the batch, its components and their controls live as long as `self`.
        unsafe { UnderCursorDetours::before_batch(context, self.address()) };
    }
}

// A stand-in `ScreenView` with its controller.
fn view_of(controller: usize) -> Box<[usize; CONTROLLER_AT + 1]> {
    Box::new([0, 0, 0, controller])
}

// The harness with the member offsets of the stand-in views, batches, components and controls.
fn draw_start() -> Harness {
    let field = |value: usize| Resolved { kind: EntryKind::Field, value: value as u64, recipes_agreeing: 2 };
    let mut entries = SessionGame::entries(&[]);
    entries.extend([
        ("ScreenView.mController", field(CONTROLLER_AT * 8)),
        ("ScreenView.mSize", field(0)),
        ("ScreenView.mPointerLocationPrevious", field(0)),
        ("ScreenView.mInputMode", field(0)),
        ("ScreenController.isContainerScreen", field(0)),
        ("ClientInstance.getOptions", field(0)),
        ("IOptionRegistry.getUIProfile", field(0)),
        ("ComponentRenderBatch.mComponents", field(COMPONENTS_AT * 8)),
        ("UIComponent.mOwner", field(OWNER_AT * 8)),
        ("UIControl.mName", field(NAME_AT * 8)),
    ]);
    let harness = Harness::start_with_entries(&entries);
    SessionAdapter::install(harness.state);
    ScreenAdapter::install(harness.state);
    harness.state.events().offer("ui.screen_render", 1);
    harness.state.events().offer("ui.screen_render_under_cursor", 1);
    SessionGame::frame();
    DRAWN.lock().unwrap().clear();
    harness
}

// One draw of `view` as the detour on `ScreenView.render` runs it, with `draw` as the game's own draw.
fn draw_view(view: &[usize; CONTROLLER_AT + 1], draw: impl FnOnce()) {
    let address = view.as_ptr().expose_provenance();
    let raised = UnderCursorDetours::during(address, RENDER_CONTEXT, draw);
    ScreenAdapter::get().unwrap().rendered(
        std::ptr::with_exposed_provenance_mut(address),
        std::ptr::with_exposed_provenance_mut(RENDER_CONTEXT),
        raised,
    );
}

fn drawn() -> Vec<&'static str> {
    DRAWN.lock().unwrap().iter().map(|(what, _)| *what).collect()
}

fn note_item() {
    DRAWN.lock().unwrap().push(("item", 0));
}

#[test]
fn the_event_comes_before_the_batch_of_the_held_item_and_once() {
    let harness = draw_start();
    listen(&harness, "ui.screen_render_under_cursor", on_under);
    listen(&harness, "ui.screen_render", on_after);
    let slots = Batch::new(&[Some("item_renderer"), None, Some("durability_bar")]);
    let held = Batch::new(&[Some("item_renderer"), Some("selected_item_icon")]);

    draw_view(&view_of(CONTROLLER), || {
        slots.begin(RENDER_CONTEXT);
        assert!(drawn().is_empty());
        held.begin(RENDER_CONTEXT);
        note_item();
        held.begin(RENDER_CONTEXT);
    });

    assert_eq!(drawn(), ["under", "item", "after"]);
    let seen = DRAWN.lock().unwrap().clone();
    assert_eq!(seen[0].1, seen[2].1);
    assert_ne!(seen[0].1, 0);
}

#[test]
fn with_no_held_item_the_event_comes_once_after_the_draw() {
    let harness = draw_start();
    listen(&harness, "ui.screen_render_under_cursor", on_under);
    listen(&harness, "ui.screen_render", on_after);
    // A resource pack that names the control in another way gives the same.
    let renamed = Batch::new(&[Some("selected_item_icon_2"), Some("my_held_item")]);
    let empty = Batch::new(&[]);

    draw_view(&view_of(CONTROLLER), || {
        renamed.begin(RENDER_CONTEXT);
        empty.begin(RENDER_CONTEXT);
        note_item();
    });

    assert_eq!(drawn(), ["item", "under", "after"]);
}

#[test]
fn two_views_in_one_frame_give_one_event_each() {
    let harness = draw_start();
    listen(&harness, "ui.screen_render_under_cursor", on_under);
    let held = Batch::new(&[Some("selected_item_icon")]);
    let (below, top) = (view_of(CONTROLLER), view_of(CONTROLLER + 0x100));

    draw_view(&below, || {});
    draw_view(&top, || held.begin(RENDER_CONTEXT));

    let seen = DRAWN.lock().unwrap().clone();
    assert_eq!(seen.len(), 2);
    assert_ne!(seen[0].1, seen[1].1);
}

#[test]
fn a_view_drawn_inside_another_leaves_the_outer_one_its_event() {
    let harness = draw_start();
    listen(&harness, "ui.screen_render_under_cursor", on_under);
    let held = Batch::new(&[Some("selected_item_icon")]);
    let (outer, inner) = (view_of(CONTROLLER), view_of(CONTROLLER + 0x100));

    draw_view(&outer, || {
        draw_view(&inner, || held.begin(RENDER_CONTEXT));
        note_item();
    });

    assert_eq!(drawn(), ["under", "item", "under"]);
}

#[test]
fn a_batch_of_another_context_or_outside_a_view_raises_nothing() {
    let harness = draw_start();
    listen(&harness, "ui.screen_render_under_cursor", on_under);
    let held = Batch::new(&[Some("selected_item_icon")]);

    held.begin(RENDER_CONTEXT);
    let raised = UnderCursorDetours::during(VIEW, RENDER_CONTEXT, || held.begin(RENDER_CONTEXT + 8));

    assert!(!raised);
    assert!(drawn().is_empty());
}

#[test]
fn without_a_listener_of_the_event_no_batch_is_read() {
    let harness = draw_start();
    listen(&harness, "ui.screen_render", on_after);
    assert!(!UnderCursorDetours::wanted());

    // An address that no read survives: the batch must not be touched.
    // SAFETY: with no listener the batch is not read.
    let raised = UnderCursorDetours::during(VIEW, RENDER_CONTEXT, || unsafe {
        UnderCursorDetours::before_batch(RENDER_CONTEXT, 0x10);
    });
    assert!(!raised);

    let id = listen(&harness, "ui.screen_render_under_cursor", on_under);
    assert_eq!(UiFlags::load(), UiFlags::VIEWS | UiFlags::UNDER_CURSOR);
    harness.state.events().unlisten(id);
    assert_eq!(UiFlags::load(), UiFlags::VIEWS);
}

#[test]
fn a_listener_of_the_event_alone_makes_the_view_detour_work() {
    let harness = draw_start();
    let id = listen(&harness, "ui.screen_render_under_cursor", on_under);
    assert!(ScreenDetours::views_wanted());

    draw_view(&view_of(CONTROLLER), || {});
    assert_eq!(drawn(), ["under"]);

    harness.state.events().unlisten(id);
    assert_eq!(UiFlags::load(), 0);
}
