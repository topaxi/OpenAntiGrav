//! The race HUD of a whole screen: one HUD, or one per split-screen view.
//!
//! Two callers draw the race HUD - the window's frame loop
//! (`RaceStage::draw_hud`) and the headless capture (`race_capture`) - and both
//! used to build the readout and fix up the fields the sim does not know
//! (`zone_stage`, the pace tier) by hand. [`readout`] is that fix-up once, for a
//! slot, and [`draw`] is the draw: with one view exactly what each did, with a
//! split one HUD per view.
//!
//! # A split screen's HUD (chosen, not measured)
//!
//! No capture of the original's split screen has been read, so how a view's HUD
//! sits in its rectangle is **chosen, not measured**: the title's whole-screen
//! layout, scaled uniformly to fit the view with its aspect kept and centred
//! ([`placements`]). View `i` shows slot `i`'s craft - its lap, place, times,
//! speed, shield, held weapon and lock - and draws nothing it cannot read for
//! that slot (the message lines and split gap, see
//! `oag_raceplay::Race::readout_for`). All the views are painted in one list so
//! the HUD renderer's buffers are written once.

use crate::hud_overlay::ViewDraw;
use oag_hud::{Context, Placement, Readout, Span};
use oag_raceplay::{Race, Scene};

/// What `record_target` and the loaded ghost's lap put into a frame's readout.
pub fn apply_record_target(
    readout: &mut Readout,
    record_target: Option<&oag_hud::RecordTarget>,
    ghost_lap_ticks: Option<u32>,
) {
    readout.target_time_ticks = record_target.and_then(|target| target.event_target_ticks);
    readout.ghost = ghost_lap_ticks.map(|ticks| oag_hud::GhostRow {
        lap_ticks: u64::from(ticks),
        name: record_target.map_or_else(String::new, |target| target.pilot_name.clone()),
    });
}

/// Puts on `target` what the race's HUD needs from outside the records: the player's name for
/// the ghost row, and whether the title's clock counts up.
pub fn dress_record_target(
    target: &mut Option<oag_hud::RecordTarget>,
    player: &oag_ui_screens::player::Player,
    total_counts_up: bool,
) {
    if let Some(target) = target {
        target.pilot_name = player.name().unwrap_or_default().to_string();
        target.total_counts_up = total_counts_up;
    }
}

/// Fills `target`'s `TARGET` time for a 2048 timed event from the event's bars and what the
/// profile holds for it: `row`'s fastest finish, or for a row filed before times were kept, the
/// bar its medal says was met (`docs/formats/2048-hud.md`, "The TARGET row").
pub fn arm_event_target(
    target: &mut Option<oag_hud::RecordTarget>,
    mode: oag_race::Mode,
    event: Option<&oag_raceplay::Campaign2048Progress>,
    row: Option<&oag_records::CampaignRecord>,
) {
    let (Some(target), Some(objectives)) = (target, event.and_then(|event| event.objectives))
    else {
        return;
    };
    if mode != oag_race::Mode::TimeTrial {
        return;
    }
    let medal_floor = row
        .and_then(|row| row.best_medal)
        .and_then(|medal| match medal {
            oag_records::Medal::Gold => objectives.elite.target,
            _ => objectives.pass.target,
        });
    let time = row
        .and_then(|row| row.best_time_ticks)
        .and_then(|ticks| i64::try_from(ticks * 100 / 60).ok());
    let best = [medal_floor, time].into_iter().flatten().min();
    target.event_target_ticks = objectives
        .hud_time_target(best)
        .and_then(|centis| u64::try_from(centis * 60 / 100).ok());
}

/// The HUD readout of the view that follows `slot`: the race's own
/// [`Race::readout_for`] plus the three things it cannot know, which live on the
/// scene and the stage.
///
/// `campaign` and `record_target` are the stage's: a campaign cell races its
/// own ladder and any other Time Trial or Speed Lap races the record. See
/// `oag_hud::Readout::time_trial_pace`. `campaign_cell` is title-blind (HD
/// reuses the same `oag_tables::race_campaign::Cell`). `record_target` is
/// whatever the circuit's own `stats.xml` gave: Pulse's and
/// HD's (`<RaceTimes Venom="599">`, the `RECORD` the original counts down
/// from), so a Time Trial on either draws `RECORD`; a title whose file does not
/// read keeps the plain `TOTAL` clock. The
/// capture path has no cell and passes `None`.
#[must_use]
pub fn readout(
    race: &Race,
    scene: &Scene,
    slot: usize,
    campaign: Option<&oag_tables::race_campaign::Cell>,
    record_target: Option<&oag_hud::RecordTarget>,
) -> Readout {
    let mut readout = race.readout_for(slot);
    // The rung the grade is showing, which is what names the speed class - see
    // `Scene::zone_stage`. One grade per scene, so every view reads the same
    // rung (open for a Zone race in a split).
    readout.zone_stage = scene.zone_stage().unwrap_or(0);
    readout.zone_next_in =
        scene.zones_to_next_stage(u16::try_from(readout.zone).unwrap_or(u16::MAX));
    readout.time_trial_pace = oag_hud::pace_for(
        readout.mode,
        readout.race_ticks,
        readout.lap_ticks,
        campaign,
        record_target,
    );
    apply_record_target(
        &mut readout,
        record_target,
        race.ghost().map(|g| g.lap.lap_ticks),
    );
    readout
}

/// Where a layout's `region` goes inside the view rectangle `view`, for a HUD
/// that is drawn into `viewport` and authored in `space`: the region scaled
/// uniformly to the largest size that fits the view, aspect kept, and centred.
///
/// `region` is `[x, y, width, height]` in the layout's grid: the whole screen for
/// a whole-screen layout, one player's half of it for an authored split layout.
/// What lands outside the view is clipped away ([`Placement::clip`]).
#[must_use]
pub fn place_into(
    view: oag_render::viewport::Rect,
    region: [f32; 4],
    viewport: (f32, f32, f32, f32),
    space: oag_display::space::Space,
) -> Placement {
    let (hud_x, hud_y, per_x, per_y) = grid_of(viewport, space);
    let (x, y, w, h) = view;
    let (region_w, region_h) = (region[2] * per_x, region[3] * per_y);
    let scale = (w / region_w).min(h / region_h);
    // Centred in the view, then back from pixels to the grid the draws are in.
    let origin_x = x + (w - region_w * scale) * 0.5;
    let origin_y = y + (h - region_h * scale) * 0.5;
    Placement {
        scale,
        offset: [
            (origin_x - hud_x) / per_x - scale * region[0],
            (origin_y - hud_y) / per_y - scale * region[1],
        ],
        clip: [
            (x - hud_x) / per_x,
            (y - hud_y) / per_y,
            w / per_x,
            h / per_y,
        ],
    }
}

/// Where the HUD's grid sits in the target: the pixel position of its origin and
/// how many pixels one grid unit is across and down.
///
/// **The two differ for a grid shown at another shape than its own**: the PS2's 640x448
/// is shown 16:9, so a unit is 2.0 pixels wide and 1.607 tall at 1280x720. Every
/// conversion between pixels and the grid takes the axis it is on; one number for both
/// made a PS2 view 20% short in grid rows, and its bottom-anchored groups floated at
/// about 76% of the view.
fn grid_of(
    viewport: (f32, f32, f32, f32),
    space: oag_display::space::Space,
) -> (f32, f32, f32, f32) {
    let (left, top, width, height) = viewport;
    let [fit_x, fit_y] =
        oag_display::space::letterbox_in((width as u32, height as u32), space.display_aspect);
    // The whole-screen HUD's rectangle in pixels, and its pixels per grid unit.
    let (hud_w, hud_h) = (width * fit_x, height * fit_y);
    let per_x = hud_w / space.size.0;
    // A grid shown as itself has square units; take the one number for both axes there, so
    // two roundings of the same ratio cannot move a pixel on the 16:9 grids.
    let square = (space.display_aspect - space.size.0 / space.size.1).abs() < 1e-3;
    let per_y = if square { per_x } else { hud_h / space.size.1 };
    (
        left + (width - hud_w) * 0.5,
        top + (height - hud_h) * 0.5,
        per_x,
        per_y,
    )
}

/// A rectangle of the HUD's grid as the whole target pixels `set_scissor_rect`
/// takes, `[x, y, width, height]`, kept inside `viewport`.
#[must_use]
pub fn scissor_rect(
    grid: [f32; 4],
    viewport: (f32, f32, f32, f32),
    space: oag_display::space::Space,
) -> [u32; 4] {
    let (hud_x, hud_y, per_x, per_y) = grid_of(viewport, space);
    let edge = |low: f32, high: f32, from: f32, to: f32| {
        let start = (low.round()).clamp(from, to);
        let end = (high.round()).clamp(from, to);
        [start as u32, (end - start).max(0.0) as u32]
    };
    let [x, w] = edge(
        hud_x + grid[0] * per_x,
        hud_x + (grid[0] + grid[2]) * per_x,
        viewport.0,
        viewport.0 + viewport.2,
    );
    let [y, h] = edge(
        hud_y + grid[1] * per_y,
        hud_y + (grid[1] + grid[3]) * per_y,
        viewport.1,
        viewport.1 + viewport.3,
    );
    [x, y, w, h]
}

/// A view's rectangle in the HUD's grid, `[x, y, width, height]`.
fn grid_rect(
    view: oag_render::viewport::Rect,
    viewport: (f32, f32, f32, f32),
    space: oag_display::space::Space,
) -> [f32; 4] {
    let (hud_x, hud_y, per_x, per_y) = grid_of(viewport, space);
    [
        (view.0 - hud_x) / per_x,
        (view.1 - hud_y) / per_y,
        view.2 / per_x,
        view.3 / per_y,
    ]
}

/// Where each of `count` views' whole-screen HUD goes: [`place_into`] with the
/// whole screen as the region, for each of `oag_render::viewport::layout`'s views.
#[must_use]
pub fn placements(
    count: usize,
    cut: oag_render::viewport::Cut,
    viewport: (f32, f32, f32, f32),
    space: oag_display::space::Space,
) -> Vec<Placement> {
    let whole = [0.0, 0.0, space.size.0, space.size.1];
    oag_render::viewport::layout(count, viewport, cut)
        .into_iter()
        .map(|view| place_into(view, whole, viewport, space))
        .collect()
}

/// Every view's draw: `readouts[i]` is slot `i`'s, drawn into view `i`.
///
/// Which layout a view draws is `oag_hud::split_hud::source`'s answer for its
/// shape: a player's override file, the title's authored layout (two views, one per
/// player, the family of `cut`: `split` for rows, `split_columns` for a vertical cut, whole-screen and sitting in its half, its reticle view-relative), this
/// project's split-HUD file, or the whole-screen layout `cx` carries scaled into
/// the view. A file places each of its groups of widgets on its own, so it yields
/// one draw per group and one more for the reticle.
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn view_draws<'a>(
    cx: Context<'a>,
    split: Option<&'a oag_hud::SplitAssets>,
    split_columns: Option<&'a oag_hud::SplitAssets>,
    split_hud: Option<&'a oag_hud::split_hud::SplitHudAssets>,
    readouts: Vec<Readout>,
    cut: oag_render::viewport::Cut,
    viewport: (f32, f32, f32, f32),
    space: oag_display::space::Space,
) -> Vec<ViewDraw<'a>> {
    let count = readouts.len();
    let views = oag_render::viewport::layout(count, viewport, cut);
    let whole = [0.0, 0.0, space.size.0, space.size.1];
    // **The window's cut picks the family**, not the load's: a `2h,2v` race draws the rows
    // family in one window and the `vert_` columns in the other.
    let split = oag_hud::split_family(
        split,
        split_columns,
        cut == oag_render::viewport::Cut::Vertical,
    );
    let mut out = Vec::new();
    for (slot, (mut readout, view)) in readouts.into_iter().zip(views).enumerate() {
        let aspect = view.2 / view.3;
        // Two views cut top and bottom are the original's `Split ScreenH`, whose Head to Head
        // bar is shorter and whose leader row sits on the bar's top.
        if let Some(gap) = readout.head_to_head.as_mut() {
            gap.stacked = count == 2 && cut == oag_render::viewport::Cut::Horizontal;
        }
        let items_readout = Readout {
            ext: readout.ext.clone(),
            ..Readout::default()
        };
        match oag_hud::split_hud::source(split, split_hud, readout.mode, count, aspect) {
            oag_hud::split_hud::Source::Authored(split) => {
                let layout = &split.layouts[slot];
                let (width, height) = split.view;
                let region = split.region(slot);
                out.push(ViewDraw {
                    slot,
                    cx: Context {
                        layout,
                        default_border: layout.default_border(),
                        ..cx
                    },
                    readout,
                    placement: place_into(view, region, viewport, space),
                    sight: Some(place_into(view, [0.0, 0.0, width, height], viewport, space)),
                    sight_only: false,
                    items: None,
                    pinned: [0.0; 2],
                });
                out.extend(item_view(
                    slot,
                    Context {
                        layout,
                        default_border: layout.default_border(),
                        ..cx
                    },
                    &items_readout,
                    place_into(view, [0.0, 0.0, width, height], viewport, space),
                    (width, height),
                ));
            }
            oag_hud::split_hud::Source::File(_, pieces, _) => {
                let rect = grid_rect(view, viewport, space);
                for piece in pieces {
                    out.push(ViewDraw {
                        slot,
                        cx: Context {
                            layout: &piece.layout,
                            ..cx
                        },
                        readout: Readout {
                            sight: None,
                            player_tags: Vec::new(),
                            ..readout.clone()
                        },
                        placement: piece.placement(rect, space.size),
                        sight: None,
                        sight_only: false,
                        items: None,
                        pinned: piece.pinned(rect),
                    });
                }
                out.push(ViewDraw {
                    slot,
                    cx,
                    placement: place_into(view, whole, viewport, space),
                    sight: Some(place_into(view, whole, viewport, space)),
                    readout,
                    sight_only: true,
                    items: None,
                    pinned: [0.0; 2],
                });
                out.extend(item_view(
                    slot,
                    cx,
                    &items_readout,
                    place_into(view, whole, viewport, space),
                    space.size,
                ));
            }
            oag_hud::split_hud::Source::Scaled => out.push(ViewDraw {
                slot,
                cx,
                readout,
                placement: place_into(view, whole, viewport, space),
                sight: None,
                sight_only: false,
                items: None,
                pinned: [0.0; 2],
            }),
        }
    }
    out
}

/// The draw of one view's `hud-text` and `hud-icon` items, anchored in `grid` and moved by
/// `placement`; `None` when the slot has none. A view of its own so a layout split into
/// pieces draws each item once.
fn item_view<'a>(
    slot: usize,
    cx: Context<'a>,
    readout: &Readout,
    placement: Placement,
    grid: (f32, f32),
) -> Option<ViewDraw<'a>> {
    (!readout.ext.items.is_empty()).then(|| ViewDraw {
        slot,
        cx,
        readout: readout.clone(),
        placement,
        sight: None,
        sight_only: false,
        items: Some(grid),
        pinned: [0.0; 2],
    })
}

/// Where the track-description panel goes: the whole `viewport`, or under a split
/// the first view's rectangle, which is the one that flies the intro. Chosen,
/// not measured.
#[must_use]
pub fn panel_viewport(
    count: usize,
    cut: oag_render::viewport::Cut,
    viewport: (f32, f32, f32, f32),
) -> (f32, f32, f32, f32) {
    oag_render::viewport::layout(count, viewport, cut)[0]
}

/// How tall a countdown digit is, as a fraction of the HUD's grid height fitted into
/// the view. **Chosen**, to read at a glance across a short view.
const COUNTDOWN_HEIGHT: f32 = 0.3;

/// The word a countdown puts over the HUD.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HudCount<'a> {
    /// A resume's, said in the HUD's value face by a title with no art for it.
    Resume(&'a str),
    /// A start's, in the layout's own widget.
    Start(oag_hud::start_countdown::Word),
}

impl HudCount<'_> {
    /// The glyphs shown, `None` where the disc has no such string.
    #[must_use]
    pub fn text<'a>(&'a self, strings: &'a oag_ui::language::StringTable) -> Option<String> {
        match self {
            Self::Resume(text) => Some((*text).to_string()),
            Self::Start(word) => word.text(strings),
        }
    }
}

/// Where a countdown word goes: one per view of `viewport`'s `count`-way cut. A
/// resume's is centred across its view and `crate::pause::anchor_y(count)` of the
/// way down it (**chosen**); a start's is where its widget puts it in a screen
/// stretched over the view. `typed_width` is the whole word's width at scale 1.
/// `None` for the text draws nothing.
#[must_use]
pub fn countdown_frame(
    cx: &Context<'_>,
    count: HudCount<'_>,
    typed_width: Option<f32>,
    views: usize,
    cut: oag_render::viewport::Cut,
    viewport: (f32, f32, f32, f32),
    space: oag_display::space::Space,
) -> oag_hud::Frame {
    let whole = [0.0, 0.0, space.size.0, space.size.1];
    let mut frame = oag_hud::Frame::default();
    let Some(text) = count.text(cx.strings) else {
        return frame;
    };
    for view in oag_render::viewport::layout(views, viewport, cut) {
        let fit = place_into(view, whole, viewport, space).scale;
        let [x, y, width, height] = grid_rect(view, viewport, space);
        let start = [frame.sprites.len(), frame.hud_text.len(), 0, 0, 0];
        match count {
            HudCount::Resume(_) => {
                let scale = fit * COUNTDOWN_HEIGHT * space.size.1 / cx.hud_line_height;
                frame.hud_text.push(oag_ui::frontend::Draw::Text {
                    x: x + width * 0.5,
                    y: y + height * crate::pause::anchor_y(views)
                        - cx.hud_line_height * scale * 0.5,
                    scale,
                    color: [1.0, 1.0, 1.0, 1.0],
                    border: Some(cx.default_border),
                    align: oag_ui::frontend::Align::Centre,
                    text: text.clone(),
                    wrap_width: None,
                });
            }
            HudCount::Start(word) => oag_hud::start_word::append(
                &mut frame,
                cx,
                &oag_hud::start_word::StartWord {
                    widget: word.widget,
                    text: &text,
                    typed_width: word.typed.and(typed_width),
                    alpha: word.alpha,
                    scale: word.scale,
                },
                |label| oag_hud::start_word::WordPlace {
                    x: x + label.x / space.size.0 * width,
                    y: y + label.y / space.size.1 * height,
                    fit,
                },
            ),
        }
        frame.spans.push(Span {
            clip: [x, y, width, height],
            start,
        });
    }
    frame
}

/// Draws the race HUD over `view`: one HUD, or one per view of a split screen.
///
/// With one view this is `overlay.draw` on the slot's readout, untouched. **In a multi-window
/// race** ([`Race::windowed`]) `window` is the window being drawn: its views
/// ([`Race::window_drawn`]) are one whole-screen HUD for a window of one seat, and a split's
/// HUD - the layout rules picked by the window's own view count and cut - for a window of
/// several. Otherwise `window` is not read. `countdown` is the resume countdown's word when
/// the title draws it as text ([`countdown_frame`]), one per view this window cuts; `None`
/// adds nothing, so a frame without one is the HUD as it always was.
#[allow(clippy::too_many_arguments)]
pub fn draw(
    overlay: &mut crate::hud_overlay::Overlay,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    encoder: &mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
    race: &Race,
    scene: &Scene,
    window: usize,
    campaign: Option<&oag_tables::race_campaign::Cell>,
    record_target: Option<&oag_hud::RecordTarget>,
    countdown: Option<HudCount<'_>>,
    viewport: (f32, f32, f32, f32),
) {
    oag_gpu::perfprobe::mark("hud-begin");
    let (slots, cut) = if race.windowed() {
        (race.window_drawn(window), race.window_cut(window))
    } else if race.view_state().viewport_count() <= 1 {
        (vec![race.core.player_slot()], race.cut())
    } else {
        (
            (0..race.view_state().viewport_count()).collect(),
            race.cut(),
        )
    };
    if let [slot] = slots[..] {
        let readout = readout(race, scene, slot, campaign, record_target);
        let mut glow = overlay.draw(device, queue, encoder, view, &readout, countdown, viewport);
        // A lone HUD is one picture, however its safe area placed it.
        for stamp in &mut glow {
            stamp.view = None;
        }
        stamp_glow(
            scene,
            device,
            queue,
            encoder,
            view,
            viewport,
            overlay.space(),
            &glow,
        );
        return;
    }
    let readouts: Vec<Readout> = slots
        .iter()
        .map(|&slot| readout(race, scene, slot, campaign, record_target))
        .collect();
    let glow = overlay.draw_views(
        device, queue, encoder, view, readouts, countdown, cut, viewport,
    );
    stamp_glow(
        scene,
        device,
        queue,
        encoder,
        view,
        viewport,
        overlay.space(),
        &glow,
    );
}

/// Adds the glow of the HUD's stamped rectangles (a speed bar under a boost, a shield bar under an absorb,
/// `oag_hud::boost_smear`) onto `view`: the bloom's bright pass ran before the HUD existed, so the
/// original's "the bright pass reads the HUD" is a second, rectangle-only chain here
/// (`oag_post::bloom::Bloom::stamp_glow`) that reads `view` as the HUD left it, scene and HUD
/// together, as the original's bright pass reads its framebuffer. Nothing without a stamp, so a frame with no boost is
/// untouched.
#[allow(clippy::too_many_arguments)]
fn stamp_glow(
    scene: &Scene,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    encoder: &mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
    viewport: (f32, f32, f32, f32),
    space: oag_display::space::Space,
    glow: &[oag_hud::boost_smear::GlowStamp],
) {
    for (area, stamps) in stamp_areas(glow, viewport, space) {
        scene.stamp_glow(device, queue, encoder, view, area, &stamps);
    }
}

/// The HUD's glow stamps sorted into the areas they are blurred in: one for the whole picture,
/// or one per split-screen view, each with its own buffer and its own
/// [`oag_post::bloom::MAX_STAMPS`], which is what one view's HUD can emit. The glow of a view
/// stops at its edge, and reaches as far against its HUD as a whole picture's does
/// (`docs/rendering/split-screen.md`, "HUD").
fn stamp_areas(
    glow: &[oag_hud::boost_smear::GlowStamp],
    viewport: (f32, f32, f32, f32),
    space: oag_display::space::Space,
) -> Vec<(oag_post::bloom::StampArea, Vec<oag_post::bloom::Stamp>)> {
    let (hud_x, hud_y, per_x, per_y) = grid_of(viewport, space);
    let whole = oag_gpu::fit::viewport(viewport);
    let mut groups: Vec<(Option<oag_hud::boost_smear::GlowView>, Vec<_>)> = Vec::new();
    for stamp in glow {
        match groups.iter_mut().find(|(view, _)| *view == stamp.view) {
            Some((_, stamps)) => stamps.push(*stamp),
            None => groups.push((stamp.view, vec![*stamp])),
        }
    }
    groups
        .into_iter()
        .enumerate()
        .map(|(lane, (view, stamps))| {
            let rect = view.map_or(whole, |view| {
                let [x, y, width, height] = view.clip;
                oag_gpu::fit::viewport((
                    hud_x + x * per_x,
                    hud_y + y * per_y,
                    width * per_x,
                    height * per_y,
                ))
            });
            let area = oag_post::bloom::StampArea {
                origin: (rect.0, rect.1),
                viewport: (rect.2 as u32, rect.3 as u32),
                view: view.map(|view| oag_post::bloom::StampView {
                    lane,
                    scale: (rect.2 / whole.2 / view.scale, rect.3 / whole.3 / view.scale),
                }),
            };
            let stamps = stamps
                .iter()
                .map(|stamp| oag_post::bloom::Stamp {
                    rect: [
                        (hud_x + stamp.rect[0] * per_x - rect.0) / rect.2,
                        (hud_y + stamp.rect[1] * per_y - rect.1) / rect.3,
                        stamp.rect[2] * per_x / rect.2,
                        stamp.rect[3] * per_y / rect.3,
                    ],
                    value: stamp.value,
                })
                .collect();
            (area, stamps)
        })
        .collect()
}

#[cfg(test)]
mod tests;
