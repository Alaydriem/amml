use std::cell::Cell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};

use crate::{Boundary, LoaderState, ServerListRedirect, SessionHook};

/// `void EntryFlow::evaluateOreUIEntryFlow(std::shared_ptr<ConfigReader>)`: rcx the EntryFlow, rdx a pointer to the
/// shared_ptr passed by value, which the function releases; both are passed on as whole registers.
type EvaluateFn = unsafe extern "C" fn(*mut c_void, *mut c_void);
/// `void IntOption::set(int value, bool saveOptionChange)`: rcx the IntOption, edx the value, r8b the save flag; rcx and
/// r8 are passed on whole, rdx with the chosen value.
type IntSetFn = unsafe extern "C" fn(*mut c_void, u64, u64);

static EVALUATE: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
static INT_SET: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
static LOGGED: AtomicBool = AtomicBool::new(false);

thread_local! {
    // Whether this thread is inside `evaluateOreUIEntryFlow`.
    static INSIDE: Cell<bool> = const { Cell::new(false) };
}

// Clears the flag when the call inside `within_evaluate` returns or unwinds.
struct InsideGuard(bool);

impl Drop for InsideGuard {
    fn drop(&mut self) {
        INSIDE.with(|inside| inside.set(self.0));
    }
}

/// The start screen switch of 26.71: while a Servers tab source is set, the game's choice of start screen is made 2
/// (Ore UI), so its `MainMenu` layout call reaches the source.
///
/// `evaluateOreUIEntryFlow` runs once per boot and ends with one `IntOption::set` of the option
/// `oreui_entry_flow_last_known_state` (1 the legacy screen, 2 Ore UI). The detour on it marks its thread for the length
/// of the call; the detour on `IntOption::set` gives 2 for a set on a marked thread while a source is set, and passes
/// every other set on unchanged.
pub struct EntryFlowDetours;

impl EntryFlowDetours {
    pub const EVALUATE: &'static str = "EntryFlow.evaluateOreUIEntryFlow";
    pub const INT_SET: &'static str = "IntOption.set";
    const ORE_UI: u64 = 2;

    /// The two hooks, in install order.
    pub fn hooks() -> [SessionHook; 2] {
        [
            SessionHook {
                entry: Self::INT_SET,
                vtable: None,
                detour: Self::int_set as IntSetFn as *const c_void,
                original: &INT_SET,
            },
            SessionHook {
                entry: Self::EVALUATE,
                vtable: None,
                detour: Self::evaluate as EvaluateFn as *const c_void,
                original: &EVALUATE,
            },
        ]
    }

    /// Installs both hooks when both entries resolved; false, with the reason logged, otherwise. The `IntOption::set`
    /// hook goes first, so the evaluate detour never runs without it.
    pub fn install(state: &'static LoaderState, priority: i32) -> bool {
        let resolved = |entry: &str| state.resolve(entry).is_ok();
        if !resolved(Self::EVALUATE) || !resolved(Self::INT_SET) {
            curia::info!("entry flow hooks not installed", { reason: "an entry did not resolve on this build" });
            return false;
        }
        let [int_set, evaluate] = Self::hooks();
        if !int_set.install(state, priority) {
            curia::info!("entry flow hooks not installed", { reason: "the IntOption.set hook was refused" });
            return false;
        }
        if !evaluate.install(state, priority) {
            curia::info!("entry flow hooks not installed", { reason: "the evaluate hook was refused" });
            return false;
        }
        curia::info!("entry flow hooks installed");
        true
    }

    /// Runs `body` with this thread marked as inside `evaluateOreUIEntryFlow`; the mark ends when `body` returns or
    /// unwinds.
    pub fn within_evaluate<R>(body: impl FnOnce() -> R) -> R {
        let _guard = InsideGuard(INSIDE.with(|inside| inside.replace(true)));
        body()
    }

    /// The value an `IntOption::set` of `value` stores: 2 on a thread inside `evaluateOreUIEntryFlow` while a Servers
    /// tab source is set, else `value`.
    pub fn chosen_value(value: u64) -> u64 {
        // DIAG: temporary, remove after the 26.71 join investigation.
        let forced = ServerListRedirect::has_base() || std::env::var_os("AMML_DIAG_FORCE").is_some();
        if INSIDE.with(Cell::get) && forced { Self::ORE_UI } else { value }
    }

    // The original behind `slot`, as a function of type `F`.
    //
    // Safety: the hook of `slot` is installed and its target has the signature `F`.
    unsafe fn original<F: Copy>(slot: &AtomicPtr<c_void>) -> F {
        const { assert!(std::mem::size_of::<F>() == std::mem::size_of::<*mut c_void>()) };
        let address = slot.load(Ordering::Acquire);
        // SAFETY: the engine set the slot before it moved the thunk to the detour that calls this; the caller
        // guarantees the signature, which is pointer sized.
        unsafe { std::mem::transmute_copy::<*mut c_void, F>(&address) }
    }

    // Logs once per process whether the start screen was forced.
    fn note(source: bool) {
        if LOGGED.swap(true, Ordering::AcqRel) {
            return;
        }
        if source {
            curia::info!("entry flow forced", { source: source });
        } else {
            curia::info!("entry flow left", { source: source });
        }
    }

    unsafe extern "C" fn evaluate(this: *mut c_void, config: *mut c_void) {
        Boundary::run((), || Self::note(ServerListRedirect::has_base()));
        // SAFETY: the hook on `evaluateOreUIEntryFlow` is installed, so its slot holds an `EvaluateFn`.
        let original = unsafe { Self::original::<EvaluateFn>(&EVALUATE) };
        // SAFETY: the game's own registers, passed on unchanged; the original runs exactly once.
        Self::within_evaluate(|| unsafe { original(this, config) });
    }

    unsafe extern "C" fn int_set(this: *mut c_void, value: u64, save: u64) {
        let chosen = Boundary::run(value, || Self::chosen_value(value));
        // SAFETY: the hook on `IntOption::set` is installed, so its slot holds an `IntSetFn`.
        let original = unsafe { Self::original::<IntSetFn>(&INT_SET) };
        // SAFETY: the game's own registers, with edx either the game's value or 2, an int the option accepts.
        unsafe { original(this, chosen, save) };
    }
}
