//! What the race writes into a drawable's glow table for a per-instance program.

use std::cell::RefCell;

use oag_gpu::writes::Writes;
use oag_mesh::mesh::material::encode::{self, Program};
use oag_mesh::mesh::material::{Material, Surface};

use super::bindless::{drawable_of, strips};
use super::scene_build::test_gpu;

/// Every buffer write, as `(offset, bytes)`, in order.
#[derive(Default)]
struct Recorded(RefCell<Vec<(u64, Vec<u8>)>>);

impl Writes for Recorded {
    fn write_buffer(&self, _: &wgpu::Buffer, offset: wgpu::BufferAddress, data: &[u8]) {
        self.0.borrow_mut().push((offset, data.to_vec()));
    }

    fn write_texture(
        &self,
        _: wgpu::TexelCopyTextureInfo<'_>,
        _: &[u8],
        _: wgpu::TexelCopyBufferLayout,
        _: wgpu::Extent3d,
    ) {
        unreachable!("a glow write is a buffer write");
    }
}

impl Recorded {
    fn taken(&self) -> Vec<(u64, Vec<u8>)> {
        self.0.take()
    }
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
    let writes = Recorded::default();
    let words = bytemuck::bytes_of(&[0.1_f32, 0.2, 0.3, 0.4]).to_vec();

    drawable.write_program_glow(&writes, Program::BombTint, [0.1, 0.2, 0.3], 0.4);
    let bomb = writes.taken();
    drawable.write_program_glow(&writes, Program::MineRim, [0.1, 0.2, 0.3], 0.4);
    let mines = writes.taken();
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
        writes.taken().is_empty(),
        "no row runs the electricity program"
    );
}
