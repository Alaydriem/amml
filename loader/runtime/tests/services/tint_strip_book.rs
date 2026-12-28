use amml_runtime::TintStripBook;

const UP: [i32; 3] = [0, 1, 0];
const EAST: [i32; 3] = [1, 0, 0];
const WEST: [i32; 3] = [-1, 0, 0];

#[test]
fn an_edge_has_its_own_strip() {
    let mut book = TintStripBook::new();
    let key = TintStripBook::key([1, 40, -3], UP, EAST);
    assert_eq!(book.get(key), None);

    book.note(key, 12);

    assert_eq!(book.get(key), Some(12));
    for other in [
        TintStripBook::key([1, 40, -3], UP, WEST),
        TintStripBook::key([1, 40, -3], EAST, UP),
        TintStripBook::key([2, 40, -3], UP, EAST),
    ] {
        assert_eq!(book.get(other), None);
    }
}

#[test]
fn a_full_book_holds_no_more_and_keeps_the_newest_strip() {
    let mut book = TintStripBook::new();
    let keys: Vec<u32> = (0..16)
        .flat_map(|x| (0..16).flat_map(move |y| (0..16).map(move |z| TintStripBook::key([x, y, z], UP, EAST))))
        .collect();

    for (vertex, key) in keys.iter().enumerate() {
        book.note(*key, vertex);
        assert_eq!(book.get(*key), Some(vertex));
    }

    let held = keys.iter().filter(|key| book.get(**key).is_some()).count();
    assert!(held <= TintStripBook::SLOTS && held < keys.len(), "{held}");
}
