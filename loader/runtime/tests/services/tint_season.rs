use amml_runtime::TintSeason;

#[test]
fn a_season_layer_becomes_the_layer_of_leaves_without_snow() {
    assert_eq!(TintSeason::without_snow(9), 5);
    assert_eq!(TintSeason::without_snow(10), 7);
    for layer in [0, 5, 7, 8, 11] {
        assert_eq!(TintSeason::without_snow(layer), layer);
    }
}

#[test]
fn a_season_colour_is_told_from_a_foliage_colour() {
    for red in [15, 16, 47, 48, 79, 80, 111, 112, 143, 144, 175, 176] {
        assert!(TintSeason::is_season_color(u32::from_le_bytes([red, 130, 255, 255])), "{red}");
    }
    // Not full blue, not a column of the lookup, and the two columns that no leaf uses.
    for color in [[47, 130, 254, 255], [96, 130, 255, 255], [207, 130, 255, 255], [255, 255, 255, 255]] {
        assert!(!TintSeason::is_season_color(u32::from_le_bytes(color)), "{color:?}");
    }
}
