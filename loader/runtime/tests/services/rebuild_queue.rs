use amml_runtime::RebuildQueue;

type Column = ([i32; 3], [i32; 3]);

fn drain(queue: &mut RebuildQueue) -> Vec<Column> {
    let mut all = Vec::new();
    while !queue.is_empty() {
        all.extend(queue.take());
    }
    all
}

// The chunk position of a column box.
fn chunk(column: &Column) -> [i32; 2] {
    [column.0[0].div_euclid(16), column.0[2].div_euclid(16)]
}

#[test]
fn the_queue_gives_the_nearest_columns_first() {
    let mut queue = RebuildQueue::new();
    queue.start([-3, 5], None, 6);
    let first = queue.take();
    assert_eq!(first.len(), RebuildQueue::BATCH);
    assert_eq!(first[0], ([-48, -64, 80], [-33, 319, 95]));
    let mut all = first;
    all.extend(drain(&mut queue));
    assert_eq!(all.len(), 13 * 13);
    let far: Vec<i32> = all.iter().map(|c| (chunk(c)[0] + 3).pow(2) + (chunk(c)[1] - 5).pow(2)).collect();
    assert!(far.is_sorted());
    let mut seen: Vec<[i32; 2]> = all.iter().map(chunk).collect();
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(seen.len(), 13 * 13);
}

#[test]
fn a_second_start_replaces_the_first() {
    let mut queue = RebuildQueue::new();
    queue.start([0, 0], None, 8);
    queue.take();
    queue.start([100, 100], None, 1);
    let all = drain(&mut queue);
    assert_eq!(all.len(), 9);
    assert!(all.iter().all(|c| (99..=101).contains(&chunk(c)[0]) && (99..=101).contains(&chunk(c)[1])));
}

#[test]
fn a_radius_over_the_limit_is_clamped() {
    let mut queue = RebuildQueue::new();
    queue.start([0, 0], None, u32::MAX);
    let side = 2 * RebuildQueue::MAX_RADIUS as usize + 1;
    assert_eq!(drain(&mut queue).len(), side * side);
}

#[test]
fn clear_leaves_nothing_to_take() {
    let mut queue = RebuildQueue::new();
    queue.start([0, 0], None, 4);
    queue.clear();
    assert!(queue.is_empty());
    assert!(queue.take().is_empty());
}

// The chunks of every column a start gives, in order.
fn started(center: [i32; 2], second: Option<[i32; 2]>, radius: u32) -> Vec<[i32; 2]> {
    let mut queue = RebuildQueue::new();
    queue.start(center, second, radius);
    drain(&mut queue).iter().map(chunk).collect()
}

fn distinct(mut chunks: Vec<[i32; 2]>) -> usize {
    chunks.sort_unstable();
    chunks.dedup();
    chunks.len()
}

#[test]
fn two_overlapping_squares_give_each_column_once_from_the_camera_outwards() {
    let all = started([0, 0], Some([3, 1]), 2);
    // Two squares of 25 with 2 x 4 columns in common.
    assert_eq!(all.len(), 25 + 25 - 8);
    assert_eq!(distinct(all.clone()), all.len());
    assert_eq!(all[0], [0, 0]);
    assert!(all.iter().map(|[x, z]| x * x + z * z).collect::<Vec<i32>>().is_sorted());
    assert!(all.contains(&[5, 3]));
}

#[test]
fn two_far_centres_give_both_squares_and_no_more_than_two_of_the_largest() {
    let side = 2 * RebuildQueue::MAX_RADIUS as usize + 1;
    let all = started([0, 0], Some([100_000_000, -100_000_000]), u32::MAX);
    assert_eq!(all.len(), 2 * side * side);
    assert_eq!(distinct(all.clone()), all.len());
    // The square of the camera comes whole before the far one.
    assert!(all[..side * side].iter().all(|[x, z]| x.abs() <= 96 && z.abs() <= 96));
}

#[test]
fn a_second_centre_at_the_first_changes_nothing() {
    assert_eq!(started([-3, 5], Some([-3, 5]), 6), started([-3, 5], None, 6));
}

#[test]
fn a_followed_square_queues_only_the_columns_that_came_in() {
    let mut queue = RebuildQueue::new();
    queue.follow([0, 0], [2, 0], 3);
    let all: Vec<[i32; 2]> = drain(&mut queue).iter().map(chunk).collect();
    // Two rows of seven at the side the square went to.
    assert_eq!(all.len(), 2 * 7);
    assert!(all.iter().all(|[x, z]| (4..=5).contains(x) && z.abs() <= 3));
}

#[test]
fn a_queue_that_follows_without_being_taken_holds_one_square_at_most() {
    let mut queue = RebuildQueue::new();
    for step in 0..50 {
        queue.follow([step * 2, step], [step * 2 + 2, step + 1], 3);
    }
    let all: Vec<[i32; 2]> = drain(&mut queue).iter().map(chunk).collect();
    assert_eq!(all.len(), 7 * 7);
    assert_eq!(distinct(all), 7 * 7);
}
