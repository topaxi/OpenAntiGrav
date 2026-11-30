//! Pure's HUD text, glyph by glyph, against the quads the original draws: a GE list of the PSP
//! (USA) Time Trial grid, `docs/ui/hud.md`, "Pure's HUD text pens".
//!
//! Through [`super::Overlay`], so the layout, the title's `HudArt`, the disc's fonts and the
//! renderer's pens are all the ones a race draws with. **`#[ignore]`d**: needs the disc and a GPU
//! adapter (else it skips).

use oag_hud::{PaceTier, Readout, TimeTrialPace};

use super::Overlay;

/// `(x, y, width, height)` of one glyph quad in the 480x272 grid.
type Rect = [f32; 4];

/// The quads of the strings `0`, `LAP`, `1`, `/`, `3`, `CURRENT`, `0.21.4`, `BEST` and
/// `0.00.00`, in one frame of Vineta K.
const COMMON: &[Rect] = &[
    [431.5, 206.5, 28.8, 33.3],
    [1.0, 227.0, 12.0, 19.0],
    [8.0, 227.0, 12.0, 18.0],
    [15.0, 227.0, 12.0, 18.0],
    [-2.0, 230.0, 14.0, 37.0],
    [7.0, 244.0, 15.6, 22.2],
    [20.0, 247.0, 19.8, 22.2],
    [1.0, -4.0, 12.0, 18.0],
    [8.0, -4.0, 12.0, 18.0],
    [15.0, -4.0, 12.0, 18.0],
    [22.0, -4.0, 12.0, 18.0],
    [29.0, -4.0, 12.0, 18.0],
    [36.0, -4.0, 12.0, 18.0],
    [43.0, -4.0, 12.0, 18.0],
    [-0.5, 1.5, 28.8, 33.3],
    [23.5, 1.5, 13.5, 33.3],
    [31.5, 1.5, 28.8, 33.3],
    [53.5, 1.5, 12.6, 33.3],
    [61.5, 1.5, 13.5, 33.3],
    [69.5, 1.5, 28.8, 33.3],
    [1.0, 26.0, 12.0, 18.0],
    [8.0, 26.0, 12.0, 18.0],
    [15.0, 26.0, 12.0, 18.0],
    [22.0, 26.0, 12.0, 18.0],
    [1.0, 35.0, 19.2, 22.2],
    [17.0, 35.0, 9.0, 22.2],
    [22.0, 35.0, 19.2, 22.2],
    [36.0, 35.0, 19.2, 22.2],
    [52.0, 35.0, 9.0, 22.2],
    [57.0, 35.0, 19.2, 22.2],
    [71.0, 35.0, 19.2, 22.2],
];

/// `BRONZE TIME`, right-aligned at 476: eleven quads, the space's among them.
const CAPTION: &[Rect] = &[
    [397.0, -4.0, 12.0, 18.0],
    [404.0, -4.0, 12.0, 18.0],
    [411.0, -4.0, 12.0, 18.0],
    [418.0, -4.0, 12.0, 18.0],
    [425.0, -4.0, 12.0, 19.0],
    [432.0, -4.0, 12.0, 18.0],
    [438.0, -4.0, 6.0, 18.0],
    [446.0, -4.0, 12.0, 18.0],
    [453.0, -4.0, 12.0, 19.0],
    [460.0, -4.0, 12.0, 18.0],
    [467.0, -4.0, 12.0, 18.0],
];

/// `1.48.5`, from the same Vineta K frame.
const COUNTDOWN: &[Rect] = &[
    [383.5, 1.5, 12.6, 33.3],
    [391.5, 1.5, 13.5, 33.3],
    [399.5, 1.5, 28.8, 33.3],
    [420.5, 1.5, 29.7, 33.3],
    [444.5, 1.5, 13.5, 33.3],
    [452.5, 1.5, 28.8, 33.3],
];

/// `2.46.1`, from Citta Nuova: a string ending in `1` stands 16 px left of its authored place.
const COUNTDOWN_ENDING_IN_ONE: &[Rect] = &[
    [367.5, 1.5, 28.8, 33.3],
    [391.5, 1.5, 13.5, 33.3],
    [399.5, 1.5, 28.8, 33.3],
    [420.5, 1.5, 28.8, 33.3],
    [444.5, 1.5, 13.5, 33.3],
    [453.5, 1.5, 12.6, 33.3],
];

/// The rect and the texels `(u, v, width, height)` of three glyphs of the same list: the lap `1`
/// and the speed `0` of the `HUD` face and the `C` of `CURRENT` in `HUDSmall`.
const TEXELS: &[(Rect, [f32; 4])] = &[
    ([-2.0, 230.0, 14.0, 37.0], [205.5, 5.5, 15.0, 38.0]),
    ([431.5, 206.5, 28.8, 33.3], [172.5, 5.5, 33.0, 38.0]),
    ([1.0, -4.0, 12.0, 18.0], [45.5, 22.5, 13.0, 19.0]),
];

fn device() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::default();
    let adapter = oag_gpu::test_adapter::request(&instance)?;
    pollster::block_on(adapter.request_device(&Default::default())).ok()
}

/// The text quads `(rect, uv)` of one HUD frame showing the clocks given in seconds.
fn quads(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    overlay: &mut Overlay,
    current_s: f32,
    countdown_s: f32,
) -> Vec<(Rect, [f32; 4])> {
    let mut readout = Readout::blank();
    readout.lap = 1;
    readout.laps = 3;
    readout.lap_ticks = (current_s * 60.0).round() as u64;
    readout.time_trial_pace = Some(TimeTrialPace {
        tier: PaceTier::Bronze,
        remaining_ticks: (countdown_s * 60.0).round() as u32,
        missed: false,
    });
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("pure hud text"),
        size: wgpu::Extent3d {
            width: 480,
            height: 272,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = target.create_view(&Default::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    overlay.draw(
        device,
        queue,
        &mut encoder,
        &view,
        &readout,
        None,
        (0.0, 0.0, 480.0, 272.0),
    );
    queue.submit(Some(encoder.finish()));
    let mut out = overlay.values.text_quads();
    out.extend(overlay.captions.text_quads());
    out
}

fn near(a: &[f32; 4], b: &[f32; 4]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.05)
}

/// Every expected quad is drawn, to a twentieth of a pixel.
fn assert_drawn(drawn: &[(Rect, [f32; 4])], expected: &[Rect]) {
    for want in expected {
        assert!(
            drawn.iter().any(|(got, _)| near(got, want)),
            "no quad at {want:?}; drawn near it: {:?}",
            drawn
                .iter()
                .filter(|(got, _)| (got[0] - want[0]).abs() < 6.0 && (got[1] - want[1]).abs() < 6.0)
                .collect::<Vec<_>>()
        );
    }
}

#[test]
#[ignore = "needs data/images/pure-psp-usa.chd and a GPU adapter"]
fn the_time_trial_hud_draws_each_glyph_where_the_original_does() {
    let Some(image) = oag_testdata::image("pure-psp-usa.chd") else {
        return;
    };
    let Some((device, queue)) = device() else {
        println!("skipping: no GPU adapter");
        return;
    };
    let loaded = oag_raceplay::load(&oag_raceplay::Options {
        source: image.display().to_string(),
        mode: oag_race::Mode::TimeTrial,
        ..oag_raceplay::Options::default()
    })
    .expect("loading a Pure race");
    let mut overlay = Overlay::new(
        &device,
        &queue,
        wgpu::TextureFormat::Rgba8Unorm,
        &loaded.hud,
        oag_display::display::HudScale::Linear,
    )
    .expect("the overlay")
    .expect("a layout");

    let drawn = quads(&device, &queue, &mut overlay, 21.4, 108.5);
    assert_drawn(&drawn, COMMON);
    assert_drawn(&drawn, CAPTION);
    assert_drawn(&drawn, COUNTDOWN);
    for (rect, texels) in TEXELS {
        assert!(
            drawn
                .iter()
                .any(|(got, uv)| near(got, rect) && near(uv, texels)),
            "{rect:?} does not sample {texels:?}"
        );
    }

    let drawn = quads(&device, &queue, &mut overlay, 21.4, 166.1);
    assert_drawn(&drawn, COUNTDOWN_ENDING_IN_ONE);
}
