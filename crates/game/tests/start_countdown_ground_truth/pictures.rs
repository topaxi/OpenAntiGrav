//! The disc's own countdown models, drawn alone on a black screen and measured
//! against the original's frames (`docs/rendering/start-gantry.md`, "The start
//! countdown on the original").

use oag_game::hud_countdown::{StartModels, Surface};
use oag_game::start_countdown::{Ring, Shown, shown};
use oag_raceplay as race;
use oag_title::hud::StartCountdown;

const WIDTH: u32 = 480;
const HEIGHT: u32 = 272;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

struct Stand {
    device: wgpu::Device,
    queue: wgpu::Queue,
    models: StartModels,
    art: StartCountdown,
}

fn stand(image: &str, mode: oag_race::Mode) -> Option<Stand> {
    let image = oag_testdata::image(image)?;
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        mode,
        no_effects: true,
        ..race::Options::default()
    })
    .expect("loading the race");
    let art = loaded.hud.art.start_countdown.expect("a countdown");
    let instance = wgpu::Instance::default();
    let adapter = oag_gpu::test_adapter::request(&instance)?;
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).ok()?;
    let models = StartModels::new((&device, &queue, FORMAT), loaded.start_art, art.pass())
        .expect("the countdown models");
    Some(Stand {
        device,
        queue,
        models,
        art,
    })
}

impl Stand {
    /// What the title shows at `tick` with no gantry.
    fn shown(&self, tick: u64) -> Shown {
        shown(Some(self.art), tick, tick as f32 / 60.0, false).unwrap_or_default()
    }

    /// The RGB pixels of `shown` over black.
    fn pixels(&mut self, shown: &Shown) -> Vec<[u8; 3]> {
        let size = wgpu::Extent3d {
            width: WIDTH,
            height: HEIGHT,
            depth_or_array_layers: 1,
        };
        let target = self.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = target.create_view(&Default::default());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        drop(encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        }));
        self.models.draw(
            (&self.device, &self.queue),
            &mut encoder,
            Surface {
                view: &view,
                viewport: (0.0, 0.0, WIDTH as f32, HEIGHT as f32),
                target_size: (WIDTH, HEIGHT),
            },
            shown,
            false,
        );
        let padded = (WIDTH as usize * 4).div_ceil(256) * 256;
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: (padded * HEIGHT as usize) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded as u32),
                    rows_per_image: Some(HEIGHT),
                },
            },
            size,
        );
        self.queue.submit(Some(encoder.finish()));
        let slice = buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("polling");
        let data = slice.get_mapped_range().expect("mapped");
        let mut out = Vec::with_capacity((WIDTH * HEIGHT) as usize);
        for row in data.chunks(padded) {
            for pixel in row[..WIDTH as usize * 4].chunks(4) {
                out.push([pixel[0], pixel[1], pixel[2]]);
            }
        }
        out
    }
}

/// `(count, [left, right, top, bottom])` of the pixels `hit` accepts.
fn extent(pixels: &[[u8; 3]], hit: impl Fn([u8; 3]) -> bool) -> (usize, [u32; 4]) {
    let mut count = 0;
    let mut at = [u32::MAX, 0, u32::MAX, 0];
    for (index, pixel) in pixels.iter().enumerate() {
        if !hit(*pixel) {
            continue;
        }
        count += 1;
        let (x, y) = (index as u32 % WIDTH, index as u32 / WIDTH);
        at = [at[0].min(x), at[1].max(x), at[2].min(y), at[3].max(y)];
    }
    (count, at)
}

fn near_white(pixel: [u8; 3]) -> bool {
    pixel.iter().all(|&c| c > 200)
}

/// The original's criterion: more than 150 near-white pixels in the glyph box.
/// `3`, `2`, `1` first read on ticks 130, 175 and 220, `GO` on 288 where no gantry
/// jumps the clock, and nothing is left from 331.
#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd and a GPU adapter"]
fn pulses_glyphs_appear_on_the_original_ticks_at_the_original_size() {
    let Some(mut stand) = stand("data/images/pulse-psp-usa.chd", oag_race::Mode::Zone) else {
        return;
    };
    let mut on = Vec::new();
    let mut was = false;
    for tick in 91..340 {
        let digits_only = Shown {
            ring: None,
            ..stand.shown(tick)
        };
        let (count, _) = extent(&stand.pixels(&digits_only), near_white);
        let is = count > 150;
        if is && !was {
            on.push(tick);
        }
        was = is;
    }
    assert_eq!(on.len(), 4, "four glyphs, each once: {on:?}");
    for (got, want) in on.iter().zip([130, 175, 220, 288]) {
        assert!(got.abs_diff(want) <= 3, "glyph ticks {on:?}");
    }
    assert!(!was, "nothing is left at tick 339");

    // The `3`'s box on the original: x 196..283, y 79..122.
    let three = Shown {
        ring: None,
        ..stand.shown(140)
    };
    let (_, [left, right, top, bottom]) = extent(&stand.pixels(&three), near_white);
    for (got, want) in [(left, 196), (right, 283), (top, 79), (bottom, 122)] {
        assert!(
            got.abs_diff(want) <= 3,
            "the 3 is at x {left}..{right}, y {top}..{bottom}"
        );
    }
}

/// The dark ring behind the digits: `(23, 5, 5)` at full alpha, gone by 301.
#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd and a GPU adapter"]
fn pulses_ring_is_drawn_in_its_own_tint_and_fades_out() {
    let Some(mut stand) = stand("data/images/pulse-psp-usa.chd", oag_race::Mode::Zone) else {
        return;
    };
    let mut ring = |tick| {
        let ring_only = Shown {
            digits: None,
            ..stand.shown(tick)
        };
        let pixels = stand.pixels(&ring_only);
        let brightest = pixels
            .iter()
            .copied()
            .max_by_key(|p| u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]))
            .unwrap();
        (extent(&pixels, |p| p[0] > 4).0, brightest)
    };
    let (count, brightest) = ring(150);
    assert!(count > 500, "{count} ring pixels");
    for (got, want) in brightest.into_iter().zip([23_u8, 5, 5]) {
        assert!(got.abs_diff(want) <= 3, "ring colour {brightest:?}");
    }
    assert_eq!(ring(301).0, 0);
}

/// Pure's rings against the original's frames: blue then green, and the outer
/// radius the frames measure, from the top edge to y 101 (36 px before the
/// release, 42 at tick 280, 74 at 304, each within the capture's 2 ticks).
#[test]
#[ignore = "needs data/images/pure-psp-usa.chd and a GPU adapter"]
fn pures_rings_are_blue_then_green_and_grow_after_the_release() {
    let Some(mut stand) = stand("data/images/pure-psp-usa.chd", oag_race::Mode::TimeTrial) else {
        return;
    };
    // The arcs' alpha sweeps along them on a 0.983 s loop, so the outer edge is
    // taken over one whole loop.
    let mut ring = |tick| {
        let shown = stand.shown(tick);
        let mut radius = 0.0_f32;
        let mut sum = [0_u64; 3];
        for phase in 0..8 {
            let ring_only = Shown {
                word: None,
                ring: shown.ring.map(|ring| Ring {
                    seconds: phase as f32 * 0.983 / 8.0,
                    ..ring
                }),
                ..shown
            };
            for (index, pixel) in stand.pixels(&ring_only).iter().enumerate() {
                if pixel.iter().all(|&c| c < 24) {
                    continue;
                }
                radius = radius.max(101.0 - (index as u32 / WIDTH) as f32);
                for (total, &c) in sum.iter_mut().zip(pixel) {
                    *total += u64::from(c);
                }
            }
        }
        (radius, sum)
    };
    let mut radii = Vec::new();
    for (tick, green) in [(270, false), (280, true), (304, true)] {
        let (radius, [r, g, b]) = ring(tick);
        assert!(r < g.max(b) / 4, "tick {tick}: {r} {g} {b}");
        assert_eq!(g > b, green, "tick {tick}: {r} {g} {b}");
        radii.push(radius);
    }
    for (got, want) in radii.iter().zip([36.0_f32, 42.0, 74.0]) {
        assert!((got - want).abs() <= 6.0, "radii {radii:?}");
    }
    assert_eq!(ring(314).0, 0.0);
}
