use amml_runtime::BlockFace;

// The top of the block at `pos`, in the coordinates of its chunk section.
fn top(pos: [i32; 3]) -> [[f32; 3]; 4] {
    let [x, y, z] = pos.map(|axis| (axis & 15) as f32);
    [[x, y + 1.0, z], [x, y + 1.0, z + 1.0], [x + 1.0, y + 1.0, z + 1.0], [x + 1.0, y + 1.0, z]]
}

#[test]
fn a_slab_side_is_not_a_whole_face() {
    let side = [[0.0, 0.0, 0.0], [0.0, 0.5, 0.0], [1.0, 0.5, 0.0], [1.0, 0.0, 0.0]];
    assert!(BlockFace::of(&side, [0, 0, 0]).is_none());
}

#[test]
fn a_slab_top_is_not_a_whole_face() {
    let half = top([0, 0, 0]).map(|[x, _, z]| [x, 0.5, z]);
    assert!(BlockFace::of(&half, [0, 0, 0]).is_none());
}

#[test]
fn a_square_moved_off_the_block_is_not_a_whole_face() {
    let moved = top([0, 0, 0]).map(|[x, y, z]| [x + 0.25, y, z]);
    assert!(BlockFace::of(&moved, [0, 0, 0]).is_none());
}

#[test]
fn a_triangle_is_not_a_whole_face() {
    let mut triangle = top([0, 0, 0]);
    triangle[3] = triangle[2];
    assert!(BlockFace::of(&triangle, [0, 0, 0]).is_none());
}

#[test]
fn the_blocks_across_and_over_each_edge() {
    let pos = [-20, -61, 35];
    let face = BlockFace::of(&top(pos), pos).unwrap();
    assert_eq!(face.neighbour(0), [-21, -61, 35]);
    assert_eq!(face.neighbour(1), [-20, -61, 36]);
    assert_eq!(face.neighbour(2), [-19, -61, 35]);
    assert_eq!(face.neighbour(3), [-20, -61, 34]);
    assert_eq!(face.over(1), [-20, -60, 36]);
}

#[test]
fn a_face_on_the_low_side_looks_down_that_axis() {
    let west = [[0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 1.0], [0.0, 1.0, 0.0]];
    let face = BlockFace::of(&west, [16, 0, 0]).unwrap();
    assert_eq!(face.neighbour(0), [16, -1, 0]);
    assert_eq!(face.over(0), [15, -1, 0]);
}
