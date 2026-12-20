//! 2048's hull reflection: each craft's blend of its four probe nodes' images
//! (`docs/ghidra/functions/vita-2048-eu-v104/hull-colour.md`, "The reflection row").
//!
//! The original blends the four images by [`Psp2Probes::taps`]' weights into the craft's row of one
//! atlas. Every step is on the raw texel: neither the images, the atlas nor its sample is gamma
//! decoded, so the array here is `Rgba8Unorm`, not HD's sRGB one. Its program addresses the row
//! at `v = 0.5 + 0.5 R.y` where HD's (`env_probe_uv`) reads `0.5 - 0.5 R.y`, so a row is stored
//! bottom up for the one shader function to serve both.

use std::cell::RefCell;

use oag_gpu::writes::Writes;
use oag_mesh_render::mesh_render::ENV_PROBE_LAYERS;
use oag_vex::psp2_probes::{Psp2Probes, REFLECTION_HEIGHT, REFLECTION_WIDTH};

use super::CRAFTS;

/// A node's decoded image, rows top down as the file holds them.
type Image = Vec<[u8; 4]>;

/// What one craft's layer was last written from: the weights, and the nodes' images so a craft
/// moving along a segment decodes nothing.
#[derive(Debug, Default)]
struct Row {
    taps: Option<[(usize, f32); 4]>,
    images: [Option<(usize, Image)>; 4],
}

/// The reflection maps on the GPU, one per craft at layer `2 * craft + 1`.
#[derive(Debug)]
pub(super) struct Reflection {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    rows: RefCell<[Row; CRAFTS]>,
}

impl Reflection {
    pub(super) fn new(device: &wgpu::Device) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("2048 hull reflection probes"),
            size: wgpu::Extent3d {
                width: REFLECTION_WIDTH as u32,
                height: REFLECTION_HEIGHT as u32,
                depth_or_array_layers: ENV_PROBE_LAYERS,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        Self {
            texture,
            view,
            rows: RefCell::default(),
        }
    }

    pub(super) fn view(&self) -> &wgpu::TextureView {
        &self.view
    }

    /// Writes `craft`'s map for a craft at `position`, unless it holds that blend already.
    pub(super) fn write(
        &self,
        queue: &dyn Writes,
        probes: &Psp2Probes,
        craft: usize,
        position: [f32; 3],
    ) {
        let Some(taps) = probes.taps(position) else {
            return;
        };
        let row = &mut self.rows.borrow_mut()[craft];
        if row.taps == Some(taps) {
            return;
        }
        row.taps = Some(taps);
        for (slot, (node, _)) in row.images.iter_mut().zip(taps) {
            if slot.as_ref().is_none_or(|(held, _)| *held != node) {
                *slot = decode(probes, node).map(|image| (node, image));
            }
        }
        let images = row
            .images
            .each_ref()
            .map(|slot| slot.as_ref().map_or(&[][..], |(_, image)| image.as_slice()));
        let pixels = blend(images, taps.map(|(_, weight)| weight));
        let mut layer = self.texture.as_image_copy();
        layer.origin.z = (2 * craft + 1) as u32;
        let mut size = self.texture.size();
        size.depth_or_array_layers = 1;
        queue.write_texture(
            layer,
            bytemuck::cast_slice(&pixels),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(REFLECTION_WIDTH as u32 * 4),
                rows_per_image: Some(REFLECTION_HEIGHT as u32),
            },
            size,
        );
    }
}

fn decode(probes: &Psp2Probes, node: usize) -> Option<Image> {
    oag_texture::gxt::decode_pvrtii_4bpp(
        probes.reflection_raw(node)?,
        REFLECTION_WIDTH as u32,
        REFLECTION_HEIGHT as u32,
    )
}

/// The weighted sum of the images' raw texels, rows bottom up. An image that did not decode adds
/// nothing.
fn blend(images: [&[[u8; 4]]; 4], weights: [f32; 4]) -> Image {
    let mut out = vec![[0, 0, 0, 255]; REFLECTION_WIDTH * REFLECTION_HEIGHT];
    let rows = out.as_chunks_mut::<REFLECTION_WIDTH>().0;
    for (y, line) in rows.iter_mut().enumerate() {
        let from = (REFLECTION_HEIGHT - 1 - y) * REFLECTION_WIDTH;
        for (x, texel) in line.iter_mut().enumerate() {
            let mut sum = [0.0_f32; 3];
            for (image, weight) in images.iter().zip(weights) {
                if let Some(source) = image.get(from + x) {
                    for (total, &c) in sum.iter_mut().zip(source) {
                        *total += f32::from(c) * weight;
                    }
                }
            }
            for (c, total) in texel.iter_mut().zip(sum) {
                *c = (total + 0.5) as u8;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_row_is_the_raw_weighted_sum_stored_bottom_up() {
        let flat = |v: u8| vec![[v, v, v, 255]; REFLECTION_WIDTH * REFLECTION_HEIGHT];
        // Node 0 bright in its last row, the one `R.y = 1` reads.
        let mut sky = flat(0);
        for texel in &mut sky[(REFLECTION_HEIGHT - 1) * REFLECTION_WIDTH..] {
            *texel = [200, 100, 0, 255];
        }
        let (b, c, d) = (flat(40), flat(80), flat(120));
        let out = blend([&sky, &b, &c, &d], [0.5, 0.25, 0.125, 0.125]);
        let rest = 35;
        assert_eq!(out[0], [100 + rest, 50 + rest, rest, 255], "R.y = 1");
        assert_eq!(out[REFLECTION_WIDTH], [rest, rest, rest, 255]);
    }

    /// A `.probes` file of two segments, ten apart, with black images.
    fn two_segments() -> Psp2Probes {
        let mut file = Vec::new();
        file.extend(4_u32.to_le_bytes());
        file.extend(2_u32.to_le_bytes());
        file.extend([0; 8]);
        for p in [
            [0.0_f32, 0.0, 0.0],
            [0.0, 0.0, 10.0],
            [10.0, 0.0, 0.0],
            [10.0, 0.0, 10.0],
        ] {
            file.extend(p.iter().chain(&[1.0]).flat_map(|c| c.to_le_bytes()));
        }
        file.extend(vec![0; 4 * (72 + REFLECTION_WIDTH * REFLECTION_HEIGHT / 2)]);
        Psp2Probes::parse(&file).expect("parses")
    }

    #[test]
    fn a_craft_between_two_segments_reflects_all_four_nodes_undecoded() {
        let Some(adapter) = oag_gpu::test_adapter::request(&Default::default()) else {
            eprintln!("no GPU adapter: skipping");
            return;
        };
        let (device, queue) =
            pollster::block_on(adapter.request_device(&Default::default())).expect("a device");
        let reflection = Reflection::new(&device);
        let format = reflection.texture.format();
        assert_eq!(
            format,
            format.remove_srgb_suffix(),
            "the original samples the raw texel"
        );
        reflection.write(&queue, &two_segments(), 3, [2.5, 0.0, 5.0]);
        let rows = reflection.rows.borrow();
        let nodes = rows[3].images.each_ref().map(|i| i.as_ref().map(|i| i.0));
        assert_eq!(nodes, [Some(0), Some(1), Some(2), Some(3)]);
    }
}
