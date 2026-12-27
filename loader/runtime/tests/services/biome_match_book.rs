use std::thread;

use amml_runtime::BiomeMatchBook;

#[test]
fn a_learned_answer_is_kept_for_its_id() {
    let book = BiomeMatchBook::new();
    let generation = book.begin();
    assert_eq!(book.get(generation, 0), None);
    book.learn(generation, 0, false);
    book.learn(generation, u16::MAX, true);
    assert_eq!(book.get(generation, 0), Some(false));
    assert_eq!(book.get(generation, u16::MAX), Some(true));
    assert_eq!(book.get(generation, 1), None);
}

#[test]
fn an_answer_of_an_old_generation_is_not_used() {
    let book = BiomeMatchBook::new();
    let old = book.begin();
    book.learn(old, 7, true);
    book.reset();
    let new = book.begin();
    assert_ne!(old, new);
    assert_eq!(book.get(new, 7), None);
    // A build that began before the reset writes late.
    book.learn(old, 7, true);
    assert_eq!(book.get(new, 7), None);
}

#[test]
fn threads_read_only_answers_of_their_own_generation() {
    let book = BiomeMatchBook::new();
    thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                for _ in 0..2_000 {
                    let generation = book.begin();
                    let matches = generation.is_multiple_of(2);
                    book.learn(generation, 3, matches);
                    assert!(book.get(generation, 3).is_none_or(|held| held == matches));
                }
            });
        }
        scope.spawn(|| (0..2_000).for_each(|_| book.reset()));
    });
}
