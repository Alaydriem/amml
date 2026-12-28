use amml_runtime::TintRange;

const RADIUS: i32 = TintRange::RADIUS as i32;

#[test]
fn every_column_has_lines_before_the_first_camera_position() {
    assert!(TintRange::default().holds([i32::MIN, i32::MAX]));
}

#[test]
fn the_range_ends_at_its_radius_on_each_side() {
    let mut range = TintRange::default();
    range.set([-3, 7]);
    for (x, z) in [(-RADIUS, 0), (RADIUS, 0), (0, -RADIUS), (0, RADIUS), (RADIUS, RADIUS)] {
        assert!(range.holds([x - 3, z + 7]));
    }
    for (x, z) in [(-RADIUS - 1, 0), (RADIUS + 1, 0), (0, -RADIUS - 1), (0, RADIUS + 1)] {
        assert!(!range.holds([x - 3, z + 7]));
    }
}

#[test]
fn the_range_follows_a_camera_only_after_the_slack() {
    let mut range = TintRange::default();
    assert_eq!(range.follow([5, 5]), None);
    assert_eq!(range.follow([6, 4]), None);
    assert_eq!(range.follow([7, 5]), Some([5, 5]));
    assert!(range.holds([7 + RADIUS, 5]));
    assert!(!range.holds([5 - RADIUS, 5]));
}
