//! The HUD's glow under a speed pad's boost and an absorbed pickup: `n3ds_drive::glow`'s mesh,
//! added over the display, the GE having no bloom.

use core::ffi::c_void;

use n3ds_drive::glow::Mesh;
use psp::sys::{self, BlendFactor, BlendOp, GuPrimitive, GuState, VertexType};

use super::Fit;
use crate::gu;

#[repr(C)]
#[derive(Clone, Copy)]
struct Node {
    color: u32,
    at: [f32; 3],
}

/// Draws `mesh` into the open list, or nothing where the list has no room.
///
/// # Safety
///
/// Inside a frame.
#[inline(never)]
pub(super) unsafe fn draw(mesh: &Mesh, fit: Fit) -> u32 {
    let (wide, high) = (mesh.columns.len(), mesh.rows().len());
    // Indices are 16 bits.
    if wide < 2 || high < 2 || wide * high > usize::from(u16::MAX) {
        return 0;
    }
    // SAFETY: the caller's; both blocks are the open list's own, as long as what is written.
    unsafe {
        let Some(nodes) = gu::memory(wide * high * size_of::<Node>()) else {
            return 0;
        };
        let Some(indices) = gu::memory((wide - 1) * (high - 1) * 6 * size_of::<u16>()) else {
            return 0;
        };
        let (mut into, indices) = (nodes.cast::<Node>(), indices.cast::<u16>());
        for (&y, colors) in mesh.rows() {
            for (&x, &color) in mesh.columns.iter().zip(colors) {
                let [x, y] = [x, y].map(|v| v * fit.scale);
                into.write(Node {
                    color: u32::from_le_bytes(color),
                    at: [fit.offset[0] + x, fit.offset[1] + y, 0.0],
                });
                into = into.add(1);
            }
        }
        let mut count = 0;
        let rows = mesh.rows().zip(mesh.rows().skip(1));
        for (row, ((_, above), (_, below))) in rows.enumerate() {
            let colors = above.array_windows().zip(below.array_windows());
            for (at, (above, below)) in colors.enumerate() {
                if *above == [n3ds_drive::glow::BLACK; 2] && *below == [n3ds_drive::glow::BLACK; 2]
                {
                    continue;
                }
                let a = (row * wide + at) as u16;
                let d = a + wide as u16;
                for index in [a, a + 1, d + 1, a, d + 1, d] {
                    indices.add(count).write(index);
                    count += 1;
                }
            }
        }
        sys::sceGuDisable(GuState::Texture2D);
        sys::sceGuBlendFunc(
            BlendOp::Add,
            BlendFactor::Fix,
            BlendFactor::Fix,
            0xff_ffff,
            0xff_ffff,
        );
        sys::sceGuDrawArray(
            GuPrimitive::Triangles,
            VertexType::COLOR_8888
                | VertexType::VERTEX_32BITF
                | VertexType::INDEX_16BIT
                | VertexType::TRANSFORM_2D,
            count as i32,
            indices.cast::<c_void>(),
            nodes,
        );
        sys::sceGuEnable(GuState::Texture2D);
        sys::sceGuBlendFunc(
            BlendOp::Add,
            BlendFactor::SrcAlpha,
            BlendFactor::OneMinusSrcAlpha,
            0,
            0,
        );
        count as u32
    }
}
