//! 2048's HUD text, glyph by glyph, against the pixels the original draws on the 17 `2048-vita`
//! pairs: `docs/formats/2048-hud.md`, "The text builder".
//!
//! Through [`super::Overlay`], so the layout, the title's `HudArt`, the disc's face and the
//! renderer's pens are the ones a race draws with. **`#[ignore]`d**: needs the extracted Vita
//! package and a GPU adapter (else it skips).

use oag_hud::Readout;

use super::Overlay;

/// `(x, y, width, height)` of one glyph quad in the 960x544 grid.
type Rect = [f32; 4];

/// `LAP` (scale 0.6, authored at `(15, 10)`) and `1/3` (scale 1.0, `(15, 30)`): the first pen is
/// the authored `x` less the first bearing cut to a pixel (`14`, `15`), the line's top the authored
/// `y` less a texel at the scale cut to a pixel (`9`, `29`), each quad grown half a unit, and the
/// `3` sits one pixel left of the unkerned pen (`/3` kerns by -1). The rectified ink columns of
/// the original's `LAP` and `1/3` are 15 and 15 on every pair.
const FIRST_LAP: &[Rect] = &[
    [14.1, 8.5, 13.0, 18.4],
    [26.7, 8.5, 17.2, 18.4],
    [44.1, 8.5, 17.8, 18.4],
    [14.5, 28.5, 12.0, 30.0],
    [24.5, 28.5, 22.0, 30.0],
    [43.5, 28.5, 25.0, 30.0],
];

fn device() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::default();
    let adapter = oag_gpu::test_adapter::request(&instance)?;
    pollster::block_on(adapter.request_device(&Default::default())).ok()
}

/// The text quads of one HUD frame on the first lap.
fn quads(device: &wgpu::Device, queue: &wgpu::Queue, overlay: &mut Overlay) -> Vec<Rect> {
    let mut readout = Readout::blank();
    readout.lap = 1;
    readout.laps = 3;
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("2048 hud text"),
        size: wgpu::Extent3d {
            width: 960,
            height: 544,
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
        (0.0, 0.0, 960.0, 544.0),
    );
    queue.submit(Some(encoder.finish()));
    overlay
        .values
        .text_quads()
        .into_iter()
        .map(|(rect, _)| rect)
        .collect()
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007 and a GPU adapter"]
fn the_first_lap_draws_each_glyph_where_the_original_does() {
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("data/extracted/vita/PCSF00007");
    if !source.join("base/PSP2/data.psarc").exists() {
        assert!(
            std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
            "OAG_REQUIRE_GAME_DATA is set but {} is missing",
            source.display()
        );
        println!("skipping: {} not present", source.display());
        return;
    }
    let Some((device, queue)) = device() else {
        println!("skipping: no GPU adapter");
        return;
    };
    let loaded = oag_raceplay::load(&oag_raceplay::Options {
        source: source.display().to_string(),
        seed: Some(1),
        no_effects: true,
        ..oag_raceplay::Options::default()
    })
    .expect("loading a 2048 race");
    let mut overlay = Overlay::new(
        &device,
        &queue,
        wgpu::TextureFormat::Rgba8Unorm,
        &loaded.hud,
        oag_display::display::HudScale::Linear,
    )
    .expect("the overlay")
    .expect("a layout");
    let drawn = quads(&device, &queue, &mut overlay);
    for want in FIRST_LAP {
        assert!(
            drawn
                .iter()
                .any(|got| got.iter().zip(want).all(|(a, b)| (a - b).abs() < 0.05)),
            "no quad at {want:?}; drawn near it: {:?}",
            drawn
                .iter()
                .filter(|got| (got[0] - want[0]).abs() < 6.0 && (got[1] - want[1]).abs() < 6.0)
                .collect::<Vec<_>>()
        );
    }
}

/// `Overlay::set_text_rows_down`: `0` is the rule (the default), `1` draws every quad one pixel
/// lower (the original's other text row, `docs/formats/2048-hud.md`, "The original's text row
/// alternates 13 and 14"), and `0` again puts it back.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007 and a GPU adapter"]
fn the_phase_switch_lowers_the_text_one_row_and_is_off_by_default() {
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("data/extracted/vita/PCSF00007");
    if !source.join("base/PSP2/data.psarc").exists() {
        assert!(
            std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
            "OAG_REQUIRE_GAME_DATA is set but {} is missing",
            source.display()
        );
        println!("skipping: {} not present", source.display());
        return;
    }
    let Some((device, queue)) = device() else {
        println!("skipping: no GPU adapter");
        return;
    };
    let loaded = oag_raceplay::load(&oag_raceplay::Options {
        source: source.display().to_string(),
        seed: Some(1),
        no_effects: true,
        ..oag_raceplay::Options::default()
    })
    .expect("loading a 2048 race");
    let mut overlay = Overlay::new(
        &device,
        &queue,
        wgpu::TextureFormat::Rgba8Unorm,
        &loaded.hud,
        oag_display::display::HudScale::Linear,
    )
    .expect("the overlay")
    .expect("a layout");
    let default = quads(&device, &queue, &mut overlay);
    assert!(!default.is_empty(), "the overlay drew no text");
    overlay.set_text_rows_down(0);
    assert_eq!(
        quads(&device, &queue, &mut overlay),
        default,
        "0 is the rule"
    );
    overlay.set_text_rows_down(1);
    let lowered = quads(&device, &queue, &mut overlay);
    assert_eq!(lowered.len(), default.len());
    for (low, rule) in lowered.iter().zip(&default) {
        assert_eq!(low[0], rule[0], "x does not move");
        assert!(
            (low[1] - rule[1] - 1.0).abs() < 0.01,
            "{low:?} against {rule:?}"
        );
    }
    overlay.set_text_rows_down(0);
    assert_eq!(quads(&device, &queue, &mut overlay), default);
}
