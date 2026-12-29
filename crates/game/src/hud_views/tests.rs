use super::*;
use oag_display::space::Space;
use oag_render::viewport::Cut;

const SCREEN: (f32, f32, f32, f32) = (0.0, 0.0, 1440.0, 816.0);

/// Within what the two-pixel gap between views costs a view's size.
fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.01 * b.abs().max(1.0)
}

#[test]
fn one_view_is_the_identity() {
    let placed = placements(1, Cut::Horizontal, SCREEN, Space::PSP);
    assert_eq!(placed.len(), 1);
    let p = placed[0];
    assert!(near(p.scale, 1.0), "{p:?}");
    assert!(near(p.offset[0], 0.0) && near(p.offset[1], 0.0), "{p:?}");
    assert!(near(p.clip[2], 480.0) && near(p.clip[3], 272.0), "{p:?}");
}

#[test]
fn four_views_are_four_quarter_size_huds_each_in_its_own_quadrant() {
    let placed = placements(4, Cut::Horizontal, SCREEN, Space::PSP);
    assert_eq!(placed.len(), 4);
    for (i, p) in placed.iter().enumerate() {
        assert!(near(p.scale, 0.5), "view {i}: {p:?}");
        // The layout's origin lands at the quadrant's corner, give or take the
        // gap between views.
        let (column, row) = (i % 2, i / 2);
        assert!(
            (p.offset[0] - 240.0 * column as f32).abs() < 1.0,
            "{i}: {p:?}"
        );
        assert!((p.offset[1] - 136.0 * row as f32).abs() < 1.0, "{i}: {p:?}");
    }
    // The clips tile the screen: no two overlap.
    for i in 0..4 {
        for j in i + 1..4 {
            let (a, b) = (placed[i].clip, placed[j].clip);
            let apart = a[0] + a[2] <= b[0]
                || b[0] + b[2] <= a[0]
                || a[1] + a[3] <= b[1]
                || b[1] + b[3] <= a[1];
            assert!(apart, "views {i} and {j} overlap: {a:?} {b:?}");
        }
    }
}

#[test]
fn two_views_fit_a_wide_strip_by_its_height_and_centre_the_hud() {
    let placed = placements(2, Cut::Horizontal, SCREEN, Space::PSP);
    // A strip is half the screen tall and as wide: the HUD is height-limited.
    for p in &placed {
        assert!(near(p.scale, 0.5), "{p:?}");
    }
    // Centred: the fitted HUD is half the width of the strip, so it starts a
    // quarter of the strip in.
    assert!((placed[0].offset[0] - 120.0).abs() < 1.0, "{:?}", placed[0]);
}

#[test]
fn an_authored_regions_origin_lands_at_the_views_corner() {
    // HD's second player: whole-screen layout whose own half starts at y = 540.
    let view = (0.0, 410.0, 1440.0, 406.0);
    let region = [0.0, 540.0, 1920.0, 540.0];
    let p = place_into(view, region, SCREEN, Space::of(oag_disc::Platform::Ps3));
    // Scale 1 at the identity of the whole-screen HUD: the strip is the authored half.
    assert!((p.scale - 1.0).abs() < 0.01, "{p:?}");
    // A point at the region's top-left (0, 540) maps to the view's top-left in
    // the screen grid, i.e. (0, 540 + a hair for the gap).
    let mapped_y = p.scale * 540.0 + p.offset[1];
    assert!((mapped_y - 540.0).abs() < 4.0, "{mapped_y} {p:?}");
}

/// The PS2's 640x448 grid is shown 16:9, so a grid unit is not square: 2.25 pixels wide and
/// 1.82 tall on this screen. A view's rectangle in the grid has to use each axis' own number,
/// or the whole screen comes out 362 rows tall of 448 and every group anchored at the bottom
/// of a view sits a fifth of the way up it.
#[test]
fn a_non_square_grids_views_are_measured_in_each_axis_own_units() {
    let whole = oag_render::viewport::layout(1, SCREEN, Cut::Horizontal)[0];
    let grid = grid_rect(whole, SCREEN, Space::PS2);
    assert!(
        near(grid[2], 640.0) && near(grid[3], 448.0),
        "the whole screen is the whole grid: {grid:?}"
    );
    for cut in [Cut::Horizontal, Cut::Vertical] {
        let views = oag_render::viewport::layout(2, SCREEN, cut);
        for view in &views {
            let grid = grid_rect(*view, SCREEN, Space::PS2);
            let (want_w, want_h) = match cut {
                Cut::Horizontal => (640.0, 224.0),
                Cut::Vertical => (320.0, 448.0),
            };
            assert!(
                near(grid[2], want_w) && near(grid[3], want_h),
                "{cut:?}: {grid:?} is not {want_w} by {want_h}"
            );
        }
    }
    // The whole-screen HUD placed into the whole screen is the identity, and its clip the grid.
    let placed = place_into(whole, [0.0, 0.0, 640.0, 448.0], SCREEN, Space::PS2);
    assert!(near(placed.scale, 1.0), "{placed:?}");
    assert!(
        near(placed.clip[2], 640.0) && near(placed.clip[3], 448.0),
        "{placed:?}"
    );
}

/// A file's bottom-anchored group lands at the bottom of its view on a non-square grid too:
/// the group's lowest grid row, once placed, is the view's last row less the margin.
#[test]
fn a_piece_pinned_to_the_bottom_sits_at_the_bottom_of_a_ps2_view() {
    // The PS2's grid is shown at 16:9, so the viewport is that shape: a PSP-shaped one letterboxes it.
    const WIDE: (f32, f32, f32, f32) = (0.0, 0.0, 1440.0, 810.0);
    let view = oag_render::viewport::layout(2, WIDE, Cut::Horizontal)[1];
    let rect = grid_rect(view, WIDE, Space::PS2);
    let piece = oag_hud::split_hud::Piece {
        layout: oag_hud::Layout::default(),
        source: [0.0, 400.0],
        group: oag_hud::split_hud::Group {
            widgets: vec![],
            anchor: oag_hud::screen_layout::Anchor::Bottom,
            offset: [0.0, -0.04],
            scale: 1.0,
        },
    };
    let placed = piece.placement(rect, Space::PS2.size);
    // In screen pixels, which is where the player looks: the grid is 1.82 pixels a row here.
    let low_row = placed.scale * 400.0 + placed.offset[1];
    let low = low_row * WIDE.3 / Space::PS2.size.1;
    let want = view.1 + view.3 * 0.96;
    assert!(
        (low - want).abs() < 2.0,
        "{low} px is not {want} px, view {view:?}"
    );
}

#[test]
fn a_views_scissor_is_that_views_own_pixels() {
    for viewport in [SCREEN, (96.0, 0.0, 1248.0, 816.0)] {
        for space in [Space::PSP, Space::PS2, Space::of(oag_disc::Platform::Ps3)] {
            for count in 1..=8 {
                for view in oag_render::viewport::layout(count, viewport, Cut::Horizontal) {
                    let got = scissor_rect(grid_rect(view, viewport, space), viewport, space);
                    let want = [view.0, view.1, view.2, view.3];
                    for (got, want) in got.iter().zip(want) {
                        assert!(
                            (*got as f32 - want).abs() <= 1.0,
                            "{count} views, {space:?}: {got:?} is not {view:?}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn a_scissor_never_leaves_the_viewport() {
    let viewport = (96.0, 0.0, 1248.0, 816.0);
    // A rectangle hanging off every side of the HUD's grid.
    let [x, y, w, h] = scissor_rect([-50.0, -50.0, 700.0, 500.0], viewport, Space::PSP);
    assert_eq!([x, y], [96, 0]);
    assert!(x + w <= 1344 && y + h <= 816, "{x} {y} {w} {h}");
}

const SAMPLE: &str = r#"<Screen>
<Text name="Lap"><Values scale="1.0" font="HUD" align="left" vertalign="top" x="10" y="10" string="1"/></Text>
<Text name="SpeedBarText"><Values scale="1.0" font="HUD" align="right" vertalign="top" x="470" y="250" string="2"/></Text>
</Screen>"#;

const FILE: &str = r#"
screen = "split-hud"
[[layout]]
name = "any"
[[layout.group]]
widgets = ["Lap"]
anchor = "top-left"
[[layout.group]]
widgets = ["SpeedBarText"]
anchor = "bottom-right"
"#;

fn one_view_each(count: usize) -> Vec<Readout> {
    (0..count)
        .map(|_| Readout {
            mode: oag_race::Mode::SingleRace,
            speed_kmh: oag_hud::live::Live::new(120.0),
            lap: 1,
            laps: 3,
            ..Readout::blank()
        })
        .collect()
}

/// A split-HUD file's groups are one draw each and one scissor span each, plus the
/// view's reticle: every group lands in its own view and the spans say so.
#[test]
fn a_split_hud_file_draws_each_group_into_its_own_view_with_a_span() {
    let layout = oag_hud::Layout::from_xml(SAMPLE);
    let strings = oag_ui::language::StringTable::default();
    let sheet = oag_hud::sprite::Sheet::default();
    let cx = oag_hud::Context {
        default_border: layout.default_border(),
        tag_label: None,
        layout: &layout,
        strings: &strings,
        sheet: &sheet,
        art: oag_pulse::hud::ART,
        hud_line_height: 25.0,
        small_line_height: 10.0,
        default_line_height: 10.0,
        skin_line_height: 10.0,
        skin_atlas: None,
        template_digit: None,
    };
    let heights = oag_hud::split_hud::LineHeights {
        hud: 25.0,
        small: 10.0,
        default: 13.0,
        skin: 13.0,
    };
    let file = oag_hud::split_hud::SplitHud::parse(FILE).unwrap();
    let assets = oag_hud::split_hud::SplitHudAssets::new(
        "x",
        oag_hud::split_hud::Origin::Fallback,
        file,
        &layout,
        heights,
        oag_race::Mode::SingleRace,
        4,
    );
    let views = view_draws(
        cx,
        None,
        None,
        Some(&assets),
        one_view_each(4),
        Cut::Horizontal,
        SCREEN,
        Space::PSP,
    );
    // Two groups and the reticle, for each of four views.
    assert_eq!(views.len(), 12);
    let frame = crate::hud_overlay::views_frame(&views);
    assert_eq!(frame.spans.len(), 12);
    assert!(
        frame
            .spans
            .windows(2)
            .all(|pair| (0..4).all(|i| pair[0].start[i] <= pair[1].start[i])),
        "{:?}",
        frame.spans
    );
    // Each view's lap is inside that view's rectangle.
    let rects = oag_render::viewport::layout(4, SCREEN, Cut::Horizontal);
    let per = 3.0;
    let texts: Vec<_> = frame
        .hud_text
        .iter()
        .filter_map(|draw| match draw {
            oag_ui::frontend::Draw::Text { x, y, text, .. } => {
                Some((*x * per, *y * per, text.clone()))
            }
            _ => None,
        })
        .collect();
    assert_eq!(texts.len(), 4, "the lap, once in each view: {texts:?}");
    for (i, rect) in rects.iter().enumerate() {
        for (x, y, text) in &texts[i..=i] {
            assert!(
                *x >= rect.0 - 1.0
                    && *x <= rect.0 + rect.2 + 1.0
                    && *y >= rect.1 - 1.0
                    && *y <= rect.1 + rect.3 + 1.0,
                "view {i}: {text} at ({x}, {y}) is outside {rect:?}"
            );
        }
    }
}

const TAG_XML: &str = r#"<Screen>
<Text name="PlrTag0"><Values scale="0.5" font="Default" align="centre" vertalign="bottom"/></Text>
</Screen>"#;

/// A tag in a view's readout is drawn as its name in the `PlrTag` face, in white at the law's
/// alpha, inside that view; the same readout without the tag draws no such text. This is the
/// draw half of the MULTIPLAYER TAGS row: the race hands the view an empty list when it is off.
#[test]
fn a_readouts_tag_is_drawn_in_its_view_and_an_empty_list_draws_nothing() {
    let layout = oag_hud::Layout::from_xml(SAMPLE);
    let tag_layout = oag_hud::Layout::from_xml(TAG_XML);
    let label = tag_layout
        .label("PlrTag0")
        .expect("the label parses")
        .clone();
    let strings = oag_ui::language::StringTable::default();
    let sheet = oag_hud::sprite::Sheet::default();
    let cx = oag_hud::Context {
        default_border: layout.default_border(),
        tag_label: Some(&label),
        layout: &layout,
        strings: &strings,
        sheet: &sheet,
        art: oag_pulse::hud::ART,
        hud_line_height: 25.0,
        small_line_height: 10.0,
        default_line_height: 10.0,
        skin_line_height: 10.0,
        skin_atlas: None,
        template_digit: None,
    };
    let names = |tags: Vec<oag_hud::PlayerTag>| -> Vec<(String, f32, [f32; 4])> {
        let mut readouts = one_view_each(2);
        readouts[0].player_tags = tags;
        let views = view_draws(
            cx,
            None,
            None,
            None,
            readouts,
            Cut::Horizontal,
            SCREEN,
            Space::PSP,
        );
        crate::hud_overlay::views_frame(&views)
            .default_text
            .iter()
            .filter_map(|draw| match draw {
                oag_ui::frontend::Draw::Text { x, color, text, .. }
                    if text.starts_with("Player") =>
                {
                    Some((text.clone(), *x, *color))
                }
                _ => None,
            })
            .collect()
    };
    let tag = oag_hud::PlayerTag {
        screen: [240.0, 100.0],
        alpha: 0.5,
        name: "Player 2".to_string(),
        scale: 1.0,
    };
    let drawn = names(vec![tag]);
    assert!(
        !drawn.is_empty(),
        "the tag was dropped on the way to the draw"
    );
    let (text, _, color) = &drawn[drawn.len() - 1];
    assert_eq!(text, "Player 2");
    assert_eq!(color[..3], [1.0, 1.0, 1.0], "white");
    assert!(
        color[3] > 0.0 && color[3] <= 0.5,
        "alpha follows the law: {color:?}"
    );
    assert!(names(Vec::new()).is_empty(), "no tag, no text");

    // A lone view (a network race) draws them too, and keeps them while looking back.
    for looking_back in [false, true] {
        let mut readout = one_view_each(1).remove(0);
        readout.player_tags = vec![oag_hud::PlayerTag {
            screen: [240.0, 100.0],
            alpha: 0.5,
            name: "Player 2".to_string(),
            scale: 1.0,
        }];
        readout.looking_back = looking_back;
        let frame = crate::hud_overlay::lone_frame(&cx, &readout);
        assert!(
            frame.default_text.iter().any(|draw| matches!(
                draw,
                oag_ui::frontend::Draw::Text { text, .. } if text == "Player 2"
            )),
            "no tag in a lone view, looking back: {looking_back}"
        );
    }
}

/// The speed bar's fill in the PSP grid, and the copies a boost at its peak draws of it.
const BAR: [f32; 4] = [306.0, 220.0, 100.0, 12.0];
const COPIES: usize = 10;

/// Red under every placed speed bar of `count` views of a `size` target, then the glow those
/// bars' stamps add: the red channel, row by row, and the bars' pixel rectangles. `None` with no
/// adapter to run on.
fn stamped_views(count: usize, size: (u32, u32)) -> Option<(Vec<u8>, Vec<[u32; 4]>)> {
    let instance = wgpu::Instance::default();
    let adapter = oag_gpu::test_adapter::ordered(&instance)
        .into_iter()
        .next()?;
    let (device, queue) =
        pollster::block_on(adapter.request_device(&Default::default())).expect("a device");
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let viewport = (0.0, 0.0, size.0 as f32, size.1 as f32);
    let mut glow = Vec::new();
    // Each view's bar sits somewhere of its own, so a view drawn from another's stamps misses.
    let view_of = |index: usize| oag_hud::Frame {
        glow: vec![
            oag_hud::boost_smear::GlowStamp {
                rect: [BAR[0] - 60.0 * index as f32, BAR[1], BAR[2], BAR[3]],
                value: 255,
                view: None,
            };
            COPIES
        ],
        ..Default::default()
    };
    if count == 1 {
        glow.extend(view_of(0).glow);
    } else {
        for (index, placement) in placements(count, Cut::Horizontal, viewport, Space::PSP)
            .iter()
            .enumerate()
        {
            glow.extend(view_of(index).placed(placement).glow);
        }
    }
    let areas = stamp_areas(&glow, viewport, Space::PSP);
    let bars: Vec<[u32; 4]> = areas
        .iter()
        .map(|(area, stamps)| {
            let [x, y, w, h] = stamps[0].rect;
            [
                (area.origin.0 + x * area.viewport.0 as f32).round() as u32,
                (area.origin.1 + y * area.viewport.1 as f32).round() as u32,
                (w * area.viewport.0 as f32).round() as u32,
                (h * area.viewport.1 as f32).round() as u32,
            ]
        })
        .collect();
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("split stamp target"),
        size: wgpu::Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let mut pixels = vec![0u8; (size.0 * size.1 * 4) as usize];
    for [x0, y0, w, h] in &bars {
        for y in *y0..y0 + h {
            for x in *x0..x0 + w {
                pixels[((y * size.0 + x) * 4) as usize] = 255;
            }
        }
    }
    let extent = wgpu::Extent3d {
        width: size.0,
        height: size.1,
        depth_or_array_layers: 1,
    };
    queue.write_texture(
        target.as_image_copy(),
        &pixels,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(size.0 * 4),
            rows_per_image: Some(size.1),
        },
        extent,
    );
    let bloom = oag_post::bloom::Bloom::new(&device, format).expect("the pipelines build");
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    for (area, stamps) in areas {
        bloom
            .stamp_glow(&device, &queue, &mut encoder, &view, area, &stamps)
            .expect("the stamps draw");
    }
    let row = (size.0 * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("split stamp readback"),
        size: u64::from(row * size.1),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(size.1),
            },
        },
        extent,
    );
    queue.submit([encoder.finish()]);
    let slice = readback.slice(..);
    slice.map_async(wgpu::MapMode::Read, |_| {});
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the readback maps");
    let data = slice.get_mapped_range().expect("the readback is mapped");
    let red = data
        .chunks(row as usize)
        .flat_map(|line| line[..(size.0 * 4) as usize].chunks(4).map(|p| p[0]))
        .collect();
    Some((red, bars))
}

/// How many pixels left of `bar`, on its middle row, the glow lit.
fn reach(red: &[u8], width: u32, bar: [u32; 4]) -> u32 {
    let [x, y, _, h] = bar;
    let row = ((y + h / 2) * width) as usize;
    (1..=x.min(60))
        .take_while(|out| red[row + (x - out) as usize] > 0)
        .count() as u32
}

/// Every seat's boosting speed bar glows: each view emits a whole view's worth of stamps, so
/// one list cut at [`oag_post::bloom::MAX_STAMPS`] leaves the third and fourth views dark.
#[test]
fn every_views_stamps_glow_at_two_and_four_seats() {
    for count in [2, 4] {
        let Some((red, bars)) = stamped_views(count, (960, 544)) else {
            eprintln!("no GPU adapter: skipping");
            return;
        };
        assert_eq!(bars.len(), count, "one area a view");
        for (view, &bar) in bars.iter().enumerate() {
            assert!(
                reach(&red, 960, bar) > 0,
                "{count} views: view {view}'s bar at {bar:?} has no glow"
            );
        }
    }
}

/// A view's glow reaches as far as that of a whole picture whose HUD is the same size: a half
/// and a quarter view of 960 x 544 both draw it at a 480 x 272 picture's size.
#[test]
fn a_views_glow_reaches_as_far_as_a_picture_of_its_size() {
    let Some((whole, one)) = stamped_views(1, (480, 272)) else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let want = reach(&whole, 480, one[0]);
    assert!(want > 0, "the whole picture's bar glows");
    for count in [2, 4] {
        let (split, bars) = stamped_views(count, (960, 544)).expect("an adapter");
        for (view, &bar) in bars.iter().enumerate() {
            let got = reach(&split, 960, bar);
            assert!(
                got.abs_diff(want) <= 1,
                "{count} views, view {view}: the glow reaches {got} px past its bar, a picture \
                 of its size {want} px"
            );
        }
    }
}
