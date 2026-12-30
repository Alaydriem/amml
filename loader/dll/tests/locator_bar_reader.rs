use amml::{ActorAdapter, ClientAdapter, LocatorBarReader, SessionAdapter, UiFlags};
use amml_abi::{AmmlActorTable, AmmlApi, AmmlLocatorEntry, AmmlServices, AmmlStatus, AmmlVec3};
use amml_data::{EntryKind, Resolved};

use crate::support::{ActorGame, ClientGame, GAME_CLIENT_A, Harness, LocatorList, LocatorSpec};

// The offsets of the locator bar in the stand-in player and of the list pointer in the bar.
const BAR_AT: usize = 0x40;
const LIST_HEAD_AT: usize = 0x10;

// A loader state over the entries of the stand-in waypoints, and the reader of it.
fn start() -> (Harness, LocatorBarReader) {
    let mut entries = LocatorList::entries(BAR_AT as u64, LIST_HEAD_AT as u64, &[]);
    let slot = Resolved { kind: EntryKind::VSlot, value: 0, recipes_agreeing: 2 };
    entries.push(("ClientInstance.getLocalPlayer", slot));
    let harness = Harness::start_with_entries(&entries);
    let reader = LocatorBarReader::from_state(harness.state).unwrap();
    (harness, reader)
}

// The entries `reader` gives for `player` with room for `room` of them.
fn read(reader: &LocatorBarReader, player: usize, room: usize) -> Result<Vec<AmmlLocatorEntry>, AmmlStatus> {
    let mut out = vec![AmmlLocatorEntry::default(); room];
    // SAFETY: `player` is a stand-in of `LocatorList`, whose memory is leaked.
    let count = unsafe { reader.read(player, &mut out) }?;
    out.truncate(count);
    Ok(out)
}

// What `reader` gives for a player whose list holds `specs`.
fn read_list(reader: &LocatorBarReader, specs: &[LocatorSpec]) -> Result<Vec<AmmlLocatorEntry>, AmmlStatus> {
    read(reader, LocatorList::new(specs).player(BAR_AT, LIST_HEAD_AT), 256)
}

fn actors(entries: &[AmmlLocatorEntry]) -> Vec<i64> {
    entries.iter().map(|entry| entry.actor).collect()
}

#[test]
fn an_empty_list_gives_no_entries() {
    let (_harness, reader) = start();
    assert_eq!(read_list(&reader, &[]), Ok(Vec::new()));
}

#[test]
fn a_hidden_waypoint_is_left_out() {
    let (_harness, reader) = start();
    let hidden = LocatorSpec { visible: false, ..LocatorSpec::entity(2) };
    let entries = read_list(&reader, &[LocatorSpec::entity(1), hidden, LocatorSpec::entity(3)]).unwrap();
    assert_eq!(actors(&entries), [1, 3]);
}

#[test]
fn a_waypoint_that_is_not_an_entity_is_left_out() {
    let (_harness, reader) = start();
    let plain = LocatorSpec { actor: None, ..LocatorSpec::entity(0) };
    let entries = read_list(&reader, &[plain, LocatorSpec::entity(5)]).unwrap();
    assert_eq!(actors(&entries), [5]);
}

#[test]
fn a_colour_that_is_not_set_reads_white() {
    let (_harness, reader) = start();
    let set = LocatorSpec { color: Some([0.2, 0.4, 0.6, 1.0]), ..LocatorSpec::entity(1) };
    let entries = read_list(&reader, &[LocatorSpec::entity(2), set]).unwrap();
    assert_eq!(entries.iter().map(|entry| entry.color).collect::<Vec<_>>(), [0xFFFF_FFFF, 0xFF33_6699]);
}

#[test]
fn the_first_256_are_given_when_more_are_visible() {
    let (_harness, reader) = start();
    let specs: Vec<LocatorSpec> = (0..300).map(LocatorSpec::entity).collect();
    let player = LocatorList::new(&specs).player(BAR_AT, LIST_HEAD_AT);
    assert_eq!(actors(&read(&reader, player, 300).unwrap()), (0..256).collect::<Vec<i64>>());
    // A smaller buffer takes the first ones that fit.
    assert_eq!(actors(&read(&reader, player, 2).unwrap()), [0, 1]);
}

#[test]
fn a_list_longer_than_max_nodes_is_refused() {
    let (_harness, reader) = start();
    // A node that points to itself never reaches the sentinel.
    let list = LocatorList::new(&[LocatorSpec::entity(1)]);
    list.link(0, list.nodes[0]);
    assert_eq!(read(&reader, list.player(BAR_AT, LIST_HEAD_AT), 4), Err(AmmlStatus::FAILED));
}

#[test]
fn a_null_next_pointer_is_refused() {
    let (_harness, reader) = start();
    let list = LocatorList::new(&[LocatorSpec::entity(1), LocatorSpec::entity(2)]);
    list.link(1, 0);
    assert_eq!(read(&reader, list.player(BAR_AT, LIST_HEAD_AT), 4), Err(AmmlStatus::FAILED));
}

#[test]
fn the_read_works_with_no_icon_listener() {
    // No entry of the hooks of the icon event: the event is not served, the area is.
    let mut entries = ActorGame::entries(&[]);
    entries.extend(LocatorList::entries(ActorGame::LOCATOR_AT, 0, &[]));
    let harness = Harness::start_with_entries(&entries);
    SessionAdapter::install(harness.state);
    ClientAdapter::install(harness.state);
    ActorAdapter::install(harness.state);
    ClientGame::frame();
    ClientGame::update(&GAME_CLIENT_A);
    ClientGame::set_player(ActorGame::player());
    ClientGame::update(&GAME_CLIENT_A);
    ActorGame::set_locator_list(LocatorList::new(&[LocatorSpec::entity(9)]).sentinel);
    assert!(!harness.state.events().has_listeners("ui.locator_bar_icon"));

    // SAFETY: the loader's tables live for the process.
    let services = unsafe { AmmlApi::services(harness.state.api()) }.unwrap();
    // SAFETY: as above.
    let table: &AmmlActorTable = unsafe { &*AmmlServices::actor(services).unwrap() };
    let mut out = [AmmlLocatorEntry::default(); 4];
    let mut count = 0u32;
    let player = std::ptr::with_exposed_provenance(ActorGame::player());
    // SAFETY: the table is live, `out` has room for 4 entries and `count` is writable.
    let status = unsafe { (table.locator_bar.unwrap())(player, out.as_mut_ptr(), 4, &mut count) };

    assert_eq!((status, count, out[0].actor), (AmmlStatus::OK, 1, 9));
}

#[test]
fn a_read_while_the_colours_are_tagged_is_not_ready() {
    let (_harness, reader) = start();
    UiFlags::set(UiFlags::LOCATOR_TAGGED);
    assert_eq!(read_list(&reader, &[LocatorSpec::entity(1)]), Err(AmmlStatus::NOT_READY));
}

#[test]
fn the_flag_of_the_waypoint_reaches_the_entry() {
    let (_harness, reader) = start();
    let far = LocatorSpec { authority: 0, position: [-253.0, 104.5, 175.0], dimension: 2, ..LocatorSpec::entity(4) };
    let near = LocatorSpec { authority: 2, ..LocatorSpec::entity(6) };
    let entries = read_list(&reader, &[far, near]).unwrap();
    assert_eq!(
        entries[0],
        AmmlLocatorEntry {
            actor: 4,
            position: AmmlVec3 { x: -253.0, y: 104.5, z: 175.0 },
            dimension: 2,
            color: 0xFFFF_FFFF,
            live: 0,
        }
    );
    assert_eq!((entries[1].actor, entries[1].live), (6, 1));
}

#[test]
fn a_player_with_no_list_is_not_ready() {
    let (_harness, reader) = start();
    let player = LocatorList { sentinel: 0, nodes: Vec::new() }.player(BAR_AT, LIST_HEAD_AT);
    assert_eq!(read(&reader, player, 4), Err(AmmlStatus::NOT_READY));
}
