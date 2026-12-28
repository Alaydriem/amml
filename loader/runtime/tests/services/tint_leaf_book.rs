use amml_runtime::TintLeafBook;

#[test]
fn a_leaf_is_told_by_its_name() {
    for name in [
        "minecraft:oak_leaves",
        "minecraft:cherry_leaves",
        "minecraft:azalea_leaves",
        "minecraft:azalea_leaves_flowered",
        "minecraft:leaves",
        "minecraft:leaves2",
    ] {
        assert!(TintLeafBook::is_leaf_name(name), "{name}");
    }
    for name in ["minecraft:leaf_litter", "minecraft:stone", "minecraft:moss_block", ""] {
        assert!(!TintLeafBook::is_leaf_name(name), "{name}");
    }
}

#[test]
fn an_answer_is_kept_for_its_address_until_the_reset() {
    let book = TintLeafBook::new();
    assert_eq!(book.get(0x1000), None);

    book.learn(0x1000, true);
    book.learn(0x2000, false);

    assert_eq!(book.get(0x1000), Some(true));
    assert_eq!(book.get(0x2000), Some(false));
    book.reset();
    assert_eq!(book.get(0x1000), None);
}

#[test]
fn past_the_probes_of_a_slot_the_first_answer_there_goes() {
    let book = TintLeafBook::new();
    let shared: Vec<usize> = (1usize..)
        .map(|at| at * 0x110)
        .filter(|address| TintLeafBook::home_slot(*address) == TintLeafBook::home_slot(0x110))
        .take(TintLeafBook::PROBES + 1)
        .collect();
    let (held, late) = shared.split_at(TintLeafBook::PROBES);
    for address in held {
        book.learn(*address, true);
    }
    assert!(held.iter().all(|address| book.get(*address) == Some(true)));

    book.learn(late[0], false);

    assert_eq!(book.get(late[0]), Some(false));
    assert_eq!(book.get(held[0]), None);
    assert!(held[1..].iter().all(|address| book.get(*address) == Some(true)));
}

#[test]
fn no_more_answers_than_slots_are_held() {
    let book = TintLeafBook::new();
    let addresses: Vec<usize> = (1..=TintLeafBook::SLOTS + 500).map(|at| at * 0x110).collect();

    for address in &addresses {
        book.learn(*address, true);
        assert_eq!(book.get(*address), Some(true));
    }

    assert!(addresses.iter().filter(|address| book.get(**address).is_some()).count() <= TintLeafBook::SLOTS);
}
