use std::cell::Cell;

use amml::{MeshCalls, WorldMaterial};

use crate::mesh_layouts::{GATE_BUILDS, calls, gate_values};

const CORRECT: [u8; 4] = [1, 6, 8, 0];
const PACK: [u8; 4] = [1, 0, 1, 0];
const OTHER_PACK: [u8; 4] = [0, 2, 1, 1];

/// A `MaterialPtr`, its `RenderMaterialInfo` and its `RenderMaterial` in test memory. The bytes are cells, because the
/// material under test writes them while the test reads them.
struct FakeMaterial {
    calls: MeshCalls,
    pointer: Cell<usize>,
    info: Vec<Cell<usize>>,
    material: Vec<Cell<u8>>,
}

impl FakeMaterial {
    fn new(bytes: [u8; 4]) -> Self {
        let calls = calls(&gate_values(GATE_BUILDS[1])).unwrap();
        let info_words = calls.material_info_material / size_of::<usize>() + 1;
        let material_size = calls.material_bytes.into_iter().max().unwrap() + 1;
        let fake = Self {
            calls,
            pointer: Cell::new(0),
            info: vec![Cell::new(0); info_words],
            material: vec![Cell::new(0xEE); material_size],
        };
        fake.pointer.set(fake.info.as_ptr().expose_provenance());
        fake.info[info_words - 1].set(fake.material.as_ptr().expose_provenance());
        fake.set(bytes);
        fake
    }

    fn address(&self) -> usize {
        self.pointer.as_ptr().expose_provenance()
    }

    fn set(&self, bytes: [u8; 4]) {
        for (at, byte) in self.calls.material_bytes.into_iter().zip(bytes) {
            self.material[at].set(byte);
        }
    }

    fn bytes(&self) -> [u8; 4] {
        self.calls.material_bytes.map(|at| self.material[at].get())
    }

    // The bytes the draw saw, and what the draw gave.
    fn draw<R>(&self, world: &WorldMaterial, result: R) -> ([u8; 4], R) {
        let seen = Cell::new([0xFF; 4]);
        // SAFETY: the pointer, the info and the material are live test memory of the derived layout.
        let result = unsafe {
            world.draw_name_tag(self.address(), || {
                seen.set(self.bytes());
                result
            })
        };
        (seen.get(), result)
    }
}

#[test]
fn a_draw_uses_the_correct_material_and_gives_the_changed_one_back() {
    let fake = FakeMaterial::new(PACK);
    let world = WorldMaterial::new(fake.calls);

    assert_eq!(fake.draw(&world, Ok::<(), ()>(())), (CORRECT, Ok(())));
    assert_eq!(fake.bytes(), PACK);
}

#[test]
fn a_failed_draw_gives_the_changed_material_back() {
    let fake = FakeMaterial::new(PACK);
    let world = WorldMaterial::new(fake.calls);

    assert_eq!(fake.draw(&world, Err::<(), i32>(7)), (CORRECT, Err(7)));
    assert_eq!(fake.bytes(), PACK);
}

#[test]
fn a_material_that_changes_between_draws_is_read_again() {
    let fake = FakeMaterial::new(PACK);
    let world = WorldMaterial::new(fake.calls);
    fake.draw(&world, ());

    fake.set(OTHER_PACK);

    assert_eq!(fake.draw(&world, ()).0, CORRECT);
    assert_eq!(fake.bytes(), OTHER_PACK);
}

#[test]
fn a_material_with_a_null_hop_is_drawn_and_not_written() {
    let fake = FakeMaterial::new(PACK);
    let world = WorldMaterial::new(fake.calls);

    fake.info[fake.info.len() - 1].set(0);
    assert_eq!(fake.draw(&world, 5), (PACK, 5));

    fake.pointer.set(0);
    assert_eq!(fake.draw(&world, 6), (PACK, 6));
    assert_eq!(fake.bytes(), PACK);
}
