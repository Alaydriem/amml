use amml_runtime::{BlockFace, TintPainter};

fn top(pos: [i32; 3]) -> BlockFace {
    let [x, y, z] = pos.map(|axis| (axis & 15) as f32);
    let quad = [[x, y + 1.0, z], [x, y + 1.0, z + 1.0], [x + 1.0, y + 1.0, z + 1.0], [x + 1.0, y + 1.0, z]];
    BlockFace::of(&quad, pos).unwrap()
}

#[test]
fn multiply_keeps_alpha() {
    // Packed with red lowest and alpha highest.
    assert_eq!(TintPainter::multiply(0x80FF_FFFF, [255, 128, 0]), 0x8000_80FF);
    assert_eq!(TintPainter::multiply(0x2A80_8080, [255, 255, 255]), 0x2A80_8080);
}

#[test]
fn flat_line_is_left_out_between_two_cubes_of_the_biome() {
    for same_biome in [false, true] {
        for next_is_cube in [false, true] {
            for over_is_cube in [false, true] {
                let left_out = same_biome && next_is_cube && !over_is_cube;
                assert_eq!(TintPainter::flat_line(same_biome, next_is_cube, over_is_cube), !left_out);
            }
        }
    }
}

#[test]
fn grid_line_follows_multiples_of_four_at_negative_positions() {
    // Edge 0 of a top face is its low x edge, edge 2 its high x edge.
    for (x, low, high) in [(-4, true, false), (-1, false, true), (0, true, false), (3, false, true)] {
        let face = top([x, 0, 1]);
        assert_eq!(TintPainter::grid_line(&face, 0), low, "low edge of {x}");
        assert_eq!(TintPainter::grid_line(&face, 2), high, "high edge of {x}");
    }
}

#[test]
fn strip_is_two_hundredths_wide_and_lifted() {
    let strip = TintPainter::strip(&top([1, 2, 3]), 0);
    let expected = [[1.0, 3.004, 3.0], [1.0, 3.004, 4.0], [1.02, 3.004, 4.0], [1.02, 3.004, 3.0]];
    for (corner, want) in strip.iter().zip(expected) {
        for axis in 0..3 {
            assert!((corner[axis] - want[axis]).abs() < 1e-5, "{strip:?}");
        }
    }
}

#[test]
fn every_strip_faces_the_way_its_face_does() {
    let face = top([0, 0, 0]);
    let turn = |quad: &[[f32; 3]; 4]| {
        let [a, b]: [[f32; 3]; 2] = [1, 2].map(|at| std::array::from_fn(|axis| quad[at][axis] - quad[0][axis]));
        a[2] * b[0] - a[0] * b[2]
    };
    for side in 0..4 {
        assert!(turn(&TintPainter::strip(&face, side)) > 0.0, "side {side}");
    }
}

#[test]
fn recolor_gives_the_tint_at_the_brightness_of_the_old_color() {
    // A green vertex [48, 187, 11], packed with red lowest.
    assert_eq!(TintPainter::recolor(0x80_0B_BB_30, [255, 79, 163]), 0x80_78_3A_BB);
    assert_eq!(TintPainter::recolor(0x2A00_0000, [255, 79, 163]), 0x2A00_0000);
    assert_eq!(TintPainter::recolor(0xFFFF_FFFF, [255, 79, 163]), 0xFFA3_4FFF);
}

#[test]
fn a_tint_method_of_the_game_table_colors_itself() {
    let own: Vec<u8> = (0..=u8::MAX).filter(|method| TintPainter::colors_itself(*method)).collect();

    // Method 0 is none, 6 is water, and the game's table ends at 8.
    assert_eq!(own, [1, 2, 3, 4, 5, 7, 8]);
}
