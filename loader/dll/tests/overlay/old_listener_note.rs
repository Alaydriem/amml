use amml::OldListenerNote;

#[test]
fn each_mod_is_noted_once_until_the_next_bind() {
    let mut note = OldListenerNote::new();

    assert!(note.note(3));
    assert!(!note.note(3));
    assert!(note.note(4));
    note.clear();

    assert!(note.note(3));
}

#[test]
fn mods_past_the_limit_are_not_noted() {
    let mut note = OldListenerNote::new();
    for owner in 0..OldListenerNote::LIMIT {
        assert!(note.note(owner));
    }

    assert!(!note.note(OldListenerNote::LIMIT));
}
