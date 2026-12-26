use super::*;
use oag_bytes::ByteOrder;

/// Auricom's camera as it ships on Pulse PSP: one key of value `0x5080`,
/// aspect 2.0, and `camera1` at `(0.4854, 0.4779, 31.832)` looking down -z.
fn auricom_camera() -> oag_vex::camera::Camera {
    let mut payload = vec![0u8; oag_vex::camera::PAYLOAD_LEN];
    payload[0..4].copy_from_slice(&1u32.to_le_bytes());
    payload[4..8].copy_from_slice(&0x20u32.to_le_bytes());
    payload[8..12].copy_from_slice(&0x22u32.to_le_bytes());
    payload[0x1c..0x20].copy_from_slice(&2.0f32.to_le_bytes());
    payload[0x22..0x24].copy_from_slice(&0x5080u16.to_le_bytes());
    let mut to_world = oag_vex::vex::matrix::IDENTITY;
    to_world[12] = 0.485_420_2;
    to_world[13] = 0.477_935_8;
    to_world[14] = 31.832_031;
    oag_vex::camera::Camera::parse(None, &payload, to_world, ByteOrder::Little)
        .expect("a full payload")
}

/// The captured matrices of the running original: view = translation by
/// `(-0.4854, -0.4779, -31.832)`, projection x scale 1.857 and y scale 3.714.
/// The model's origin therefore lands at
/// `(1.857 * -0.4854 / 31.832, 3.714 * -0.4779 / 31.832)` in clip space after
/// the divide - which fails if the field of view is read as vertical, if the
/// aspect scales x instead of y, or if the view is not the camera's inverse.
#[test]
fn the_origin_lands_where_the_captured_matrices_put_it() {
    let matrix =
        view_projection(&auricom_camera(), 1.2, 2017.7).expect("a one-key perspective camera");
    let clip = matrix * Vec3::ZERO.extend(1.0);
    let (x, y) = (clip.x / clip.w, clip.y / clip.w);
    assert!((x - (-0.028_32)).abs() < 2e-4, "x {x}");
    assert!((y - (-0.055_76)).abs() < 2e-4, "y {y}");
    assert!((clip.w - 31.832).abs() < 1e-3, "w {}", clip.w);
}

/// A panel 34.3 wide and 17.1 tall at the origin fills the card exactly: the
/// camera was framed on it (`visible half-height = distance / (aspect * x
/// scale)`).
#[test]
fn the_frustum_at_the_model_plane_is_two_to_one() {
    let matrix = view_projection(&auricom_camera(), 1.2, 2017.7).expect("camera");
    let at = |x: f32, y: f32| {
        let clip = matrix * Vec3::new(x, y, 0.0).extend(1.0);
        (clip.x / clip.w, clip.y / clip.w)
    };
    let (right, _) = at(0.4854 + 17.14, 0.0);
    let (_, top) = at(0.0, 0.4779 + 8.57);
    assert!((right - 1.0).abs() < 0.01, "{right}");
    assert!((top - 1.0).abs() < 0.01, "{top}");
}

#[test]
fn an_orthographic_camera_gets_no_card() {
    let mut camera = auricom_camera();
    camera.fov_flags = 1;
    assert!(view_projection(&camera, 1.2, 2017.7).is_none());
}

/// A camera at the origin looking down -z with the given authored field of view
/// and aspect.
fn camera_at_origin(fov_degrees: f32, aspect: f32) -> oag_vex::camera::Camera {
    let mut payload = vec![0u8; oag_vex::camera::PAYLOAD_LEN];
    payload[0..4].copy_from_slice(&1u32.to_le_bytes());
    payload[4..8].copy_from_slice(&0x20u32.to_le_bytes());
    payload[8..12].copy_from_slice(&0x22u32.to_le_bytes());
    payload[0x1c..0x20].copy_from_slice(&aspect.to_le_bytes());
    let raw = (fov_degrees * 65535.0 / 180.0).round() as u16;
    payload[0x22..0x24].copy_from_slice(&raw.to_le_bytes());
    oag_vex::camera::Camera::parse(
        None,
        &payload,
        oag_vex::vex::matrix::IDENTITY,
        ByteOrder::Little,
    )
    .expect("a full payload")
}

/// The projection matrices of Wipeout HD's eight billboard slots, read live off
/// RPCS3 on Talon's Junction (2026-10-06, `g_BillboardSlots + 0x10 + k * 0x100 +
/// 0xb0`): `(authored fov, aspect, matrix x scale, matrix y scale)`. The fov and
/// aspect are the slot's own `.vex` camera, the scales the matrix the engine
/// built from it, so this fails if the law is not `x = 1 / tan(fov / 2)`,
/// `y = aspect * x` or the camera is read differently.
const HD_LIVE: [(f32, f32, f32, f32); 6] = [
    (14.474_709, 1.0, 7.8745, 7.8745),
    (68.877_09, 2.0, 1.4584, 2.9167),
    (58.321_81, 2.0, 1.7922, 3.5843),
    (9.676_356, 2.0, 11.8143, 23.6285),
    (18.039_825, 2.0, 6.2996, 12.5992),
    (61.727_627, 4.0, 1.6733, 6.6931),
];

#[test]
fn hd_projection_matches_the_matrices_read_live_off_rpcs3() {
    for (fov, aspect, want_x, want_y) in HD_LIVE {
        let camera = camera_at_origin(fov, aspect);
        let matrix = view_projection(&camera, 0.5, 5500.0).expect("a perspective camera");
        let (x, y) = (matrix.x_axis.x, matrix.y_axis.y);
        assert!(
            (x - want_x).abs() / want_x < 2e-3,
            "fov {fov}: x scale {x}, want {want_x}"
        );
        assert!(
            (y - want_y).abs() / want_y < 2e-3,
            "fov {fov}: y scale {y}, want {want_y}"
        );
    }
}

impl Cards {
    /// Draws every card at `seconds` and reads each target back as RGBA8, in
    /// card order, with its slot and size.
    fn read_back(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        seconds: f32,
    ) -> Vec<(u32, (u32, u32), Vec<u8>)> {
        self.draw_frame(device, queue, seconds, seconds);
        self.read_targets(device, queue)
    }

    /// One frame's card passes, the adverts at `scenery` and the gantry at `gantry` seconds.
    fn draw_frame(&self, device: &wgpu::Device, queue: &wgpu::Queue, scenery: f32, gantry: f32) {
        let mut encoder = device.create_command_encoder(&Default::default());
        self.render(queue, &mut encoder, scenery, &|_| gantry, None, false);
        queue.submit([encoder.finish()]);
    }

    /// Each target as RGBA8, in card order, with its slot and size.
    fn read_targets(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Vec<(u32, (u32, u32), Vec<u8>)> {
        let mut encoder = device.create_command_encoder(&Default::default());
        let buffers: Vec<wgpu::Buffer> = self
            .cards
            .iter()
            .map(|card| {
                let (width, height) = card.size;
                let row = width * 4;
                let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("advert readback"),
                    size: u64::from(row * height),
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                });
                encoder.copy_texture_to_buffer(
                    card.target.as_image_copy(),
                    wgpu::TexelCopyBufferInfo {
                        buffer: &buffer,
                        layout: wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(row),
                            rows_per_image: Some(height),
                        },
                    },
                    wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                );
                buffer
            })
            .collect();
        queue.submit([encoder.finish()]);
        buffers
            .iter()
            .zip(&self.cards)
            .map(|(buffer, card)| {
                buffer
                    .slice(..)
                    .map_async(wgpu::MapMode::Read, |r| r.unwrap());
                device
                    .poll(wgpu::PollType::wait_indefinitely())
                    .expect("poll");
                let bytes = buffer
                    .slice(..)
                    .get_mapped_range()
                    .expect("mapped")
                    .to_vec();
                (card.slot, card.size, bytes)
            })
            .collect()
    }
}

/// A device for a test that draws, `None` without an adapter.
fn test_gpu() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::default();
    let adapter = oag_gpu::test_adapter::request(&instance)?;
    pollster::block_on(
        adapter.request_device(&mesh_render::device_descriptor("advert test", &adapter)),
    )
    .ok()
}

fn distinct_colours(rgba: &[u8]) -> usize {
    rgba.as_chunks::<4>()
        .0
        .iter()
        .map(|p| [p[0], p[1], p[2]])
        .collect::<std::collections::BTreeSet<_>>()
        .len()
}

/// Loads `source`'s default circuit, draws its cards at two clock readings and
/// returns each card's pixels; also writes PNGs to `$OAG_ADVERT_DUMP` when set, and
/// `$OAG_ADVERT_TRACK` names another circuit.
///
/// Then draws them again at the first reading: each card's uniforms were written once,
/// on the first draw, and a card drawn without its write is the picture it drew with
/// it, byte for byte.
fn drawn_cards(
    source: &str,
    tag: &str,
    check: impl FnOnce(&wgpu::Device, &wgpu::Queue, &Cards),
) -> Option<Vec<(u32, usize)>> {
    let image = oag_testdata::image(source)?;
    let (device, queue) = test_gpu()?;
    let loaded = crate::load(&crate::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        track: std::env::var("OAG_ADVERT_TRACK").ok(),
        no_effects: true,
        ..crate::Options::default()
    })
    .expect("loading the race");
    let cards = Cards::new(
        &device,
        &queue,
        loaded.billboards.adverts,
        Anisotropy::Off,
        Default::default(),
    )
    .expect("building the cards");
    check(&device, &queue, &cards);
    let mut counts = Vec::new();
    let times: Vec<f32> = std::env::var("OAG_ADVERT_TIMES")
        .map(|v| v.split(',').filter_map(|t| t.parse().ok()).collect())
        .unwrap_or_else(|_| vec![0.0, 2.5]);
    let mut first = None;
    for &seconds in &times {
        let drawn = cards.read_back(&device, &queue, seconds);
        first.get_or_insert_with(|| drawn.clone());
        for (slot, (width, height), pixels) in drawn {
            if let Ok(dir) = std::env::var("OAG_ADVERT_DUMP") {
                let mut shown = pixels.clone();
                shown
                    .as_chunks_mut::<4>()
                    .0
                    .iter_mut()
                    .for_each(|p| p[3] = 255);
                let png = oag_texture::png::encode_rgba(width, height, &shown);
                std::fs::write(format!("{dir}/{tag}-slot{slot}-{seconds}.png"), png)
                    .expect("writing the dump");
            }
            counts.push((slot, distinct_colours(&pixels)));
        }
    }
    if let (Some(first), Some(&seconds)) = (first, times.first()) {
        let again = cards.read_back(&device, &queue, seconds);
        for (want, got) in first.iter().zip(&again) {
            assert!(
                want == got,
                "slot {}: drawn again at {seconds} s without its uniform write, it differs",
                want.0
            );
        }
        assert_eq!(
            cards.uniform_writes.get(),
            cards.cards.len(),
            "a card's uniforms are written once, not once a draw"
        );
    }
    Some(counts)
}

/// A card that drew nothing is one flat colour at every reading; an advert
/// has at least its board and its lettering. The first slots fade in, so the
/// best of the readings counts.
fn assert_every_slot_shows_a_picture(counts: &[(u32, usize)]) {
    let mut best = std::collections::BTreeMap::new();
    for &(slot, colours) in counts {
        let entry = best.entry(slot).or_insert(0);
        *entry = colours.max(*entry);
    }
    for (slot, colours) in best {
        assert!(
            colours >= 2,
            "slot {slot}: {colours} distinct colour(s) at best"
        );
    }
}

#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd and a GPU"]
fn pulse_psp_cards_draw_something_into_their_targets() {
    let Some(counts) = drawn_cards("data/images/pulse-psp-usa.chd", "psp", |_, _, _| {}) else {
        return;
    };
    println!("{counts:?}");
    assert!(!counts.is_empty(), "no card was built");
    assert_every_slot_shows_a_picture(&counts);
}

#[test]
#[ignore = "needs data/images/pulse-ps2-eu.chd and a GPU"]
fn pulse_ps2_cards_draw_something_into_their_targets() {
    let Some(counts) = drawn_cards("data/images/pulse-ps2-eu.chd", "ps2", |_, _, _| {}) else {
        return;
    };
    println!("{counts:?}");
    assert!(!counts.is_empty(), "no card was built");
    assert_every_slot_shows_a_picture(&counts);
}

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso and a GPU"]
fn hd_cards_draw_something_into_their_targets() {
    let Some(counts) = drawn_cards(
        "data/images/hdfury-ps3-eu-dec.iso",
        "hd",
        check_the_fx350_logo_fades_out,
    ) else {
        return;
    };
    println!("{counts:?}");
    assert!(!counts.is_empty(), "no card was built");
    assert_every_slot_shows_a_picture(&counts);
}

/// HD's FX-350 card (slot 7) fades its logo layer out by its curve's `Constant1` channel
/// (`docs/rendering/start-gantry.md`, "The FX-350 card's logo fades out"): whole at 3.0 s
/// of the 4.5 s loop, faint at 3.6 s, gone at 4.0 s, where the card is the plain board it
/// is at 0.0 s, before the logo flies in.
fn check_the_fx350_logo_fades_out(device: &wgpu::Device, queue: &wgpu::Queue, cards: &Cards) {
    let slot7 = |seconds: f32| {
        cards
            .read_back(device, queue, seconds)
            .into_iter()
            .find(|&(slot, ..)| slot == 7)
            .expect("HD draws slot 7's card")
            .2
    };
    let plain = slot7(0.0);
    // The summed red, green and blue distance from the plain board.
    let from_plain = |seconds: f32| -> u64 {
        slot7(seconds)
            .as_chunks::<4>()
            .0
            .iter()
            .zip(plain.as_chunks::<4>().0)
            .map(|(a, b)| (0..3).map(|i| u64::from(a[i].abs_diff(b[i]))).sum::<u64>())
            .sum()
    };
    let (whole, faint, gone) = (from_plain(3.0), from_plain(3.6), from_plain(4.0));
    assert!(whole > 100_000, "no logo to fade: {whole} at 3.0 s");
    assert!(
        faint > 0 && faint * 2 < whole,
        "the logo is not faint at 3.6 s: {faint} against {whole} at 3.0 s"
    );
    assert_eq!(gone, 0, "the logo is still on the board at 4.0 s");
}

/// The served placeholder vertices of `source`'s default circuit, as `(slot, v)`.
fn served_v(source: &str) -> Option<Vec<(u32, f32)>> {
    let image = oag_testdata::image(source)?;
    let loaded = crate::load(&crate::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        no_effects: true,
        ..crate::Options::default()
    })
    .expect("loading the race");
    let model = &loaded.track_model;
    let slots = oag_mesh::gantry::placeholder_texture_slots(model);
    let served: Vec<u32> = loaded.billboards.adverts.iter().map(|c| c.slot).collect();
    let mut out = Vec::new();
    for draw in [
        &model.draws,
        &model.alpha_tested_draws,
        &model.transparent_draws,
    ]
    .into_iter()
    .flatten()
    {
        let Some(texture) = draw.texture else {
            continue;
        };
        let Some(&(_, slot)) = slots.iter().find(|&&(s, _)| s == texture) else {
            continue;
        };
        if !served.contains(&slot) {
            continue;
        }
        for i in draw.range.clone() {
            out.push((
                slot,
                model.vertices[model.indices[i as usize] as usize].texcoord[1],
            ));
        }
    }
    Some(out)
}

/// Pulse's draws that sample a card carry V negated, as the original's do
/// (`TEXSCALE (1, -1)` in the PPSSPP dump). The authored V of Talon's Junction's
/// slot 2 and slot 7 quads is 0 to 0.5 and 1.5 to 2.0, never negative, so a
/// positive V here means the flip was dropped.
#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd"]
fn pulse_psp_samples_its_cards_with_v_negated() {
    let Some(v) = served_v("data/images/pulse-psp-usa.chd") else {
        return;
    };
    let slot7: Vec<f32> = v.iter().filter(|(s, _)| *s == 7).map(|&(_, v)| v).collect();
    assert!(!slot7.is_empty(), "no served slot 7 vertices");
    assert!(slot7.iter().all(|&v| v <= 0.0), "slot 7 kept a positive V");
    assert!(
        slot7.iter().any(|&v| v <= -1.0),
        "slot 7's V is not the authored 1.5 to 2.0 negated"
    );
    assert!(
        v.iter().filter(|(s, _)| *s == 2).all(|&(_, v)| v <= 0.0),
        "slot 2 kept a positive V"
    );
}

/// HD's quads author V running down, so its served draws keep the authored V:
/// slot 2's run from about 0.1 to 0.9.
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn hd_keeps_the_authored_v_on_its_cards() {
    let Some(v) = served_v("data/images/hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let slot2: Vec<f32> = v.iter().filter(|(s, _)| *s == 2).map(|&(_, v)| v).collect();
    assert!(!slot2.is_empty(), "no served slot 2 vertices");
    assert!(
        slot2.iter().all(|&v| (0.0..=1.0).contains(&v)),
        "HD slot 2 V moved"
    );
}

/// HD's cards on Talon's Junction: slots 2, 3, 5 and 7 have a quad on this circuit and
/// each is drawn into the 512 x 256 target the engine builds, not Pulse's 128 x 128.
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn hd_builds_a_512_by_256_card_for_each_slot_with_a_quad() {
    let Some(image) = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let loaded = crate::load(&crate::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        no_effects: true,
        ..crate::Options::default()
    })
    .expect("loading the race");
    let slots: Vec<u32> = loaded.billboards.adverts.iter().map(|c| c.slot).collect();
    assert_eq!(slots, [2, 3, 5, 7, 8], "the slots with a quad and a model");
    assert!(
        loaded
            .billboards
            .adverts
            .iter()
            .all(|c| c.size == (512, 256)),
        "an HD card is not 512 x 256"
    );
}

/// What `graphics.advert_cards` changes on HD's five cards (four adverts and the gantry), over
/// ten frames of a stopped gantry clock: how many passes are encoded and how large the adverts'
/// targets are. The gantry is slot 8 and is never reduced.
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso and a GPU"]
fn the_advert_setting_reduces_the_adverts_and_never_the_gantry() {
    use oag_display::display::AdvertCards;
    let Some(image) = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let Some((device, queue)) = test_gpu() else {
        return;
    };
    let passes = |quality| {
        let loaded = crate::load(&crate::Options {
            source: image.display().to_string(),
            class: "VENOM".to_string(),
            no_effects: true,
            ..crate::Options::default()
        })
        .expect("loading the race");
        let cards = Cards::new(
            &device,
            &queue,
            loaded.billboards.adverts,
            Anisotropy::Off,
            quality,
        )
        .expect("building the cards");
        for frame in 0..10 {
            cards.draw_frame(&device, &queue, frame as f32 / 60.0, 0.0);
        }
        let sizes: Vec<(u32, (u32, u32))> = cards
            .cards
            .iter()
            .map(|card| (card.slot, card.size))
            .collect();
        (cards.encoded(), sizes)
    };
    let (on, on_sizes) = passes(AdvertCards::On);
    assert_eq!(on, 50, "five cards, ten frames");
    let (half_rate, rate_sizes) = passes(AdvertCards::HalfRate);
    assert_eq!(rate_sizes, on_sizes);
    // Each advert draws on its first frame, then on its own parity: the odd-indexed ones draw
    // frames 0, 1, 3, 5, 7 and 9.
    assert_eq!(
        half_rate,
        10 + 5 + 6 + 5 + 6,
        "the gantry every frame, each advert every other"
    );
    let (half_res, res_sizes) = passes(AdvertCards::HalfRes);
    assert_eq!(half_res, 50);
    for (slot, size) in res_sizes {
        assert_eq!(
            size,
            if slot == 8 { (512, 256) } else { (256, 128) },
            "slot {slot}"
        );
    }
    let (off, off_sizes) = passes(AdvertCards::Off);
    assert_eq!(off_sizes, on_sizes);
    assert_eq!(
        off,
        1 + 4,
        "the gantry's clock stands still, so once; each advert once"
    );
}

/// Every HD card pass the original draws is unlit `TEX * 1` (RPCS3, 2026-10-18): slots 2, 3, 5,
/// 7 and 8 take no vertex through the stand-in rig.
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn hd_draws_every_card_unlit() {
    let Some(image) = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let loaded = crate::load(&crate::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        no_effects: true,
        ..crate::Options::default()
    })
    .expect("loading the race");
    assert!(loaded.billboards.adverts.len() >= 5, "slots 2, 3, 5, 7, 8");
    for card in &loaded.billboards.adverts {
        assert!(
            card.model.vertices.iter().all(|v| v.lit == 0.0),
            "slot {} takes the stand-in rig",
            card.slot
        );
    }
}

/// Pulse's advert passes are unlit too (PPSSPP software GE dumps, 2026-10-18, `01_Track` and
/// `16_Track`): every prim of every run into the shared 128 x 128 target has `LIGHTINGENABLE` 0,
/// the adverts' runs included (slot 7 of `16` at the home straight; four of `01`'s near its grid).
#[test]
fn pulse_declares_its_adverts_unlit() {
    let pulse = oag_pulse::TITLE
        .adverts
        .expect("Pulse measured its advert pass");
    assert!(pulse.adverts_unlit && pulse.card_unlit);
}

#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd"]
fn pulse_draws_every_card_unlit() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-usa.chd") else {
        return;
    };
    let loaded = crate::load(&crate::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        no_effects: true,
        ..crate::Options::default()
    })
    .expect("loading the race");
    assert!(loaded.billboards.adverts.len() > 1, "adverts beside slot 8");
    for card in &loaded.billboards.adverts {
        assert!(
            card.model.vertices.iter().all(|v| v.lit == 0.0),
            "slot {} takes the stand-in rig",
            card.slot
        );
    }
}

/// Pulse's cards stay 128 x 128 next to HD's.
#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd"]
fn pulse_psp_cards_stay_128_square() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-usa.chd") else {
        return;
    };
    let loaded = crate::load(&crate::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        no_effects: true,
        ..crate::Options::default()
    })
    .expect("loading the race");
    assert!(!loaded.billboards.adverts.is_empty());
    assert!(
        loaded
            .billboards
            .adverts
            .iter()
            .all(|c| c.size == (128, 128))
    );
}

#[test]
fn hd_and_pulse_draw_their_gantry_as_a_card() {
    let hd = oag_hd::TITLE.adverts.expect("HD measured its advert pass");
    let pulse = oag_pulse::TITLE
        .adverts
        .expect("Pulse measured its advert pass");
    assert!(
        hd.gantry_card,
        "RPCS3 2026-10-08: slot 8 is a 512x256 card on HD"
    );
    assert!(
        pulse.gantry_card,
        "PPSSPP 2026-10-06/18: slot 8 is a 128x128 card on Pulse, the board opaque"
    );
}

/// HD's cards are 5-6-5 targets in linear light and Pulse's are 5-6-5 in gamma.
#[test]
fn hd_and_pulse_declare_their_cards_565_each_its_own_way() {
    let hd = oag_hd::TITLE.adverts.expect("HD measured its advert pass");
    let pulse = oag_pulse::TITLE
        .adverts
        .expect("Pulse measured its advert pass");
    assert_eq!(
        hd.card_store,
        oag_title::adverts::CardStore::R5G6B5Linear,
        "RPCS3 2026-10-26: the card reads R5G6B5 in linear light"
    );
    assert_eq!(
        pulse.card_store,
        oag_title::adverts::CardStore::R5G6B5Gamma,
        "PPSSPP GE dump: the card target is FRAMEBUFPIXFORMAT 0, dither matrix zero"
    );
}

/// The piecewise sRGB decode of one channel: the curve the card is stored with and HD's
/// track quad decodes it with (`docs/rendering/hd-track-tone.md`, "The texture unit's decode
/// is the sRGB curve").
fn srgb_decode(v: f32) -> f32 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// The share of pixels of `rgba` (gamma 8-bit, as the card holds them) whose decoded linear
/// colour sits on a 5-6-5 level in all three channels, within the 8-bit encode's own error.
fn on_the_565_grid(rgba: &[u8]) -> f32 {
    let levels = [31.0_f32, 63.0, 31.0];
    let pixels = rgba.as_chunks::<4>().0;
    let on_grid = pixels
        .iter()
        .filter(|p| {
            (0..3).all(|c| {
                let level = srgb_decode(f32::from(p[c]) / 255.0) * levels[c];
                (level - level.round()).abs() <= 0.06
            })
        })
        .count();
    on_grid as f32 / pixels.len() as f32
}

/// HD's slot 8 card holds linear light rounded to 31, 63 and 31 levels: a GDB read of the live
/// target (`0x02ae0000`, RPCS3, 2026-10-26, Chenghou Project) is the panel texture decoded and
/// rounded to the nearest level, 89 % of its red, 86 % of its green and 90 % of its blue texels
/// equal to that rounding of ours. A card that kept the 8-bit gamma texel puts few pixels on the
/// grid in all three channels at once; dropping the title's `card_store` fails this.
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso and a GPU"]
fn hd_gantry_card_holds_565_levels_of_linear_light() {
    let Some(image) = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let Some((device, queue)) = test_gpu() else {
        return;
    };
    let loaded = crate::load(&crate::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        no_effects: true,
        ..crate::Options::default()
    })
    .expect("loading the race");
    let cards = Cards::new(
        &device,
        &queue,
        loaded.billboards.adverts,
        Anisotropy::Off,
        Default::default(),
    )
    .expect("building the cards");
    let (_, _, pixels) = cards
        .read_back(&device, &queue, 4.5)
        .into_iter()
        .find(|(slot, _, _)| *slot == 8)
        .expect("slot 8 is a card");
    let share = on_the_565_grid(&pixels);
    assert!(
        share > 0.8,
        "only {share:.2} of the gantry card sits on the 5-6-5 grid"
    );
    // The decode curve: the live card's red averages 0.267 levels over the panel (card rows 20
    // to 236, columns 5 to 70); the sRGB curve gives 0.29 here and the 2.2 power 0.14.
    let (mut sum, mut count) = (0.0_f32, 0.0_f32);
    for y in 20..236 {
        for x in 5..70 {
            let red = f32::from(pixels[(y * 512 + x) * 4]) / 255.0;
            sum += (srgb_decode(red) * 31.0).round();
            count += 1.0;
        }
    }
    let red_level = sum / count;
    assert!(
        (0.22..0.36).contains(&red_level),
        "the panel's red averages {red_level:.3} levels, the live card's is 0.267"
    );
}

/// A Pulse race loaded from `source`, for the gantry card tests below.
fn pulse_race(source: &str) -> Option<crate::Loaded> {
    let image = oag_testdata::image(source)?;
    Some(
        crate::load(&crate::Options {
            source: image.display().to_string(),
            class: "VENOM".to_string(),
            no_effects: true,
            ..crate::Options::default()
        })
        .expect("loading the race"),
    )
}

fn assert_slot_8_is_a_pulse_card(loaded: &crate::Loaded) {
    assert!(loaded.billboards.gantry.is_none(), "no placed gantry model");
    let card = loaded
        .billboards
        .adverts
        .iter()
        .find(|card| card.slot == 8)
        .expect("slot 8 is a card");
    assert!(card.timeline.is_some(), "the gantry card carries its clock");
    assert_eq!(card.size, (128, 128));
    assert!(
        loaded.billboards.adverts.iter().all(|card| card.wrap),
        "Pulse's quads author UVs past 1 and negate V, so every card wraps"
    );
}

#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd"]
fn pulse_psp_loads_slot_8_as_a_clocked_card() {
    if let Some(loaded) = pulse_race("data/images/pulse-psp-usa.chd") {
        assert_slot_8_is_a_pulse_card(&loaded);
        assert_eq!(
            pre_lap_from(&loaded),
            crate::gantry::PULSE_PRE_LAP_WINDOW.from
        );
    }
}

#[test]
#[ignore = "needs data/images/pulse-ps2-eu.chd"]
fn pulse_ps2_loads_slot_8_as_a_clocked_card() {
    if let Some(loaded) = pulse_race("data/images/pulse-ps2-eu.chd") {
        assert_slot_8_is_a_pulse_card(&loaded);
        // PS2's first window starts later than PSP's 3.2 s; its executable's
        // reset value is 0x405aaab9 (`docs/rendering/start-gantry.md`, "PS2's lap-0 window").
        assert_eq!(pre_lap_from(&loaded), f32::from_bits(0x405a_aab9));
    }
}

fn pre_lap_from(loaded: &crate::Loaded) -> f32 {
    let card = loaded.billboards.adverts.iter().find(|card| card.slot == 8);
    let clock = card
        .and_then(|card| card.timeline.as_ref())
        .expect("a clocked card")
        .clock();
    clock
        .window
        .expect("Pulse holds a window before the first line")
        .from
}

/// What Pulse's gantry card holds across its countdown, drawn on the GPU: the
/// digit board is a red panel with a white `3` at 1.0 s, and a green panel with a white
/// `GO` at 4.5 s. A card that draws only its backdrop, or nothing, has no white pixel.
fn gantry_card_at(source: &str, seconds: &[f32]) -> Option<Vec<Vec<u8>>> {
    let loaded = pulse_race(source)?;
    let (device, queue) = test_gpu()?;
    let cards: Vec<_> = loaded
        .billboards
        .adverts
        .into_iter()
        .filter(|card| card.slot == 8)
        .collect();
    let cards = Cards::new(&device, &queue, cards, Anisotropy::Off, Default::default())
        .expect("building the card");
    Some(
        seconds
            .iter()
            .map(|&at| {
                cards
                    .read_back(&device, &queue, at)
                    .into_iter()
                    .next()
                    .expect("one card")
                    .2
            })
            .collect(),
    )
}

fn count(rgba: &[u8], is: impl Fn([u8; 3]) -> bool) -> usize {
    rgba.as_chunks::<4>()
        .0
        .iter()
        .filter(|p| is([p[0], p[1], p[2]]))
        .count()
}

fn assert_the_gantry_card_counts_down(source: &str) {
    // `GO` strobes (the asset's own alternating column), so it is asked for over the
    // span it owns, up to the digit panel's exit at 5.85 s, rather than at one instant.
    let go_span: Vec<f32> = (0..19).map(|step| 3.7 + step as f32 * 0.1).collect();
    let mut at = vec![1.0];
    at.extend(&go_span);
    let Some(frames) = gantry_card_at(source, &at) else {
        return;
    };
    let white = |p: [u8; 3]| p.iter().all(|&c| c > 235);
    let green = |p: [u8; 3]| p[1] > 60 && p[0] < 30 && p[2] < 30;
    assert!(count(&frames[0], white) > 500, "the `3` is lit at 1.0 s");
    assert!(count(&frames[0], green) == 0, "the board is red before GO");
    assert!(
        frames[1..].iter().all(|f| count(f, green) > 5_000),
        "the board is green for the whole of GO's span"
    );
    assert!(
        frames[1..].iter().any(|f| count(f, white) > 500),
        "`GO` is lit somewhere in its span"
    );
}

#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd and a GPU"]
fn pulse_psp_gantry_card_counts_down() {
    assert_the_gantry_card_counts_down("data/images/pulse-psp-usa.chd");
}

#[test]
#[ignore = "needs data/images/pulse-ps2-eu.chd and a GPU"]
fn pulse_ps2_gantry_card_counts_down() {
    assert_the_gantry_card_counts_down("data/images/pulse-ps2-eu.chd");
}

/// Whether a gamma 8-bit value is one a 5-bit (`bits` 5) or 6-bit (`bits` 6) PSP colour channel
/// reads back as: the kept high bits with themselves replicated into the low ones.
fn is_a_16_bit_level(value: u8, bits: u32) -> bool {
    let shift = 8 - bits;
    (value >> shift << shift) | (value >> bits) == value
}

/// Pulse's gantry card target is 5-6-5 and the GE truncates to it: a PPSSPP GE dump of the grid
/// has every prim into the 128 x 128 target at `0x154000` with `FRAMEBUFPIXFORMAT` 0 and a zero
/// dither matrix, and the original's green `GO` panel reads blue 8 on the quad where a full
/// 8-bit card holds 11 to 12. Blue is checked, not green: the panel is drawn through the blend
/// pipeline here, so its texel alpha scales the stored level, where the original's panel
/// prims have blending off. Dropping the title's `card_store` puts the panel's blue off the grid.
#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd and a GPU"]
fn pulse_gantry_card_holds_truncated_565_levels() {
    let Some(frames) = gantry_card_at("data/images/pulse-psp-usa.chd", &[4.5]) else {
        return;
    };
    let mut seen = std::collections::BTreeMap::new();
    for p in frames[0].as_chunks::<4>().0 {
        *seen.entry([p[0], p[1], p[2]]).or_insert(0_u32) += 1;
    }
    let (panel, _) = seen
        .iter()
        .max_by_key(|(_, n)| **n)
        .expect("the card has pixels");
    assert!(
        is_a_16_bit_level(panel[0], 5) && is_a_16_bit_level(panel[2], 5),
        "the green panel's red and blue are {} and {}, not 5-bit levels",
        panel[0],
        panel[2]
    );
    assert!(
        (5..=10).contains(&panel[2]),
        "the panel's blue is {}, the original's quad reads 8",
        panel[2]
    );
}

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn hd_loads_slot_8_as_a_clocked_card_and_not_as_a_placed_model() {
    let Some(image) = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let loaded = crate::load(&crate::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        no_effects: true,
        ..crate::Options::default()
    })
    .expect("loading the race");
    assert!(loaded.billboards.gantry.is_none(), "no placed gantry model");
    let card = loaded
        .billboards
        .adverts
        .iter()
        .find(|card| card.slot == 8)
        .expect("slot 8 is a card");
    assert!(card.timeline.is_some(), "the gantry card carries its clock");
    assert_eq!(card.size, (512, 256));
}

/// A Zone race on HD's own circuit, loaded for the tests below.
fn hd_zone_race() -> Option<crate::Loaded> {
    let image = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso")?;
    Some(
        crate::load(&crate::Options {
            source: image.display().to_string(),
            class: "VENOM".to_string(),
            track: Some("/data/environments/01_vineta_k/track.vex".to_string()),
            mode: oag_race::Mode::Zone,
            no_effects: true,
            ..crate::Options::default()
        })
        .expect("loading the Zone race"),
    )
}

/// The mode picks the board (`GetMode()` 6, measured on RPCS3): a Zone race's
/// slot 8 is the 8,368-byte `321Go_Zone.vex` the game loads last, not
/// `3 2 1 GO`, and its clock starts on entering the 3.0 s countdown, 180 ticks before the
/// release, and from the release the race manager's windows hold it
/// (`docs/ghidra/functions/ps3-hdfury-eu/gantry-clock.md`, "What zeroes it in the countdown"
/// and "The mode boards after the release").
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn hd_zone_race_shows_the_zone_board_on_slot_8_and_starts_it_with_the_countdown() {
    let Some(loaded) = hd_zone_race() else {
        return;
    };
    let card = loaded
        .billboards
        .adverts
        .iter()
        .find(|card| card.slot == 8)
        .expect("slot 8 is a card");
    let labels: Vec<String> = card
        .model
        .textures
        .iter()
        .flatten()
        .map(|texture| texture.label.clone())
        .collect();
    assert!(
        labels.iter().any(|l| l.ends_with("black_fadeout.gtf")),
        "the Zone file's own textures, not the countdown's: {labels:?}"
    );
    assert!(
        !labels.iter().any(|l| l.ends_with("321_go_64.gtf")),
        "{labels:?}"
    );
    let clock = card.timeline.as_ref().expect("a clocked card").clock();
    assert_eq!(clock.start_tick, oag_race::COUNTDOWN_TICKS + 1 - 180);
    // The countdown runs free to 3.0 s; the release jumps it to the pre-lap window's 3.83 s,
    // which loops every 86 ticks. After a crossing a Zone race, with no lap count, is held in
    // the between-laps window.
    let release = oag_race::COUNTDOWN_TICKS + 1;
    assert!((clock.seconds(release - 1) - 179.0 / 60.0).abs() < 1e-3);
    assert_eq!(clock.window, Some(crate::gantry::HD_PRE_LAP_WINDOW));
    assert!((clock.seconds(release) - 3.83).abs() < 1e-3);
    assert!((clock.seconds(release + 86) - 3.83).abs() < 1e-3);
    assert_eq!(clock.laps, Some(crate::gantry::HD_LAP_WINDOWS));
    assert!(
        loaded
            .report
            .iter()
            .any(|line| line.contains("Zone grade is switched off")),
        "the exemption says so in the loader report"
    );
}

/// A Zone Battle race shows the Zone Battle board on slot 8, keeps its time on the countdown
/// and the race manager's windows, and keeps the Zone grade off its quad
/// (`docs/rendering/start-gantry.md`, "Wipeout HD: the Zone Battle board").
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn hd_zone_battle_race_shows_its_own_board_on_slot_8() {
    let Some(source) = oag_testdata::exact("data/images/hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let loaded = crate::load(&crate::Options {
        source: source.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::ZoneBattle,
        no_effects: true,
        ..crate::Options::default()
    })
    .expect("loading the race");
    assert!(
        loaded
            .report
            .iter()
            .any(|line| line.contains("321Go_HD_Zone_Battle.vex is this title's ZoneBattle board")),
        "{:#?}",
        loaded.report
    );
    let card = loaded
        .billboards
        .adverts
        .iter()
        .find(|card| card.slot == 8)
        .expect("slot 8 is a card");
    let clock = card.timeline.as_ref().expect("a clocked card").clock();
    assert_eq!(clock.start_tick, oag_race::COUNTDOWN_TICKS + 1 - 180);
    assert_eq!(clock.window, Some(crate::gantry::HD_PRE_LAP_WINDOW));
    assert!(
        loaded
            .report
            .iter()
            .any(|line| line.contains("Zone grade is switched off")),
        "the exemption says so in the loader report"
    );
}

/// The same board under `graphics.advert_cards=off` is drawn once.
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso and a GPU"]
fn hd_zone_battle_board_under_off_redraws_once() {
    let zone_battle = oag_race::Mode::ZoneBattle;
    check_gantry_states("data/images/hdfury-ps3-eu-dec.iso", None, zone_battle, 1);
}

#[test]
#[ignore = "needs data/extracted/ps4 and a GPU"]
fn omega_zone_battle_board_under_off_redraws_once() {
    let zone_battle = oag_race::Mode::ZoneBattle;
    check_gantry_states("data/extracted/ps4", None, zone_battle, 1);
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007 and a GPU"]
fn vita_2048_zone_battle_board_under_off_redraws_once() {
    let zone_battle = oag_race::Mode::ZoneBattle;
    check_gantry_states("data/extracted/vita/PCSF00007", None, zone_battle, 1);
}

/// A Zone race keeps the circuit's slot 1-7 quads and shows the stage's shared target on
/// them (`zone_equaliser`), where it stripped them before.
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn hd_zone_race_keeps_slots_1_to_7_for_the_stage_target() {
    let Some(loaded) = hd_zone_race() else {
        return;
    };
    let slots = &loaded.billboards.zone_equaliser;
    assert!(!slots.is_empty() && !slots.contains(&8), "{slots:?}");
    let kept = oag_mesh::gantry::placeholder_texture_slots(&loaded.track_model);
    assert!(
        slots
            .iter()
            .all(|slot| kept.iter().any(|&(_, num)| num == *slot)),
        "the quads of {slots:?} are still in the model: {kept:?}"
    );
    assert!(
        loaded
            .report
            .iter()
            .any(|line| line.contains("show the stage's shared 512x512 equaliser target"))
    );
    assert!(
        loaded.billboards.zone_equaliser_bars,
        "HD's target draws the bars"
    );
}

/// Every other mode keeps the countdown board.
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn hd_single_race_keeps_the_countdown_board() {
    let Some(image) = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let loaded = crate::load(&crate::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::SingleRace,
        no_effects: true,
        ..crate::Options::default()
    })
    .expect("loading the race");
    let card = loaded
        .billboards
        .adverts
        .iter()
        .find(|card| card.slot == 8)
        .expect("slot 8 is a card");
    assert!(
        card.model
            .textures
            .iter()
            .flatten()
            .any(|t| t.label.ends_with("321_go_64.gtf")),
        "the countdown's own digits"
    );
}

/// The Zone board's card draws something: a dark panel and the light pieces
/// converging on the loop (more than the panel's one colour), at a mid-assembly
/// reading, and not the same picture as the first tick of the clock.
#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso and a GPU"]
fn the_zone_board_card_is_assembling_mid_clock() {
    let Some(loaded) = hd_zone_race() else {
        return;
    };
    let Some((device, queue)) = test_gpu() else {
        return;
    };
    let cards: Vec<_> = loaded
        .billboards
        .adverts
        .into_iter()
        .filter(|card| card.slot == 8)
        .collect();
    let cards = Cards::new(&device, &queue, cards, Anisotropy::Off, Default::default())
        .expect("building the card");
    let at = |seconds: f32| {
        let (_, _, pixels) = cards
            .read_back(&device, &queue, seconds)
            .into_iter()
            .next()
            .expect("one card");
        pixels
    };
    let (start, mid) = (at(0.0), at(2.0));
    assert!(distinct_colours(&mid) >= 3, "a panel and its pieces");
    assert_ne!(start, mid, "the board moves over its assembly");
}

/// The ticks the player crosses the line on, and the race's last tick, of a three-lap race:
/// lap 1 from the first, the lap before the last from the second, the last from the third.
const CROSSINGS: [u64; 3] = [900, 1500, 2100];
const RACE_END: u64 = 2500;

/// The gantry's clock over that race: the card's own clock and the race manager's windows,
/// as `gantry::race_clock` reads them off a race.
fn race_seconds(
    timeline: &crate::gantry::CardTimeline,
    tracker: &mut crate::gantry::BoardTracker,
    tick: u64,
) -> f32 {
    let clock = timeline.clock();
    if clock.laps.is_none() {
        return clock.seconds(tick);
    }
    let lap = CROSSINGS.iter().filter(|&&at| at <= tick).count() as u32;
    let window = crate::gantry::BoardWindow::select(lap, 3, false);
    let crossed = lap.checked_sub(1).map(|at| CROSSINGS[at as usize]);
    let entry = tracker.observe(tick, window, crossed);
    clock.seconds_in(tick, entry)
}

/// Runs a race past the gantry of `source` under `off`, where it is redrawn `states` times, once
/// for each state in order, each picture being the board at that state's held frame and differing
/// from the others; then under the other values, where it is redrawn every tick.
fn check_gantry_states(source: &str, track: Option<&str>, mode: oag_race::Mode, states: usize) {
    use oag_display::display::AdvertCards;
    let Some(source) = oag_testdata::exact(source) else {
        return;
    };
    let Some((device, queue)) = test_gpu() else {
        return;
    };
    let loaded = crate::load(&crate::Options {
        source: source.display().to_string(),
        class: "VENOM".to_string(),
        track: track.map(str::to_string),
        mode,
        no_effects: true,
        ..crate::Options::default()
    })
    .expect("loading the race");
    let mut cards = loaded.billboards.adverts;
    cards.retain(|card| card.timeline.is_some());
    assert_eq!(cards.len(), 1, "one gantry card");
    // One card for every value: the setting is read on each draw, and the gantry is full size.
    let mut cards = Cards::new(&device, &queue, cards, Anisotropy::Off, AdvertCards::Off)
        .expect("building the card");
    let draw = |cards: &Cards, seconds| cards.draw_frame(&device, &queue, 0.0, seconds);

    let mut tracker = crate::gantry::BoardTracker::default();
    let mut seen: Vec<(u64, usize, Vec<u8>)> = Vec::new();
    for tick in 0..RACE_END {
        let timeline = cards.cards[0]
            .timeline
            .as_ref()
            .expect("the gantry's timeline");
        let seconds = race_seconds(timeline, &mut tracker, tick);
        let before = cards.encoded();
        draw(&cards, seconds);
        if cards.encoded() == before {
            continue;
        }
        let timeline = cards.cards[0]
            .timeline
            .as_ref()
            .expect("the gantry's timeline");
        let state = timeline.drawn_state().expect("a listed board");
        seen.push((tick, state, cards.read_targets(&device, &queue).remove(0).2));
    }
    let order: Vec<usize> = seen.iter().map(|&(_, state, _)| state).collect();
    let ticks: Vec<u64> = seen.iter().map(|&(tick, ..)| tick).collect();
    println!("states {order:?} on ticks {ticks:?}");
    assert_eq!(
        order,
        (0..states).collect::<Vec<_>>(),
        "one redraw a state, in order"
    );
    if let Ok(dir) = std::env::var("OAG_ADVERT_DUMP") {
        let (width, height) = cards.cards[0].size;
        let name = source.file_name().map(|n| n.to_string_lossy().into_owned());
        let tag = format!("{}-{}", name.unwrap_or_default(), mode.name());
        let circuit = track.map_or("default", |t| t.rsplit('\\').nth(1).unwrap_or("track"));
        for (tick, state, pixels) in &seen {
            let mut shown = pixels.clone();
            shown
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .for_each(|p| p[3] = 255);
            let png = oag_texture::png::encode_rgba(width, height, &shown);
            std::fs::write(
                format!("{dir}/off-{tag}-{circuit}-{state}-t{tick}.png"),
                png,
            )
            .expect("writing the dump");
        }
    }
    let table = cards.cards[0]
        .timeline
        .as_ref()
        .expect("the gantry's timeline")
        .states();
    let full = cards.cards[0].size;
    cards.quality = AdvertCards::On;
    for (at, (_, state, pixels)) in seen.iter().enumerate() {
        draw(&cards, table[*state].hold);
        let want = cards.read_targets(&device, &queue).remove(0).2;
        assert!(
            *pixels == want,
            "state {state}: the target is not the board at its held frame"
        );
        assert!(
            seen[at + 1..].iter().all(|(_, _, other)| other != pixels),
            "state {state} shows the same picture as a later one"
        );
    }

    for quality in [AdvertCards::On, AdvertCards::HalfRate, AdvertCards::HalfRes] {
        cards.quality = quality;
        let mut tracker = crate::gantry::BoardTracker::default();
        let span = 250..310;
        let before = cards.encoded();
        for tick in span.clone() {
            let timeline = cards.cards[0].timeline.as_ref().expect("a timeline");
            let seconds = race_seconds(timeline, &mut tracker, tick);
            draw(&cards, seconds);
        }
        assert_eq!(
            (cards.encoded() - before) as u64,
            span.end - span.start,
            "{quality}: redrawn every tick"
        );
    }
    assert_eq!(cards.cards[0].size, full);
}

#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd and a GPU"]
fn pulse_psp_gantry_under_off_redraws_once_a_state() {
    let time_trial = oag_race::Mode::TimeTrial;
    check_gantry_states("data/images/pulse-psp-usa.chd", None, time_trial, 8);
}

#[test]
#[ignore = "needs data/images/pulse-ps2-eu.chd and a GPU"]
fn pulse_ps2_gantry_under_off_redraws_once_a_state() {
    let time_trial = oag_race::Mode::TimeTrial;
    check_gantry_states("data/images/pulse-ps2-eu.chd", None, time_trial, 8);
}

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso and a GPU"]
fn hd_gantry_under_off_redraws_once_a_state() {
    let time_trial = oag_race::Mode::TimeTrial;
    check_gantry_states("data/images/hdfury-ps3-eu-dec.iso", None, time_trial, 8);
}

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso and a GPU"]
fn hd_zone_board_under_off_redraws_once() {
    let zone = oag_race::Mode::Zone;
    check_gantry_states("data/images/hdfury-ps3-eu-dec.iso", None, zone, 1);
}

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso and a GPU"]
fn hd_detonator_board_under_off_redraws_once() {
    let detonator = oag_race::Mode::Detonator;
    check_gantry_states("data/images/hdfury-ps3-eu-dec.iso", None, detonator, 1);
}

/// 2048's own circuits' board counts down by node motion, then plays HD's lap windows.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007 and a GPU"]
fn native_2048_gantry_under_off_redraws_once_a_state() {
    let time_trial = oag_race::Mode::TimeTrial;
    check_gantry_states("data/extracted/vita/PCSF00007", None, time_trial, 8);
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007 and a GPU"]
fn hd_circuit_on_2048_gantry_under_off_redraws_once_a_state() {
    check_gantry_states(
        "data/extracted/vita/PCSF00007",
        Some(r"Data\art\published\DLC1\environments\Vineta_K\track.vex"),
        oag_race::Mode::TimeTrial,
        8,
    );
}

#[test]
#[ignore = "needs data/extracted/ps4 and a GPU"]
fn omega_gantry_under_off_redraws_once_a_state() {
    let time_trial = oag_race::Mode::TimeTrial;
    check_gantry_states("data/extracted/ps4", None, time_trial, 8);
}

/// Omega's own 2048 circuits keep 2048's board.
#[test]
#[ignore = "needs data/extracted/ps4 and a GPU"]
fn native_omega_gantry_under_off_redraws_once_a_state() {
    let time_trial = oag_race::Mode::TimeTrial;
    check_gantry_states(
        "data/extracted/ps4",
        Some(r"Data\Environments2048\Altima\track.vex"),
        time_trial,
        8,
    );
}

/// 2048's node-driven start board on Queens Mall, drawn at `seconds` of its timeline.
fn native_2048_card_at(seconds: &[f32]) -> Option<Vec<Vec<u8>>> {
    let image = oag_testdata::image("data/extracted/vita/PCSF00007")?;
    let loaded = crate::load(&crate::Options {
        source: image.display().to_string(),
        track: Some(r"Data\art\published\environments\mall\track.vex".to_string()),
        no_effects: true,
        ..crate::Options::default()
    })
    .expect("loading the race");
    let (device, queue) = test_gpu()?;
    let cards: Vec<_> = loaded
        .billboards
        .adverts
        .into_iter()
        .filter(|card| card.slot == 8)
        .collect();
    let cards = Cards::new(&device, &queue, cards, Anisotropy::Off, Default::default())
        .expect("building the card");
    Some(
        seconds
            .iter()
            .map(|&at| {
                cards
                    .read_back(&device, &queue, at)
                    .into_iter()
                    .next()
                    .expect("one card")
                    .2
            })
            .collect(),
    )
}

/// `2` is a mesh that starts off the panel and slides on, so it is in the card at 1.7 s, and the
/// flash before `3` at 0.35 s is a fade quad whose coverage is its picture's alpha, not a solid
/// block (`docs/rendering/start-gantry.md`, "2048's original countdown"). The cull of the draws off
/// the panel at frame 0 takes `2` away; the red lane makes the flash a hard white rectangle.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007 and a GPU"]
fn the_2048_board_keeps_its_late_digits_and_fades_its_flash() {
    let Some(frames) = native_2048_card_at(&[1.7, 0.35]) else {
        return;
    };
    let white = |p: [u8; 3]| p.iter().all(|&c| c > 200);
    let (two, flash) = (count(&frames[0], white), count(&frames[1], white));
    assert!(two > 22_000, "`2` is missing: {two} white pixels at 1.7 s");
    assert!(
        flash < 45_000,
        "the flash is a solid block: {flash} white pixels at 0.35 s"
    );
}

/// Pure's `advert_010.vex` authors its camera twice, identical but for where it sits in the
/// tree; the two count as one.
#[test]
fn two_identical_cameras_frame_a_card_as_one() {
    let mut second = auricom_camera();
    second.name = Some("cameraShape2".to_string());
    let cameras = [auricom_camera(), second];
    assert_eq!(one_camera(&cameras).expect("one framing"), &cameras[0]);
}

#[test]
fn two_cameras_that_differ_are_refused() {
    let mut moved = auricom_camera();
    moved.to_world[14] += 1.0;
    let mut wider = auricom_camera();
    wider.fov_value = Some(0x6000);
    for other in [moved, wider] {
        let cameras = [auricom_camera(), other];
        let refusal = one_camera(&cameras).expect_err("two framings").to_string();
        assert_eq!(refusal, "2 cameras, expected one");
    }
    assert!(one_camera(&[]).is_err());
}
