//! What the race writes into a drawable's glow table for a per-instance program.

use std::cell::RefCell;

use oag_gpu::writes::Log;
use oag_mesh::mesh::material::{Material, Surface};
use oag_mesh_render::mesh_render::encode::{self, Program};

use super::bindless::{drawable_of, strips};
use super::scene_build::test_gpu;

/// Every buffer write logged so far, as `(offset, bytes)`, in order, emptying the log.
fn taken(writes: &RefCell<Log>) -> Vec<(u64, Vec<u8>)> {
    let log = writes.take();
    log.buffer_writes()
        .map(|(offset, bytes)| (offset, bytes.to_vec()))
        .collect()
}

#[test]
fn a_program_write_reaches_the_tint_and_offset_of_each_row_that_runs_it_and_no_other() {
    let Some((device, queue)) = test_gpu() else {
        return;
    };
    let mine = |brightness| {
        encode::row(&Material::of(Surface::MineRim {
            colour: [1.0; 3],
            brightness,
        }))
    };
    let mut model = strips(1);
    model.emissive = vec![
        encode::row(&Material::of(Surface::BombTint {
            colour: [1.0; 3],
            brightness: 1.0,
        })),
        mine(0.5),
        mine(0.25),
    ];
    let drawable = drawable_of(&device, &queue, model, false);
    let writes = RefCell::new(Log::default());
    let words = bytemuck::bytes_of(&[0.1_f32, 0.2, 0.3, 0.4]).to_vec();

    drawable.write_program_glow(&writes, Program::BombTint, [0.1, 0.2, 0.3], 0.4);
    let bomb = taken(&writes);
    drawable.write_program_glow(&writes, Program::MineRim, [0.1, 0.2, 0.3], 0.4);
    let mines = taken(&writes);
    drawable.write_program_glow(&writes, Program::Electricity, [0.1, 0.2, 0.3], 0.4);

    let [(bomb_at, _)] = bomb[..] else {
        panic!("one bomb row, {} writes", bomb.len());
    };
    let row = std::mem::size_of::<[f32; 4]>() as u64;
    assert_eq!(
        mines,
        [(bomb_at + row, words.clone()), (bomb_at + 2 * row, words)]
    );
    assert!(
        taken(&writes).is_empty(),
        "no row runs the electricity program"
    );
}
