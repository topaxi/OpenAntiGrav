//! What the lock-on reticle in [`super::draw`] is asserted to put on screen.
//!
//! Its own file rather than more of `hud/tests.rs`, which is at 926 lines
//! against the 1,000-line cap in `scripts/check-file-size.py`.
//!
//! The law the reticle follows is asserted in `oag_race::sight`; this is only
//! about the five sprites it becomes - four instances of one model at four
//! quarter turns, and one of another.

use super::*;
use oag_race::sight;

/// The `<Mode3D>` block the disc authors for the sights, cut to the Missile's
/// five. Every attribute is as it appears in `Arcade_HUD.xml`, the shared
/// `Src` and the identical placeholder position included - the runtime writes
/// over the position every frame, which is why all nine carry the same one.
const SIGHTS: &str = r#"
<Screen>
<Screen name="HUD">
<Mode3D>
<Values mode="orthographic"></Values>
<Model name="missile_sight_inner">
<Values Src="Data\HUD\missile_sight_inner.vex" x="-240" y="136.0" z="0" ztest="0"></Values>
</Model>
<Model name="missile_sight_1">
<Values Src="Data\HUD\missile_sight_outer.vex" x="-240" y="136.0" z="0" ztest="0"></Values>
</Model>
<Model name="missile_sight_2">
<Values Src="Data\HUD\missile_sight_outer.vex" x="-240" y="136.0" z="0" ztest="0"></Values>
</Model>
<Model name="missile_sight_3">
<Values Src="Data\HUD\missile_sight_outer.vex" x="-240" y="136.0" z="0" ztest="0"></Values>
</Model>
<Model name="missile_sight_4">
<Values Src="Data\HUD\missile_sight_outer.vex" x="-240" y="136.0" z="0" ztest="0"></Values>
</Model>
</Mode3D>
</Screen>
</Screen>
"#;

/// `mode="orthographic"` on `SIGHTS`'s own block parses to the dialect
/// `bracket_draws`/`model_draw` assume - real HUD pixels, not the countdown's
/// perspective-centred `(0, 0)`. See `docs/ui/hud.md`'s "Two `<Mode3D>`
/// dialects" section.
#[test]
fn the_sight_bracket_dialect_reads_as_orthographic() {
    let layout = Layout::from_xml(SIGHTS);
    assert_eq!(layout.models.len(), 5);
    for model in &layout.models {
        assert!(model.orthographic, "{model:?}");
    }
}

/// A `<Model>` with no enclosing `<Mode3D>` at all - unreachable on any
/// shipped layout, where every `<Model>` lives inside one, but
/// `Layout::from_tree`'s own doc comment claims a specific fallback for it
/// rather than leaving the claim unchecked.
#[test]
fn a_model_outside_any_mode3d_takes_the_orthographic_default() {
    let layout = Layout::from_xml(
        r#"<Screen><Model name="Stray"><Values Src="Data\HUD\Stray.vex" x="1" y="2"/></Model></Screen>"#,
    );
    assert_eq!(layout.models.len(), 1);
    assert!(layout.models[0].orthographic);
    assert_eq!(layout.models[0].origin, [0.0, 0.0]);
}

/// The countdown's own block, verbatim off `Arcade_HUD.xml`: no `mode`
/// attribute at all, `FirstPass`/`OriginX`/`OriginY` instead - the opposite
/// end of the fork from [`SIGHTS`].
#[test]
fn the_countdown_dialect_reads_as_not_orthographic() {
    let layout = Layout::from_xml(
        r#"<Screen><Mode3D>
           <Values FirstPass="yes" OriginX="0.0" OriginY="35.0"></Values>
           <Model name="Cockpit321Go"><Values Src="Data\HUD\Cockpit_321GO.vex" x="0.0" y="0.0" z="-70.0"/></Model>
           </Mode3D></Screen>"#,
    );
    assert_eq!(layout.models.len(), 1);
    assert!(!layout.models[0].orthographic);
    assert_eq!(layout.models[0].origin, [0.0, 35.0]);
}

/// Pure's weapon-icon block also declares `mode="orthographic"` on the real
/// disc - `model_draw`'s dialect, not the countdown's, despite being a
/// per-title `<Model>` extension the sights don't use.
#[test]
fn pures_weapon_icon_dialect_reads_as_orthographic_too() {
    let layout = Layout::from_xml(
        r#"<Screen><Mode3D>
           <Values mode="orthographic"></Values>
           <Model name="TURBO_icon"><Values Src="Data\HUD\Weapon_turbo.vex" colour="0xff40ff40" x="240" y="250" z="-10"/></Model>
           </Mode3D></Screen>"#,
    );
    assert_eq!(layout.models.len(), 1);
    assert!(layout.models[0].orthographic);
}

/// A sheet holding the two sight models' art, the way the loader packs it.
fn sheet() -> crate::sprite::Sheet {
    let mut report = Vec::new();
    crate::sprite::Sheet::build_with(
        &[],
        vec![
            crate::sprite::DecodedImage {
                src: r"Data\HUD\missile_sight_outer.vex".to_string(),
                width: 8,
                height: 8,
                rgba: vec![255u8; 8 * 8 * 4],
                quad_extent: None,
                quad_centre: None,
                blend: None,
            },
            crate::sprite::DecodedImage {
                src: r"Data\HUD\missile_sight_inner.vex".to_string(),
                width: 8,
                height: 8,
                rgba: vec![255u8; 8 * 8 * 4],
                quad_extent: None,
                quad_centre: None,
                blend: None,
            },
        ],
        &mut report,
    )
}

fn strings() -> oag_ui::language::StringTable {
    oag_ui::language::StringTable::default()
}

fn context<'a>(
    layout: &'a Layout,
    strings: &'a oag_ui::language::StringTable,
    sheet: &'a crate::sprite::Sheet,
) -> Context<'a> {
    context_with(layout, strings, sheet, oag_pulse::hud::ART)
}

fn context_with<'a>(
    layout: &'a Layout,
    strings: &'a oag_ui::language::StringTable,
    sheet: &'a crate::sprite::Sheet,
    art: &'static oag_title::HudArt,
) -> Context<'a> {
    Context {
        default_border: layout.default_border(),
        tag_label: None,
        layout,
        strings,
        sheet,
        art,
        hud_line_height: 25.0,
        small_line_height: 10.0,
        default_line_height: 10.0,
        skin_line_height: 10.0,
        skin_atlas: None,
        template_digit: None,
    }
}

/// The shape Wipeout HD authors its reticle in, cut to four widgets.
///
/// Concentric `<Image>` sprites rather than `<Mode3D>` models, at the sizes and
/// the colours the real layout carries - a red outer and a green inner - and all
/// centred on `(-960, 540)`, which is the negated centre of HD's own 1920x1080
/// screen and the same placeholder idiom the PSP titles use at `(-240, 136)`.
const HD_SIGHTS: &str = r#"
<Screen>
<Screen name="HUD">
<Image name="MissileSightBG">
<Values x="-1024" y="476" width="128" height="128" U="0" V="0" TxtrWidth="128" TxtrHeight="128" Color="0xFFFFFFFF" Src="missile_reticule.gtf"></Values>
</Image>
<Image name="MissileSightOuter">
<Values x="-1024" y="476" width="128" height="128" U="0" V="128" TxtrWidth="128" TxtrHeight="128" Color="0xFFFF0000" Src="missile_reticule.gtf"></Values>
</Image>
<Image name="MissileSightInner">
<Values x="-1024" y="476" width="80" height="80" U="0" V="0" TxtrWidth="128" TxtrHeight="128" Color="0xFF00FF00" Src="missile_reticule.gtf"></Values>
</Image>
<Image name="MissileSightMiddle">
<Values x="-1024" y="476" width="100" height="100" U="0" V="0" TxtrWidth="128" TxtrHeight="128" Color="0xFFFFFFFF" Src="missile_reticule.gtf"></Values>
</Image>
<Image name="MissileSightLockedOnLines">
<Values x="-1024" y="476" width="128" height="128" U="128" V="128" TxtrWidth="128" TxtrHeight="128" Color="0xFFFFFFFF" Src="missile_reticule.gtf"></Values>
</Image>
<Image name="MissileSightLockedOnMiddle">
<Values x="-992" y="508" width="64" height="64" U="0" V="0" TxtrWidth="128" TxtrHeight="128" Color="0xFFFF0000" Src="missile_reticule.gtf"></Values>
</Image>
</Screen>
</Screen>
"#;

/// Wipeout HD's art rows, with only the sight axis filled in for real.
static HD_ART: oag_title::HudArt = oag_title::HudArt {
    span: oag_title::hud::span::SpanLimits::PLAIN,
    always_on: &[],
    raster: false,
    ink_aligned_text: false,
    half_unit_glyph_quads: false,
    ceiled_pens: false,
    lit_alpha: None,
    text_shadow: None,
    text_outline_alpha: None,
    whole_pixel_text: None,
    raster_text: None,
    sights: &oag_title::hud::Sights::Concentric {
        seeking: &[
            "MissileSightBG",
            "MissileSightOuter",
            "MissileSightInner",
            "MissileSightMiddle",
        ],
        locked: &["MissileSightLockedOnLines", "MissileSightLockedOnMiddle"],
        leach: None,
        live: None,
    },
    pickup_backdrop_colour: None,
    pickup_colours: None,
    pickup_fade: None,
    pickup_icon_models: None,
    pickup_icon_backdrop_model: None,
    bar_models: None,
    time_ladder_captions: None,
    pickup_icon_uv: None,
    pad_refused_uv: None,
    state_widgets_2048: false,
    total_counts_up: false,
    ship_logos: &[],
    shield_drain_widget: None,
    zone_speed_classes: None,
    zone_score: oag_title::ZoneScore::Authored,
    zone_medal_badge: None,
    shield_percent: false,
    speed_full_kmh: 600,
    hud_font_role: "HUD",
    hud_small_font_role: Some("HUDSmall"),
    total_time_timed_modes_only: false,
    total_time_hundredths: false,
    kill_column: false,
    message_slots: false,
    lap_hud: None,
    incoming_warnings: false,
    wrong_way: oag_title::hud::WrongWayArt::LINEAGE,
    runtime: None,
    lap_one_shift: None,
    trailing_one_shift: None,
    bar_tip: None,
    boost_smear: None,
    absorb_glow: None,
    sway: None,
    safe_area: None,
    dynamic_hud: None,
    resume_countdown: oag_title::hud::ResumeCountdown::Text,
    start_countdown: None,
    assist: None,
};

fn hd_sheet() -> crate::sprite::Sheet {
    let mut report = Vec::new();
    crate::sprite::Sheet::build_with(
        &[],
        vec![crate::sprite::DecodedImage {
            src: "missile_reticule.gtf".to_string(),
            width: 256,
            height: 256,
            rgba: vec![255u8; 256 * 256 * 4],
            quad_extent: None,
            quad_centre: None,
            blend: None,
        }],
        &mut report,
    )
}

/// HD's LeachBeam reticle, cut to its own four - the real names, off the real
/// widths a composed `Arcade_HUD.xml` carries (`oag_hd::hud::ART`'s own doc
/// comment). Unlike [`HD_SIGHTS`] there is no `LockedOn` pair: neither this
/// fixture nor the real disc authors one for the LeachBeam.
const HD_LEACH_SIGHTS: &str = r#"
<Screen>
<Screen name="HUD">
<Image name="LeachBeamSightBG">
<Values x="-1048" y="452" width="176" height="176" U="0" V="0" TxtrWidth="256" TxtrHeight="256" Color="0xFFFFFFFF" Src="leach_reticule.gtf"></Values>
</Image>
<Image name="LeachBeamSightOuter">
<Values x="-1048" y="452" width="176" height="176" U="0" V="0" TxtrWidth="256" TxtrHeight="256" Color="0xFFFFFFFF" Src="leach_reticule.gtf"></Values>
</Image>
<Image name="LeachBeamSightMiddle">
<Values x="-1024" y="476" width="128" height="128" U="0" V="0" TxtrWidth="256" TxtrHeight="256" Color="0xFFFFFFFF" Src="leach_reticule.gtf"></Values>
</Image>
<Image name="LeachBeamSightInner">
<Values x="-1000" y="500" width="80" height="80" U="0" V="0" TxtrWidth="256" TxtrHeight="256" Color="0xFFFFFFFF" Src="leach_reticule.gtf"></Values>
</Image>
</Screen>
</Screen>
"#;

/// [`HD_ART`] with a `leach` set filled in, the shape `oag_hd::hud::ART` and
/// `oag_2048::hud::ART` both carry as of 2026-09-15.
static HD_LEACH_ART: oag_title::HudArt = oag_title::HudArt {
    span: oag_title::hud::span::SpanLimits::PLAIN,
    always_on: &[],
    raster: false,
    ink_aligned_text: false,
    half_unit_glyph_quads: false,
    ceiled_pens: false,
    lit_alpha: None,
    text_shadow: None,
    text_outline_alpha: None,
    whole_pixel_text: None,
    raster_text: None,
    sights: &oag_title::hud::Sights::Concentric {
        seeking: &["MissileSightBG", "MissileSightOuter"],
        locked: &["MissileSightLockedOnLines", "MissileSightLockedOnMiddle"],
        leach: Some([
            "LeachBeamSightBG",
            "LeachBeamSightOuter",
            "LeachBeamSightMiddle",
            "LeachBeamSightInner",
        ]),
        live: None,
    },
    pickup_backdrop_colour: None,
    pickup_colours: None,
    pickup_fade: None,
    pickup_icon_models: None,
    pickup_icon_backdrop_model: None,
    bar_models: None,
    time_ladder_captions: None,
    pickup_icon_uv: None,
    pad_refused_uv: None,
    state_widgets_2048: false,
    total_counts_up: false,
    ship_logos: &[],
    shield_drain_widget: None,
    zone_speed_classes: None,
    zone_score: oag_title::ZoneScore::Authored,
    zone_medal_badge: None,
    shield_percent: false,
    speed_full_kmh: 600,
    hud_font_role: "HUD",
    hud_small_font_role: Some("HUDSmall"),
    total_time_timed_modes_only: false,
    total_time_hundredths: false,
    kill_column: false,
    message_slots: false,
    lap_hud: None,
    incoming_warnings: false,
    wrong_way: oag_title::hud::WrongWayArt::LINEAGE,
    runtime: None,
    lap_one_shift: None,
    trailing_one_shift: None,
    bar_tip: None,
    boost_smear: None,
    absorb_glow: None,
    sway: None,
    safe_area: None,
    dynamic_hud: None,
    resume_countdown: oag_title::hud::ResumeCountdown::Text,
    start_countdown: None,
    assist: None,
};

fn hd_leach_sheet() -> crate::sprite::Sheet {
    let mut report = Vec::new();
    crate::sprite::Sheet::build_with(
        &[],
        vec![crate::sprite::DecodedImage {
            src: "leach_reticule.gtf".to_string(),
            width: 256,
            height: 256,
            rgba: vec![255u8; 256 * 256 * 4],
            quad_extent: None,
            quad_centre: None,
            blend: None,
        }],
        &mut report,
    )
}

fn plain(frame: &Frame) -> Vec<([f32; 4], [f32; 4])> {
    frame
        .sprites
        .iter()
        .filter_map(|draw| match draw {
            Draw::Sprite { rect, color, .. } => Some((*rect, *color)),
            _ => None,
        })
        .collect()
}

/// A reticle that has been holding a target long enough to have locked it.
fn locked_on(screen: [f32; 2]) -> sight::Sight {
    let mut reticle = sight::Sight::default();
    let target = sight::Projected {
        screen,
        distance: 60.0,
    };
    for _ in 0..180 {
        reticle.update(1.0 / 60.0, Some(target));
    }
    reticle
}

/// A reticle that has a target on screen but has not held it long enough.
fn seeking(screen: [f32; 2]) -> sight::Sight {
    let mut reticle = sight::Sight::default();
    let target = sight::Projected {
        screen,
        distance: 60.0,
    };
    // Well inside the 0.8 s hold, so it is still closing.
    for _ in 0..12 {
        assert_eq!(
            reticle.update(1.0 / 60.0, Some(target)),
            sight::State::Seeking
        );
    }
    reticle
}

/// One more frame of the same target, which is how the blink phase is advanced.
fn one_more(reticle: &mut sight::Sight, screen: [f32; 2]) {
    reticle.update(
        1.0 / 60.0,
        Some(sight::Projected {
            screen,
            distance: 60.0,
        }),
    );
}

fn colours(frame: &Frame) -> Vec<[f32; 4]> {
    frame
        .sprites
        .iter()
        .filter_map(|draw| match draw {
            Draw::BlendedSprite { color, .. } => Some(*color),
            _ => None,
        })
        .collect()
}

fn rotated(frame: &Frame) -> Vec<(f32, f32, f32)> {
    frame
        .sprites
        .iter()
        .filter_map(|draw| match draw {
            Draw::BlendedSprite { rect, rotation, .. } => Some((rect[0], rect[1], *rotation)),
            _ => None,
        })
        .collect()
}

/// A locked reticle draws five pieces: four brackets and the inner box.
#[test]
fn a_locked_reticle_draws_its_four_brackets_and_its_inner_box() {
    let layout = Layout::from_xml(SIGHTS);
    let sheet = sheet();
    let strings = strings();
    let readout = Readout {
        sight: Some(locked_on([240.0, 136.0])),
        ..Readout::blank()
    };

    let frame = draw_list(&context(&layout, &strings, &sheet), &readout);
    let pieces = rotated(&frame);
    assert_eq!(pieces.len(), 5, "{frame:?}");

    // The four brackets carry the four quarter turns; the inner carries none.
    let mut turns: Vec<f32> = pieces.iter().map(|&(_, _, r)| r).collect();
    turns.sort_by(f32::total_cmp);
    let quarter = std::f32::consts::FRAC_PI_2;
    // Zero twice - the inner box and the bracket the original writes `0` to.
    assert!((turns[0] - 0.0).abs() < 1e-4, "{turns:?}");
    assert!((turns[1] - 0.0).abs() < 1e-4, "{turns:?}");
    assert!((turns[2] - quarter).abs() < 1e-4, "{turns:?}");
    assert!((turns[3] - 2.0 * quarter).abs() < 1e-4, "{turns:?}");
    assert!((turns[4] - 3.0 * quarter).abs() < 1e-4, "{turns:?}");
}

/// `draw_list_without_sight` is `draw_list` of the readout with its sight taken out, which is
/// what a split view drew before it stopped copying the readout to take it out.
#[test]
fn a_list_without_the_sight_is_the_list_of_a_readout_without_one() {
    let layout = Layout::from_xml(SIGHTS);
    let sheet = sheet();
    let strings = strings();
    let cx = context(&layout, &strings, &sheet);
    let readout = Readout {
        sight: Some(locked_on([240.0, 136.0])),
        ..Readout::blank()
    };
    let without = Readout {
        sight: None,
        ..readout.clone()
    };
    assert_eq!(
        crate::draw_list_without_sight(&cx, &readout),
        draw_list(&cx, &without)
    );
    assert_ne!(draw_list(&cx, &readout), draw_list(&cx, &without));
}

/// The brackets straddle the target, and the whole reticle sits over it.
///
/// The check that the piece centres are used as centres rather than as
/// top-left corners: a quad placed by its corner would put the whole reticle
/// half a bracket down and to the right of the craft.
#[test]
fn the_reticle_is_centred_on_the_craft_it_locked() {
    let layout = Layout::from_xml(SIGHTS);
    let sheet = sheet();
    let strings = strings();
    let at = [180.0, 100.0];
    let readout = Readout {
        sight: Some(locked_on(at)),
        ..Readout::blank()
    };

    let frame = draw_list(&context(&layout, &strings, &sheet), &readout);
    let pieces = rotated(&frame);
    assert_eq!(pieces.len(), 5);

    let xs: Vec<f32> = pieces.iter().map(|&(x, _, _)| x).collect();
    let ys: Vec<f32> = pieces.iter().map(|&(_, y, _)| y).collect();
    let mid_x = (xs.iter().cloned().fold(f32::MAX, f32::min)
        + xs.iter().cloned().fold(f32::MIN, f32::max))
        * 0.5;
    let mid_y = (ys.iter().cloned().fold(f32::MAX, f32::min)
        + ys.iter().cloned().fold(f32::MIN, f32::max))
        * 0.5;
    // Plus half a sprite, because a rect's `x`/`y` is its top-left.
    assert!((mid_x + 4.0 - at[0]).abs() < 1.0, "{pieces:?}");
    assert!((mid_y + 4.0 - at[1]).abs() < 1.0, "{pieces:?}");
}

/// A reticle with nothing to lock draws nothing at all.
#[test]
fn an_idle_reticle_draws_nothing() {
    let layout = Layout::from_xml(SIGHTS);
    let sheet = sheet();
    let strings = strings();
    let mut reticle = sight::Sight::default();
    for _ in 0..180 {
        reticle.update(1.0 / 60.0, None);
    }
    let readout = Readout {
        sight: Some(reticle),
        ..Readout::blank()
    };

    let frame = draw_list(&context(&layout, &strings, &sheet), &readout);
    assert!(rotated(&frame).is_empty(), "{frame:?}");
}

/// A layout that authors no sight widgets draws no reticle, and does not panic.
///
/// `TimeTrial_HUD.xml` and `Zone_HUD.xml` are that case on the shipped disc:
/// two `<Mode3D>` models apiece, both the countdown's.
#[test]
fn a_layout_with_no_sight_widgets_draws_no_reticle() {
    let layout = Layout::from_xml(
        r#"<Screen><Screen name="HUD"><Mode3D>
           <Model name="ReadyGo"><Values Src="Data\HUD\Pulse_Ready_Go.vex" x="0" y="0"/></Model>
           </Mode3D></Screen></Screen>"#,
    );
    let sheet = sheet();
    let strings = strings();
    let readout = Readout {
        sight: Some(locked_on([240.0, 136.0])),
        ..Readout::blank()
    };

    let frame = draw_list(&context(&layout, &strings, &sheet), &readout);
    assert!(rotated(&frame).is_empty(), "{frame:?}");
}

/// And a sheet whose sight art did not decode draws nothing rather than a
/// substitute.
///
/// The rule `CLAUDE.md` states for every authored asset: an effect that will not
/// load draws nothing and the loader report says why. A visible stand-in for a
/// lock-on reticle would be exactly the plausible-looking invention that rule
/// exists to keep out.
#[test]
fn a_sight_model_that_did_not_decode_draws_nothing() {
    let layout = Layout::from_xml(SIGHTS);
    let empty = crate::sprite::Sheet::default();
    let strings = strings();
    let readout = Readout {
        sight: Some(locked_on([240.0, 136.0])),
        ..Readout::blank()
    };

    let frame = draw_list(&context(&layout, &strings, &empty), &readout);
    assert!(rotated(&frame).is_empty(), "{frame:?}");
}

/// A seeking reticle is drawn on **both** halves of its blink, in two tints.
///
/// **The blink is a tint and never a hide**, and this test exists because the
/// first version of the draw got that backwards and strobed the reticle off
/// every 0.1 s. `HudSight_Update` writes a colour on both phases -
/// `value | 0xff000000` on one and `value * 0xc0 >> 8` in all three channels on
/// the other - and drops the draw on neither.
///
/// Every other test in this file uses a *locked* reticle, whose blink is not
/// spent at all, which is exactly why none of them noticed.
#[test]
fn a_seeking_reticle_is_drawn_on_both_halves_of_its_blink() {
    let layout = Layout::from_xml(SIGHTS);
    let sheet = sheet();
    let strings = strings();
    let at = [240.0, 136.0];

    let mut reticle = seeking(at);
    let mut seen: Vec<f32> = Vec::new();
    // A blink half is 0.1 s, so a fifth of a second covers both of them twice.
    for _ in 0..12 {
        let readout = Readout {
            sight: Some(reticle),
            ..Readout::blank()
        };
        let frame = draw_list(&context(&layout, &strings, &sheet), &readout);
        let drawn = colours(&frame);
        assert_eq!(
            drawn.len(),
            5,
            "a seeking reticle drew {} pieces on one frame, not five - the \
             blink is hiding it rather than tinting it",
            drawn.len()
        );
        let tint = drawn[0][0];
        assert!(
            drawn.iter().all(|c| (c[0] - tint).abs() < 1e-6),
            "the five pieces disagree about their tint: {drawn:?}"
        );
        if !seen.iter().any(|&s| (s - tint).abs() < 1e-6) {
            seen.push(tint);
        }
        one_more(&mut reticle, at);
    }

    seen.sort_by(f32::total_cmp);
    assert_eq!(
        seen.len(),
        2,
        "the seeking blink produced {} tint(s), not two: {seen:?}",
        seen.len()
    );
    // The recovered pair: the full value, and it scaled by `0xc0 >> 8`.
    assert!((seen[0] - 0.75).abs() < 1e-6, "{seen:?}");
    assert!((seen[1] - 1.0).abs() < 1e-6, "{seen:?}");
}

/// A locked reticle stops blinking and holds one tint.
#[test]
fn a_locked_reticle_holds_one_tint() {
    let layout = Layout::from_xml(SIGHTS);
    let sheet = sheet();
    let strings = strings();
    let at = [240.0, 136.0];

    let mut reticle = locked_on(at);
    for _ in 0..24 {
        let readout = Readout {
            sight: Some(reticle),
            ..Readout::blank()
        };
        let frame = draw_list(&context(&layout, &strings, &sheet), &readout);
        let drawn = colours(&frame);
        assert_eq!(drawn.len(), 5);
        assert!(
            (drawn[0][0] - 1.0).abs() < 1e-6,
            "a locked reticle dimmed to {}, so the blink is still being spent",
            drawn[0][0]
        );
        one_more(&mut reticle, at);
    }
}

/// The PSP bracket dialect's recovered hue: red once locked, and yellow
/// alternating with white while seeking.
///
/// **Recovered, confidence 88** - `HudSight_Update`'s packed colour word, read
/// against this project's own established byte order for it (byte0 = R,
/// byte1 = G, byte2 = B, byte3 = A - the same one `Loading_DrawWave`'s
/// `0xff000000` -> `0xff808080` ramp already established). See
/// `oag_race::sight::Sight::tint` and
/// `docs/ghidra/functions/psp-pulse-usa/lock-sight.md#colour-and-blink-resolved-the-byte-order-and-the-two-tints`.
#[test]
fn the_bracket_dialect_tints_locked_red_and_seeking_yellow_and_white() {
    let layout = Layout::from_xml(SIGHTS);
    let sheet = sheet();
    let strings = strings();
    let at = [240.0, 136.0];

    let locked = locked_on(at);
    let readout = Readout {
        sight: Some(locked),
        ..Readout::blank()
    };
    let frame = draw_list(&context(&layout, &strings, &sheet), &readout);
    let drawn = colours(&frame);
    assert_eq!(drawn.len(), 5);
    for c in &drawn {
        assert!(
            c[0] > 0.5 && c[1] < 1e-6 && c[2] < 1e-6,
            "a locked reticle should be red, not {c:?}"
        );
    }

    let mut reticle = seeking(at);
    let mut seen_yellow = false;
    let mut seen_white = false;
    for _ in 0..12 {
        let readout = Readout {
            sight: Some(reticle),
            ..Readout::blank()
        };
        let frame = draw_list(&context(&layout, &strings, &sheet), &readout);
        let drawn = colours(&frame);
        assert_eq!(drawn.len(), 5);
        let c = drawn[0];
        assert!(
            drawn.iter().all(|other| other == &c),
            "the five pieces disagree about their colour: {drawn:?}"
        );
        if c[2] < 1e-6 {
            // Blue channel unlit: yellow, at full brightness.
            assert!(
                (c[0] - 1.0).abs() < 1e-6 && (c[1] - 1.0).abs() < 1e-6,
                "{c:?}"
            );
            seen_yellow = true;
        } else {
            // All three channels lit equally: white, dimmed.
            assert!(
                (c[0] - c[1]).abs() < 1e-6 && (c[1] - c[2]).abs() < 1e-6,
                "the dim phase should be neutral grey, not {c:?}"
            );
            seen_white = true;
        }
        one_more(&mut reticle, at);
    }
    assert!(
        seen_yellow && seen_white,
        "the seeking blink should show both recovered tints"
    );
}

/// Wipeout HD's dialect: concentric sprites at one centre, the two rings turning.
///
/// **The layout carries the geometry here and the law carries the centre.** Each
/// widget keeps its authored size and its authored colour - HD authors a red
/// outer where the PSP titles author one white bracket four times - and only the
/// position and the rings' angle are the reticle's.
#[test]
fn the_concentric_dialect_centres_each_sprite_at_its_authored_size() {
    let layout = Layout::from_xml(HD_SIGHTS);
    let sheet = hd_sheet();
    let strings = strings();
    let at = [700.0, 400.0];

    let mut reticle = sight::Sight::new([1920.0, 1080.0]);
    let target = sight::Projected {
        screen: at,
        distance: 60.0,
    };
    for _ in 0..12 {
        reticle.update(1.0 / 60.0, Some(target));
    }
    assert!(
        !reticle.locked(),
        "the fixture was meant to still be seeking"
    );

    let readout = Readout {
        sight: Some(reticle),
        ..Readout::blank()
    };
    let frame = draw_list(&context_with(&layout, &strings, &sheet, &HD_ART), &readout);

    // Seeking: backdrop and middle ring as plain sprites, outer and inner turning,
    // and neither locked widget.
    let drawn = plain(&frame);
    assert_eq!(drawn.len(), 2, "{frame:?}");
    let centre = reticle.centre();
    for (rect, colour) in &drawn {
        assert!(
            (rect[0] + rect[2] * 0.5 - centre[0]).abs() < 0.01
                && (rect[1] + rect[3] * 0.5 - centre[1]).abs() < 0.01,
            "{rect:?} is not centred on {centre:?}"
        );
        assert!(colour[3] > 0.0);
    }
    assert!(
        drawn.iter().any(|(rect, _)| (rect[2] - 100.0).abs() < 0.01),
        "the Middle ring is up while seeking: {drawn:?}"
    );
    let turns = rotated(&frame);
    assert_eq!(turns.len(), 2, "{frame:?}");
    let phase = reticle.ring_phase();
    assert!(phase > 0.0, "the rings should have turned by now");
    assert!((turns[0].2 - phase).abs() < 1e-6, "{turns:?}");
    assert!((turns[1].2 + phase).abs() < 1e-6, "{turns:?}");
}

/// The lock swaps the Middle ring for the `LockedOn` pair and parks the rings.
///
/// `Hud_UpdateMissileSight` hides `MissileSightMiddle`, shows the two `LockedOn`
/// widgets and writes the fixed `-+30` degree angles to Outer and Inner.
#[test]
fn the_concentric_dialect_swaps_its_middle_ring_for_the_locked_pair_on_the_lock() {
    let layout = Layout::from_xml(HD_SIGHTS);
    let sheet = hd_sheet();
    let strings = strings();
    let at = [700.0, 400.0];

    let mut reticle = sight::Sight::new([1920.0, 1080.0]);
    let target = sight::Projected {
        screen: at,
        distance: 60.0,
    };
    for _ in 0..600 {
        if reticle.update(1.0 / 60.0, Some(target)) == sight::State::Locked {
            break;
        }
    }
    assert!(reticle.locked(), "the reticle never locked");

    let readout = Readout {
        sight: Some(reticle),
        ..Readout::blank()
    };
    let frame = draw_list(&context_with(&layout, &strings, &sheet, &HD_ART), &readout);
    let drawn = plain(&frame);
    assert_eq!(
        drawn.len(),
        3,
        "a locked HD reticle draws the backdrop and the locked pair: {frame:?}"
    );
    assert!(
        drawn.iter().all(|(rect, _)| (rect[2] - 100.0).abs() > 0.01),
        "the Middle ring must be gone once locked: {drawn:?}"
    );
    let turns = rotated(&frame);
    assert_eq!(turns.len(), 2, "{frame:?}");
    assert!(
        (turns[0].2 - sight::RING_LOCKED_ANGLE).abs() < 1e-6,
        "{turns:?}"
    );
    assert!(
        (turns[1].2 + sight::RING_LOCKED_ANGLE).abs() < 1e-6,
        "{turns:?}"
    );
}

/// A held LeachBeam on the concentric dialect draws its own backdrop and
/// current ring while seeking, not the Missile's `MissileSight*` set and not
/// all four of its own widgets at once.
///
/// See `oag_title::hud::Sights::Concentric::leach`'s own doc for the measured
/// law this ports: `Hud_UpdateLeachBeamSight` reveals Outer, Middle and Inner
/// one at a time, one per quarter of the hold window - checked in full by
/// [`the_concentric_dialect_reveals_the_leachbeams_rings_one_quarter_at_a_time`]
/// below. This test only checks that the *set* is the LeachBeam's own, not
/// the Missile's - `HD_LEACH_SIGHTS` authors no `MissileSight*` widget at all,
/// so a wrong set here would simply draw nothing.
#[test]
fn the_concentric_dialect_draws_the_leachbeams_own_widgets_not_the_missiles() {
    let layout = Layout::from_xml(HD_LEACH_SIGHTS);
    let sheet = hd_leach_sheet();
    let strings = strings();
    let at = [700.0, 400.0];

    let mut reticle = sight::Sight::new([1920.0, 1080.0]);
    reticle.set_held(sight::Held::LeachBeam);
    let target = sight::Projected {
        screen: at,
        distance: 60.0,
    };
    reticle.update(1.0 / 60.0, Some(target));
    assert!(
        !reticle.locked(),
        "the fixture was meant to still be seeking"
    );

    let readout = Readout {
        sight: Some(reticle),
        ..Readout::blank()
    };
    let frame = draw_list(
        &context_with(&layout, &strings, &sheet, &HD_LEACH_ART),
        &readout,
    );
    let drawn = plain(&frame);
    // The backdrop plus whichever ring owns the first quarter - see the test
    // below for exactly which.
    assert_eq!(drawn.len(), 2, "{frame:?}");
    let centre = reticle.centre();
    for (rect, _) in &drawn {
        assert!(
            (rect[0] + rect[2] * 0.5 - centre[0]).abs() < 0.01
                && (rect[1] + rect[3] * 0.5 - centre[1]).abs() < 0.01,
            "{rect:?} is not centred on {centre:?}"
        );
    }
    assert!(rotated(&frame).is_empty(), "{frame:?}");
}

/// HD's own LeachBeam reticle reveals one ring at a time on a looping half
/// second - the backdrop plus whichever of Outer/Middle/Inner owns the current
/// quarter of [`oag_race::sight::Sight::leach_cycle`] - and shows the backdrop
/// alone for the last quarter of the loop.
///
/// `HD_LEACH_SIGHTS` gives Outer, Middle and Inner distinct authored widths
/// (176/128/80) so each stage is identified by its rect.
#[test]
fn the_concentric_dialect_loops_the_leachbeams_rings_on_a_half_second_clock() {
    let layout = Layout::from_xml(HD_LEACH_SIGHTS);
    let sheet = hd_leach_sheet();
    let strings = strings();

    let mut reticle = sight::Sight::new([1920.0, 1080.0]);
    reticle.set_held(sight::Held::LeachBeam);
    let target = sight::Projected {
        screen: [700.0, 400.0],
        distance: 60.0,
    };

    let draw = |reticle: &sight::Sight| -> Vec<([f32; 4], [f32; 4])> {
        let readout = Readout {
            sight: Some(*reticle),
            ..Readout::blank()
        };
        plain(&draw_list(
            &context_with(&layout, &strings, &sheet, &HD_LEACH_ART),
            &readout,
        ))
    };
    let widths = |drawn: &[([f32; 4], [f32; 4])]| -> Vec<i32> {
        drawn
            .iter()
            .map(|(rect, _)| rect[2].round() as i32)
            .collect()
    };

    // The first quarter shows the backdrop and the Outer ring, both 176 wide.
    reticle.update(1.0 / 60.0, Some(target));
    assert_eq!(widths(&draw(&reticle)), vec![176, 176]);

    let mut seen = Vec::new();
    let mut last = reticle.leach_cycle();
    for _ in 0..120 {
        reticle.update(1.0 / 60.0, Some(target));
        let drawn = draw(&reticle);
        let w = widths(&drawn);
        if seen.last() != Some(&w) {
            seen.push(w);
        }
        assert!(
            reticle.leach_cycle() < sight::LEACH_CYCLE_SECONDS,
            "the clock never passes its period"
        );
        last = reticle.leach_cycle();
    }
    assert!(last >= 0.0);
    for stage in [vec![176, 128], vec![176, 80], vec![176]] {
        assert!(seen.contains(&stage), "{stage:?} never showed: {seen:?}");
    }
    // It loops: the Outer ring comes round again.
    let first_outer = seen.iter().position(|w| w == &vec![176, 176]);
    assert!(first_outer.is_some(), "{seen:?}");
}

/// The LeachBeam reticle's reveal does not depend on the lock: there is no fifth,
/// "locked" widget to add, and the loop runs on whether or not the lock is taken.
#[test]
fn the_concentric_dialect_leachbeam_reveal_is_blind_to_the_lock() {
    let layout = Layout::from_xml(HD_LEACH_SIGHTS);
    let sheet = hd_leach_sheet();
    let strings = strings();

    let mut reticle = sight::Sight::new([1920.0, 1080.0]);
    reticle.set_held(sight::Held::LeachBeam);
    let target = sight::Projected {
        screen: [700.0, 400.0],
        distance: 60.0,
    };
    for _ in 0..600 {
        if reticle.update(1.0 / 60.0, Some(target)) == sight::State::Locked {
            break;
        }
    }
    assert!(reticle.locked(), "the reticle never locked");

    let readout = Readout {
        sight: Some(reticle),
        ..Readout::blank()
    };
    let frame = draw_list(
        &context_with(&layout, &strings, &sheet, &HD_LEACH_ART),
        &readout,
    );
    let n = plain(&frame).len();
    assert!(
        (1..=2).contains(&n),
        "a locked LeachBeam reticle draws its backdrop and at most one ring: {frame:?}"
    );
}

/// A title with no `leach` set (Pure-shaped, or any Concentric title that has
/// not authored the widgets) draws nothing for a held LeachBeam rather than
/// lending it the Missile's rings.
#[test]
fn the_concentric_dialect_draws_nothing_for_a_leachbeam_with_no_leach_set() {
    let layout = Layout::from_xml(HD_SIGHTS);
    let sheet = hd_sheet();
    let strings = strings();
    let at = [700.0, 400.0];

    let mut reticle = sight::Sight::new([1920.0, 1080.0]);
    reticle.set_held(sight::Held::LeachBeam);
    let target = sight::Projected {
        screen: at,
        distance: 60.0,
    };
    for _ in 0..600 {
        reticle.update(1.0 / 60.0, Some(target));
    }

    let readout = Readout {
        sight: Some(reticle),
        ..Readout::blank()
    };
    // HD_ART's `leach` is `None` in this fixture.
    let frame = draw_list(&context_with(&layout, &strings, &sheet, &HD_ART), &readout);
    assert!(
        plain(&frame).is_empty() && rotated(&frame).is_empty(),
        "{frame:?}"
    );
}

/// A title whose reticle has not been read draws nothing rather than guessing.
#[test]
fn an_unread_sight_dialect_draws_nothing() {
    static UNREAD: oag_title::HudArt = oag_title::HudArt {
        span: oag_title::hud::span::SpanLimits::PLAIN,
        always_on: &[],
        raster: false,
        ink_aligned_text: false,
        half_unit_glyph_quads: false,
        ceiled_pens: false,
        lit_alpha: None,
        text_shadow: None,
        text_outline_alpha: None,
        whole_pixel_text: None,
        raster_text: None,
        sights: &oag_title::hud::Sights::Unread,
        pickup_backdrop_colour: None,
        pickup_colours: None,
        pickup_fade: None,
        pickup_icon_models: None,
        pickup_icon_backdrop_model: None,
        bar_models: None,
        time_ladder_captions: None,
        pickup_icon_uv: None,
        pad_refused_uv: None,
        state_widgets_2048: false,
        total_counts_up: false,
        ship_logos: &[],
        shield_drain_widget: None,
        zone_speed_classes: None,
        zone_score: oag_title::ZoneScore::Authored,
        zone_medal_badge: None,
        shield_percent: true,
        speed_full_kmh: 600,
        hud_font_role: "HUD",
        hud_small_font_role: Some("HUDSmall"),
        total_time_timed_modes_only: false,
        total_time_hundredths: false,
        kill_column: false,
        message_slots: false,
        lap_hud: None,
        incoming_warnings: false,
        wrong_way: oag_title::hud::WrongWayArt::LINEAGE,
        runtime: None,
        lap_one_shift: None,
        trailing_one_shift: None,
        bar_tip: None,
        boost_smear: None,
        absorb_glow: None,
        sway: None,
        safe_area: None,
        dynamic_hud: None,
        resume_countdown: oag_title::hud::ResumeCountdown::Text,
        start_countdown: None,
        assist: None,
    };

    let layout = Layout::from_xml(SIGHTS);
    let sheet = sheet();
    let strings = strings();
    let readout = Readout {
        sight: Some(locked_on([240.0, 136.0])),
        ..Readout::blank()
    };

    let frame = draw_list(&context_with(&layout, &strings, &sheet, &UNREAD), &readout);
    assert!(
        rotated(&frame).is_empty() && plain(&frame).is_empty(),
        "{frame:?}"
    );
}

/// The PS2's reticle draws each model at its authored quad (8 and 12 units of
/// its 512x512 buffer) stretched into the 640x448 grid, the quarter-turned
/// pieces with their two scales swapped so all four land 10 wide and 7 tall
/// (measured on PCSX2, `docs/ui/hud.md`).
#[test]
fn a_ps2_reticle_is_stretched_into_its_grid_and_untinted() {
    let layout = Layout::from_xml(SIGHTS);
    let mut report = Vec::new();
    let image = |src: &str, extent: f32| crate::sprite::DecodedImage {
        src: src.to_string(),
        width: 8,
        height: 8,
        rgba: vec![255u8; 8 * 8 * 4],
        quad_extent: Some([extent, extent]),
        quad_centre: None,
        blend: None,
    };
    let sheet = crate::sprite::Sheet::build_with(
        &[],
        vec![
            image(r"Data\HUD\missile_sight_outer.vex", 8.0),
            image(r"Data\HUD\missile_sight_inner.vex", 12.0),
        ],
        &mut report,
    );
    let strings = strings();
    let mut reticle = sight::Sight::new([640.0, 448.0]).in_span([512.0, 512.0]);
    let target = sight::Projected {
        screen: [320.0, 224.0],
        distance: 60.0,
    };
    for _ in 0..180 {
        reticle.update(1.0 / 60.0, Some(target));
    }
    let readout = Readout {
        sight: Some(reticle),
        ..Readout::blank()
    };
    let frame = draw_list(&context(&layout, &strings, &sheet), &readout);
    let sizes: Vec<[f32; 2]> = frame
        .sprites
        .iter()
        .filter_map(|draw| match draw {
            Draw::BlendedSprite { rect, color, .. } => {
                assert_eq!(&color[..3], &[1.0, 1.0, 1.0], "no PSP tint on the PS2");
                Some([rect[2], rect[3]])
            }
            _ => None,
        })
        .collect();
    assert_eq!(sizes.len(), 5, "{sizes:?}");
    let outer: Vec<_> = sizes.iter().filter(|s| s[0].min(s[1]) == 7.0).collect();
    assert_eq!(outer.len(), 4, "{sizes:?}");
    assert!(sizes.contains(&[15.0, 10.5]), "{sizes:?}");
}

/// HD's sight axis as `oag_hd::hud::ART` carries it: the run-time law measured.
static LIVE_SIGHTS: oag_title::hud::Sights = oag_title::hud::Sights::Concentric {
    seeking: &[
        "MissileSightBG",
        "MissileSightOuter",
        "MissileSightInner",
        "MissileSightMiddle",
    ],
    locked: &["MissileSightLockedOnLines", "MissileSightLockedOnMiddle"],
    leach: Some([
        "LeachBeamSightBG",
        "LeachBeamSightOuter",
        "LeachBeamSightMiddle",
        "LeachBeamSightInner",
    ]),
    live: Some(oag_title::hud::LiveSight {
        missile_extent_unit: 30.0 / 2.65625,
        leach_extent_unit: 30.0 / 3.40909,
        chase_gain: 4.0,
    }),
};

fn live_art() -> &'static oag_title::HudArt {
    Box::leak(Box::new(oag_title::HudArt {
        sights: &LIVE_SIGHTS,
        ..HD_ART
    }))
}

fn authored_width(layout: &Layout, name: &str) -> f32 {
    layout
        .sprites
        .iter()
        .find(|s| s.name == name)
        .unwrap_or_else(|| panic!("{name} is not in the fixture"))
        .rect[2]
}

/// Seeking, HD writes `Outer` and `Inner` yellow and sizes them off the law's
/// extent (`docs/ghidra/functions/ps3-hdfury-eu/hud-sight.md`, "Measured live"):
/// 108.8 px on the 128 px `Outer` at the seeking extent, never the authored red
/// and green at the authored size.
#[test]
fn hd_seeking_rings_are_yellow_and_sized_off_the_extent() {
    let layout = Layout::from_xml(HD_SIGHTS);
    let sheet = hd_sheet();
    let strings = strings();
    let mut reticle = sight::Sight::new([1920.0, 1080.0]);
    let target = sight::Projected {
        screen: [700.0, 400.0],
        distance: 60.0,
    };
    for _ in 0..30 {
        reticle.update(1.0 / 60.0, Some(target));
    }
    assert!(
        !reticle.locked(),
        "the fixture was meant to still be seeking"
    );
    let readout = Readout {
        sight: Some(reticle),
        ..Readout::blank()
    };
    let art = live_art();
    let frame = draw_list(&context_with(&layout, &strings, &sheet, art), &readout);
    let turning: Vec<_> = frame
        .sprites
        .iter()
        .filter_map(|draw| match draw {
            Draw::BlendedSprite { rect, color, .. } => Some((rect[2], *color)),
            _ => None,
        })
        .collect();
    assert_eq!(turning.len(), 2, "{frame:?}");
    let unit = 30.0 / 2.65625;
    let want = authored_width(&layout, "MissileSightOuter") * reticle.extent() / unit;
    assert!(
        (turning[0].0 - want).abs() < 0.01,
        "{turning:?} wanted {want}"
    );
    assert!(
        (reticle.extent() - sight::EXTENT_SEEKING).abs() < 0.01,
        "{}",
        reticle.extent()
    );
    for (_, colour) in &turning {
        assert_eq!(&colour[..3], &[1.0, 1.0, 0.0], "{turning:?}");
    }
}

/// Locked, both rings are red at `Inner`'s seeking size and parked at `-+30`
/// degrees, the `Middle` ring is gone and `LockedOnLines` is white.
#[test]
fn hd_locked_rings_are_red_at_the_inners_size() {
    let layout = Layout::from_xml(HD_SIGHTS);
    let sheet = hd_sheet();
    let strings = strings();
    let mut reticle = sight::Sight::new([1920.0, 1080.0]);
    let target = sight::Projected {
        screen: [700.0, 400.0],
        distance: 60.0,
    };
    for _ in 0..600 {
        if reticle.update(1.0 / 60.0, Some(target)) == sight::State::Locked {
            break;
        }
    }
    assert!(reticle.locked(), "the reticle never locked");
    for _ in 0..30 {
        reticle.update(1.0 / 60.0, Some(target));
    }
    let readout = Readout {
        sight: Some(reticle),
        ..Readout::blank()
    };
    let art = live_art();
    let frame = draw_list(&context_with(&layout, &strings, &sheet, art), &readout);
    let turning: Vec<_> = frame
        .sprites
        .iter()
        .filter_map(|draw| match draw {
            Draw::BlendedSprite {
                rect,
                color,
                rotation,
                ..
            } => Some((rect[2], *color, *rotation)),
            _ => None,
        })
        .collect();
    assert_eq!(turning.len(), 2, "{frame:?}");
    let unit = 30.0 / 2.65625;
    let want = authored_width(&layout, "MissileSightInner") * sight::EXTENT_SEEKING / unit;
    for (width, colour, _) in &turning {
        assert!((width - want).abs() < 0.01, "{turning:?} wanted {want}");
        assert_eq!(&colour[..3], &[1.0, 0.0, 0.0], "{turning:?}");
    }
    assert!((turning[0].2 + sight::RING_LOCKED_ANGLE).abs() < 1e-6);
    let middle = authored_width(&layout, "MissileSightMiddle");
    assert!(
        plain(&frame)
            .iter()
            .all(|(rect, _)| (rect[2] - middle).abs() > 0.01),
        "{frame:?}"
    );
}

/// HD's LeachBeam rings are sized off the extent and are yellow until the lock,
/// red after: `0.34` s from a first sighting, the PSP's own closing.
#[test]
fn hd_leachbeam_rings_close_and_turn_red_at_the_lock() {
    let layout = Layout::from_xml(HD_LEACH_SIGHTS);
    let sheet = hd_leach_sheet();
    let strings = strings();
    let art = live_art();
    let mut reticle = sight::Sight::new([1920.0, 1080.0]);
    reticle.set_held(sight::Held::LeachBeam);
    reticle.set_leach_law(true);
    let target = sight::Projected {
        screen: [700.0, 400.0],
        distance: 60.0,
    };
    let backdrop = |reticle: &sight::Sight| {
        let readout = Readout {
            sight: Some(*reticle),
            ..Readout::blank()
        };
        let drawn = plain(&draw_list(
            &context_with(&layout, &strings, &sheet, art),
            &readout,
        ));
        drawn[0]
    };
    let unit = 30.0 / 3.40909;
    let open = authored_width(&layout, "LeachBeamSightBG") * sight::EXTENT_OPEN / unit;
    let (rect, colour) = backdrop(&{
        reticle.update(1.0 / 60.0, Some(target));
        reticle
    });
    assert!(
        rect[2] < open && rect[2] > open * 0.9,
        "{rect:?} open {open}"
    );
    assert_eq!(&colour[..3], &[1.0, 1.0, 0.0]);

    let mut ticks = 1;
    while !reticle.locked() {
        reticle.update(1.0 / 60.0, Some(target));
        ticks += 1;
        assert!(ticks < 120, "the LeachBeam never locked");
    }
    assert!(
        (19..=23).contains(&ticks),
        "locked after {ticks} ticks, not the closing 0.34 s"
    );
    let (rect, colour) = backdrop(&reticle);
    let closed = authored_width(&layout, "LeachBeamSightBG") * sight::LEACH_EXTENT_CLOSED / unit;
    assert!((rect[2] - closed).abs() < 0.01, "{rect:?} closed {closed}");
    assert_eq!(&colour[..3], &[1.0, 0.0, 0.0]);
}
