//! What a frame of the HUD actually draws: which widgets are live, what text
//! they carry, and where each one's pixels come from.
//!
//! Split out of [`super`], which is now the layout and the widget model alone.
//! The division is the one the whole module is built around and is worth having
//! in the file tree: [`super::Layout`] is geometry straight off the disc and
//! decides nothing, and everything here decides - and every decision it makes
//! is a claim about the original that carries its evidence in a doc comment.
//!
//! Nothing here needs a GPU, which is what lets a test ask what a real race's
//! HUD would draw. [`super::Overlay`] is the half that does.

use super::{
    Draw, Font, Label, Layout, Precision, Readout, Sprite, VertAlign, format_lap_time,
    is_screen_positioned,
    lap_splits::{lap_split_row_text, lap_split_sprites},
    text_rules::TextRules,
};

/// The colour a glyph's baked outline takes when a widget names none.
///
/// The layouts declare `HudBGColour` and every widget that *does* carry a
/// `BorderColor` points at it, so using it for the 57 that do not is a
/// data-driven default rather than an invented one. Resolved from the layout;
/// [`FALLBACK_BORDER`] covers a layout that declares no such constant.
///
/// **Why a dark outline at all**: a reference frame of the original shows one on
/// every HUD-font widget, including `CurrentTime` and `BestTime`, which carry no
/// `BorderColor`. An earlier revision drew those with a transparent outline on the
/// grounds that it invented nothing; the frame says the original does draw one.
pub(super) const BORDER_CONSTANT: &str = "HudBGColour";

/// What the outline falls back to when the layout declares no `HudBGColour`.
///
/// Opaque black. Every shipped layout declares the constant, so this is a
/// belt-and-braces default rather than a value in use.
pub(super) const FALLBACK_BORDER: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

/// The retro `HUD Style` skins' bar fills (`2097_hud`, `wo3_hud`), the same three values as
/// `SpeedBar`, `ThrustBar` and `ShieldBar`: the executable names all three widgets
/// (`SpeedBarWo3`, `ThrustBarWo3`, `nrgBarWo3`, in HD's and Omega's `.rodata`), and the
/// `ENERGY` caption beside the third says what it shows. **Chosen from the names, not
/// measured**: no frame of the original in a retro skin has been compared.
const RETRO_SPEED_BAR: &str = "SpeedBarWo3";
const RETRO_THRUST_BAR: &str = "ThrustBarWo3";
pub(super) const RETRO_ENERGY_BAR: &str = "nrgBarWo3";

/// Whether a widget is one of the bar fills, whose width tracks a value.
///
/// The two are recognised by name because the layout gives no other signal: a
/// fill and its background are identical in every attribute but colour. See
/// `each_bar_exactly_overlays_its_own_background` in the ground-truth tests.
pub(super) fn bar_fraction(name: &str, readout: &Readout, art: &oag_title::HudArt) -> Option<f32> {
    if let Some(tipped) = super::bar_tip::fill_fraction(art, readout, name) {
        return Some(tipped);
    }
    match name {
        "SpeedBar" | RETRO_SPEED_BAR => Some(readout.speed_fraction(art.speed_full_kmh as f32)),
        "ThrustBar" | RETRO_THRUST_BAR => Some(readout.thrust_fraction()),
        "ShieldBar" | RETRO_ENERGY_BAR => Some(readout.shield_fraction()),
        _ => None,
    }
}

/// Crops a sprite horizontally to `fraction` of its width.
///
/// **The fill model, and it is confidence 80 rather than higher.** A bar and its
/// background share rectangle *and* source rectangle exactly, differing only in
/// colour, which leaves a horizontal crop of the same art as the only way the
/// fill can work - there is no second piece of geometry for it to be. What is not
/// established is that the crop is *linear* in the value, or that it grows from
/// the left. A reference frame at a known speed settles both.
pub(super) fn crop_horizontally(sprite: &Sprite, fraction: f32) -> Sprite {
    Sprite {
        name: sprite.name.clone(),
        src: sprite.src.clone(),
        ..crop_geometry(sprite, fraction)
    }
}

/// [`crop_horizontally`]'s geometry alone: the cropped sprite with an empty `name` and `src`,
/// so a bar drawn every frame copies no strings. Draw it with [`sprite_draw_from`] and the
/// whole sprite's `src`.
pub(super) fn crop_geometry(sprite: &Sprite, fraction: f32) -> Sprite {
    let mut out = bare(sprite);
    out.rect[2] = sprite.rect[2] * fraction;
    out.uv[2] = sprite.uv[2] * fraction;
    // The grade belongs to the whole bar, so a part-full bar shows the part of
    // it up to its value: its right edge takes the colour `fraction` of the way
    // along. The thrust bar at 98% in a frame of the original is dark blue
    // toward its tip, which a grade squeezed into the cropped width would not be.
    if let Some([left, right]) = &mut out.gradient {
        let end = std::array::from_fn(|i| left[i] + (right[i] - left[i]) * fraction);
        *right = end;
    }
    out
}

/// `sprite` without its `name` and `src`: a copy that allocates nothing, for a crop drawn with
/// [`sprite_draw_from`].
pub(super) fn bare(sprite: &Sprite) -> Sprite {
    Sprite {
        name: String::new(),
        src: String::new(),
        rect: sprite.rect,
        uv: sprite.uv,
        color: sprite.color,
        rotation: sprite.rotation,
        rotation_pivot_y: sprite.rotation_pivot_y,
        gradient: sprite.gradient,
        centred: sprite.centred,
    }
}

/// Crops a sprite vertically to `fraction` of its height, anchored at the
/// bottom - [`crop_horizontally`]'s counterpart for a fill that grows upward
/// rather than rightward. [`super::dialect_2048::vertical_bar_fraction`] is
/// the one caller, for `EnergyBar` and `EnergyBarDelay` - see its own doc
/// comment for which widget gets which fraction.
///
/// **Confidence 80, the same terms `crop_horizontally`'s own doc comment
/// gives.** `rect` and `uv` share one top-left, y-down convention -
/// `crop_horizontally` leaves both `x` origins alone and scales both widths
/// by the same factor, which only works if the two rectangles are unflipped
/// against each other - so shrinking from the top is a shared shift of both
/// `y` origins by the cropped-away height, plus a matching scale of both
/// heights. Not established: that the crop is linear in the value (assumed,
/// on `crop_horizontally`'s own precedent).
pub(super) fn crop_vertically(sprite: &Sprite, fraction: f32) -> Sprite {
    let mut out = sprite.clone();
    let cropped_rect_height = sprite.rect[3] * (1.0 - fraction);
    let cropped_uv_height = sprite.uv[3] * (1.0 - fraction);
    out.rect[1] = sprite.rect[1] + cropped_rect_height;
    out.rect[3] = sprite.rect[3] - cropped_rect_height;
    out.uv[1] = sprite.uv[1] + cropped_uv_height;
    out.uv[3] = sprite.uv[3] - cropped_uv_height;
    out
}

/// The text a widget shows, or `None` when it shows nothing this frame.
///
/// **An allow-list, deliberately.** A widget this function does not name is not
/// drawn, so a layout carrying 35 text widgets - most of them for modes,
/// opponents and progression that do not exist yet - produces only the handful
/// that have a real source. The alternative, drawing every widget and letting the
/// empty ones be invisible, hides the difference between "no value" and "not
/// wired up".
///
/// What the layout and the title decide, which this function cannot read off a label
/// ([`TextRules`]).
pub(super) fn text_for(
    label: &Label,
    readout: &Readout,
    strings: &oag_ui::language::StringTable,
    rules: TextRules<'_>,
) -> Option<String> {
    let TextRules {
        place_shown,
        speed_unit,
        classes,
        shield_percent,
        position_combined,
        total_precision,
    } = rules;
    // A literal in the XML wins for the widgets that have one: `LapOf`'s "/" is
    // the separator between lap and total, and it is authored rather than
    // computed.
    let literal =
        |fallback: &str| -> String { label.string.clone().unwrap_or_else(|| fallback.to_string()) };
    if let Some(text) = super::detonator::text(&label.name, readout, strings) {
        return text;
    }
    if let Some(text) = super::zone_battle::text(
        &label.name,
        label.string.as_deref(),
        classes,
        readout,
        strings,
    ) {
        return text;
    }

    match label.name.as_str() {
        // Values.
        // Pure's speed digits, in two widgets: `Hud_UpdateSpeedBar` (`0x0881eabc`) prints the
        // speed `%.0f` (below 5 as `0`), puts everything but the last two characters in
        // `SpeedL` and the last two in `SpeedR`, or all of a short string in `SpeedR`.
        "SpeedL" | "SpeedR" => {
            let shown = readout.speed_kmh.max(0.0);
            let digits = format!("{:.0}", if shown < 5.0 { 0.0 } else { shown });
            let split = digits.len().saturating_sub(2);
            let (head, tail) = digits.split_at(if digits.len() < 3 { 0 } else { split });
            Some(if label.name == "SpeedL" { head } else { tail }.to_string())
        }
        "SpeedBarText" => Some(match speed_unit {
            true => format!("{:.0} kmh", readout.speed_kmh.max(0.0)),
            false => format!("{:.0}", readout.speed_kmh.max(0.0)),
        }),
        // HD's and Omega's thrust readout: the whole percent, truncated
        // (`98.99999` prints `98`, as the original's frames do), then `%`.
        "ThrustBarText" => Some(format!("{}%", readout.thrust_percent.max(0.0) as i32)),
        // A **percentage** on the titles that measure one - Pulse's own
        // reference frame reads `100%` on an undamaged craft, and `<Misc
        // shield/>` is a few hundred units. HD's three frames
        // (`talons-matched/{00,01,03}.png`) all read a bare number instead -
        // `100`, `100`, `98` - so [`oag_title::HudArt::shield_percent`] carries
        // which, and HD's executable truncates rather than rounds.
        //
        // `EnergyText` is 2048's own name for the same widget, under the
        // shield silhouette rather than beside a horizontal bar; every
        // Vita3K frame with a shield reads a `%` there too, so no separate
        // arm is needed - only the name differs.
        "ShieldBarText" | "EnergyText" => Some(match shield_percent {
            true => format!("{:.0}%", readout.shield_fraction() * 100.0),
            false => super::runtime::shield_digits(readout),
        }),
        // **Drawn nothing unless a weapon is held.** `HUD_pickups.xml`'s `PickupDamageTxt`/
        // `PickupAbsorbTxt` (idstring `MSC_DAMAGE`/`MSC_ABSORB`) and the numbers beside them,
        // `PickupDamage`/`PickupAbsorb`, light only for a held weapon on a title that measured it
        // ([`super::pickup_figures`], tried before this arm); `talons-matched/00.png` (nothing
        // held) shows the pill backgrounds with neither word. Falling through to the catch-all's
        // idstring lookup drew the captions unconditionally.
        "PickupDamageTxt" | "PickupAbsorbTxt" | "PickupDamage" | "PickupAbsorb" => None,
        // **Drawn nothing but a score Eliminator's `TARGET` header**, which the
        // executable writes into it. `HUD_positions.xml`'s `PositionTxt2` is the
        // second of two widgets sharing `idstring="IG_HUD_POS"` - the first,
        // `PositionTxt`, is this module's own `"PositionTxt"` arm below,
        // gated on `place_shown`. `PositionTxt2` sits inside the `PosTag0`-`7`
        // head-to-head cluster (`VoiceCom0`-`7` beside it, per-opponent tags),
        // which every reference frame's own top-right corner shows only once -
        // no `talons-matched` frame draws a second `POS` - and whose sprites
        // are already excluded from every title's `ALWAYS_ON`. Falling
        // through to the catch-all drew this one anyway, since text is not
        // gated by `ALWAYS_ON` the way sprites are: a second `POS` label with
        // nothing under it, floating beside the real one.
        "PositionTxt2" => super::kill_tags::target_header(readout, strings),
        // **A `TARGET` caption with no time beside it.** 2048's `HUD_target_time*.xml` pair it
        // with `TargetTime`, which nothing writes: a race outside an `SP.xml` event has no
        // target, and the event's own is not wired (`docs/formats/2048-hud.md`, "The TARGET row").
        "TargetTimeTxt" => None,
        // **2048's ghost rows with no ghost row to fill them.** `HUD_lap_ghost.xml` gives
        // `GhostTimeTxt` and `GhostName` the same `FE_GHOST` placeholder; no readout carries a
        // ghost's time or name, so both would read `GHOST` (`docs/formats/2048-hud.md`, "The
        // ghost rows").
        "GhostTimeTxt" | "GhostName" => None,
        // **2048's `XP` row is up only while an `SP.xml` event is being raced.**
        // `Hud_BindWidgets` (`0x81192cd0`) sets `hud+4` to the current event
        // (`DAT_81965b58`, which only the campaign's event card writes) and shows
        // `RaceXPTxt` iff it is non-null; `FUN_8119451c` writes the value and the
        // `+N` award into `RaceXP` and `AwardXP` under the same test. The HD and
        // Fury Campaigns' nodes never set it, so their races carry no XP row - the
        // DLC pair's original frame, `docs/formats/2048-hud.md`, "The HD Campaign's
        // HUD". Nothing but 2048's `HUD_award_xp*.xml` authors these three names.
        "RaceXPTxt" | "RaceXP" | "AwardXP" if !readout.campaign_event => None,
        // The value: `"%d"` of the event's running tally (`Hud_UpdateXpLines`, `0x8119451c`,
        // `race-hud-selection.md`). No tally armed draws nothing, as the authored empty string did.
        "RaceXP" => readout.race_xp.map(|xp| xp.to_string()),
        "AwardXP" => super::xp_popup::text(readout, strings),
        // **Drawn nothing, on any race this engine runs.** `ObjectiveParent` (the
        // `OBJECTIVE` caption and the three `ObjectiveName` rows under it) is shown
        // only for an event whose `m_options & 4` is set and which authors a pass
        // objective; across `SP.xml` that bit is on the `MP_*` events alone, so a
        // single-player race never shows it. The original's base-campaign frame
        // (`2048 - Event 1`, which authors a pass objective and no options) has no
        // `OBJECTIVE` line. Omega's own bind clears the parent outright.
        "ObjectiveTxt" => None,
        // The Eliminator's kill column - `PosTag0` to `PosTag7`. See
        // [`super::kill_tags`].
        "ShipsInFront" => readout
            .race_line
            .as_ref()
            .map(|line| line.in_front().to_string()),
        "ShipsBehind" => readout
            .race_line
            .as_ref()
            .map(|line| line.behind().to_string()),
        "KillsText" => super::kill_tags::header(readout, label, strings),
        name if name.starts_with("PosTag") => super::kill_tags::text(readout, name, strings),
        name if name.starts_with("PlaceString") => label
            .string
            .clone()
            .filter(|_| super::kill_tags::rank_shown(readout, name)),
        "Lap" => (readout.lap > 0).then(|| readout.lap.to_string()),
        "Lap Outof" => (readout.laps > 0).then(|| readout.laps.to_string()),
        // 2048's own name and own shape: one widget for the whole `1/3`
        // rather than Pulse/HD's `Lap`/`LapOf`/`Lap Outof` triple. See
        // [`super::dialect_2048::laps_text`].
        "Laps" => super::dialect_2048::laps_text(readout),
        // `position_combined` tells 2048's one-widget `8/8` apart from
        // Pulse/HD's split `Position`/`PositionOf`/`Position Outof` - see
        // [`super::dialect_2048::position_text`].
        "Position" => super::dialect_2048::position_text(readout, position_combined),
        // Both halves of the place are gated on the *place*, not on the field
        // size. The field size is known from the moment a race is set up, so
        // gating this half on `ships` alone drew the caption and a bare `8` with
        // no number and no separator - which is what a single race showed until
        // 2026-08-11.
        "Position Outof" => {
            (readout.place > 0 && readout.ships > 0).then(|| readout.ships.to_string())
        }
        // Running clocks: tenths. See [`Precision`].
        "CurrentTime" => Some(format_lap_time(readout.lap_ticks, Precision::Tenths)),
        // Pulse authors an `idstring` caption here; HD's `HUD_lap_times.xml`
        // authors `string="1"` in the lap hexagon instead. The widget is
        // `hud+0x298`: bound once, and rewritten only by
        // `Hud_UpdateTimeCluster`'s lap-change branch, which writes the new lap
        // number as one digit (`0x30 + lap`) for laps 2 to 5 (the four history
        // rows plus the first lap) and never fires on lap 1 or past lap 5, so
        // the last digit stays. Read from the disassembly and watched live
        // (hud+0x294 = 2, 3 and the hexagon reading 2, 3 at the lines).
        // The branch runs only where the layout has no `BestTime`; the one
        // layout that authors a literal here is the one without it.
        // [`docs/formats/hd-hud.md`], "The lap hexagon".
        "CurrentTimeTxt" => caption(label, strings).or_else(|| {
            let literal = label.string.as_deref().filter(|s| !s.is_empty())?;
            let last = readout.lap_splits.len() as u32 + 1;
            Some(match readout.lap {
                0 | 1 => literal.to_string(),
                lap => lap.min(last).to_string(),
            })
        }),
        // The total time and its caption yield the top-right anchor to the
        // place only when the two actually coincide - see
        // [`place_owns_the_anchor`], `false` throughout on 2048.
        //
        // **A Time Trial/Speed Lap counts down to a target (a campaign
        // medal, or the record) instead of the plain elapsed clock** -
        // [`Readout::time_trial_pace`], `Hud_UpdateTimeCluster_q`'s law.
        // `0` once [`super::TimeTrialPace::missed`], which is what a missed
        // target shows alongside `TotalTime`'s own reddened colour -
        // see [`time_trial_colour`].
        "TotalTime" => (!place_shown).then(|| match readout.time_trial_pace {
            Some(pace) => format_lap_time(u64::from(pace.remaining_ticks), total_precision),
            None => format_lap_time(readout.race_ticks, total_precision),
        }),
        "TotalTimeTxt" => (!place_shown)
            .then(|| match readout.time_trial_pace {
                Some(pace) => Some(super::time_trial_pace::tier_caption(pace.tier, strings)),
                None => caption(label, strings),
            })
            .flatten(),
        // **Its own value, not `place_shown`**, which now answers "does the
        // place win a *shared* anchor" - a question about `TotalTime`, not
        // about whether `POS` itself has anything to show. A `POS` with
        // nothing under it reads as a rendering fault; the reachable empty
        // case is a single race on a track with no authored `Start Position`.
        "PositionTxt" => (readout.place > 0)
            .then(|| caption(label, strings))
            .flatten(),
        // A time that has been set: hundredths. With none set the original shows
        // zeros rather than a dash placeholder - `best 0.00.00` on the reference
        // frame - so an absent best formats as zero rather than as its own string.
        "BestTime" => Some(match readout.best_lap_centiseconds {
            Some(centiseconds) => {
                super::format_centiseconds(u64::from(centiseconds), Precision::Hundredths)
            }
            None => format_lap_time(
                u64::from(readout.best_lap_ticks.unwrap_or(0)),
                Precision::Hundredths,
            ),
        }),

        // Zone mode. The number and the score are the two widgets with a real
        // source; `Zone_Bar_*` is the mode's own graphic and nothing was found
        // that writes it, so it stays off the list. See
        // `docs/ghidra/functions/psp-pulse-usa/zone-mode.md`.
        //
        // The number is drawn from zone 1 onward: the counter is zero for the
        // first ten seconds of a run, and a HUD reading `ZONE 0` would be
        // reporting a zone the player is not in yet, unless the title writes it
        // ([`counts_zone`]). The score is up from the run's first tick, as the
        // original writes it (`zone-speed-class.md`).
        "Zone" => counts_zone(readout, classes).then(|| readout.zone.to_string()),
        "ZoneNumber" => Some(match readout.zone_target {
            Some(target) => format!("{}/{target}", readout.zone),
            None => readout.zone.to_string(),
        }),
        "Score" => super::zone_score::zone_run(readout).then(|| readout.score.to_string()),
        // 2048's pickup grant announcement: the weapon's name over the icon while it is up.
        super::dialect_2048::PICKUP_TEXT_2048 => readout
            .pickup
            .filter(|_| readout.pickup_announcing)
            .and_then(super::dialect_2048::pickup_caption_id)
            .map(|id| strings.get_or_id(id).to_string()),

        // HD/Fury's zone ladder: the name of the rung the race is on, beside the
        // current row of [`zone_plus`]'s list.
        //
        // **Off the grade's stage, not off the zone number.** Which zone sits on
        // which rung is a per-title table that is unrecovered on HD, and the
        // maintainer's play rules out the obvious guess of one rung per zone -
        // see `oag_hd::hud::ZONE_SPEED_CLASSES`. So this reads the same index
        // the colour grade shows, which leaves the HUD's class name and the
        // circuit's grade wrong together or right together. Nothing on a title
        // with no ladder, and nothing on rung zero, which has no name.
        "SpeedClass" => classes
            .and_then(|classes| {
                // Pulse names the class off the zone and, like `Zone`, not before
                // the first one; HD's rung is the grade's own stage.
                if classes.rung_zones.is_some() && !counts_zone(readout, Some(classes)) {
                    return None;
                }
                classes.id_for(classes.rung(readout.zone_stage, readout.zone))
            })
            .map(|id| strings.get_or_id(id).to_string()),
        // The caption over the class name. Pulse's top rung writes an empty
        // string over it (`FUN_0881ad10`, zone 35 on), so it goes with the
        // Zen rung; below that it is the authored `RC_SC` like any caption.
        "SpeedClassTxt"
            if classes.is_some_and(|classes| {
                classes
                    .caption_hidden_from_zone
                    .is_some_and(|from| readout.zone >= from)
            }) =>
        {
            None
        }
        // The rung above it, on the row [`zone_next_row`] puts the bar. Both
        // gates matter: with no next rung there is no name, and with no row
        // there is nowhere honest to put it.
        "NextSpeedClass" => readout
            .zone_next_in
            .and(classes)
            .and_then(|classes| classes.id_for(classes.rung(readout.zone_stage, readout.zone) + 1))
            .map(|id| strings.get_or_id(id).to_string()),

        // Separators, authored as literals. Drawn only when both sides have a
        // value: a lone `/` between two blanks reads as a rendering fault, and
        // with lap counting unrecovered that is the common case rather than a
        // corner one.
        "LapOf" => (readout.lap > 0 && readout.laps > 0).then(|| literal("/")),
        // Our Pulse Detonator gauge's caption, a literal string in its layout.
        "EmpLabel" => label.string.clone(),
        "PositionOf" => (readout.place > 0 && readout.ships > 0).then(|| literal("/")),

        // The four message slots - see [`super::messages`]. An id the table lacks
        // draws nothing rather than itself: Pure's table has no `ER_GMA`.
        name if super::messages::slot_of(name).is_some() => super::messages::slot_of(name)
            .and_then(|slot| readout.messages[slot].as_ref())
            .and_then(|line| strings.get(&line.text).map(str::to_string)),

        // The line under the pickup's icon - see [`super::sub_weapon`].
        "SubWeapon" => readout.sub_weapon.map(super::SubWeapon::text),

        // The lap-line time gap - see [`super::time_gap`].
        "TimeDiffText" => readout
            .time_gap
            .as_ref()
            .and_then(|line| line.text(strings)),

        // Conditional.
        "WrongWay" => readout.wrong_way.then(|| {
            label.idstring.as_deref().map_or_else(
                || "WRONG WAY".to_string(),
                |id| strings.get_or_id(id).to_string(),
            )
        }),

        // Static labels: anything with an `idstring` that this function has not
        // already claimed - the `IG_HUD_*` captions beside the values.
        // `ZonePlusN` and the per-lap history are checked as families here
        // rather than as arms apiece. See [`lap_split_row_text`].
        name => lap_split_row_text(name, readout).unwrap_or_else(|| {
            // Gated on the **current** row alone, not the ladder - see [`zone_plus`].
            zone_plus(name)
                .map(|ahead| {
                    (ahead > 0 || counts_zone(readout, classes))
                        .then(|| (readout.zone + ahead).to_string())
                })
                .unwrap_or_else(|| caption(label, strings))
        }),
    }
}

/// Whether the current zone is written: past zone 0, or from it on a title whose
/// [`oag_title::ZoneSpeedClasses::names_zone_zero`] says so.
fn counts_zone(readout: &Readout, classes: Option<&oag_title::ZoneSpeedClasses>) -> bool {
    readout.zone > 0
        || (readout.mode == oag_race::Mode::Zone
            && classes.is_some_and(|classes| classes.names_zone_zero))
}

/// The bar behind the **next** speed class's name, and the label on it.
///
/// Not part of [`oag_title::HudArt::always_on`], because unlike every widget on
/// that list these two are only up when there *is* a next class and a row to put
/// it on. See [`zone_next_row`].
pub(super) const NEXT_CLASS_WIDGETS: [&str; 2] = ["NextSpeedClassBG", "NextSpeedClass"];

/// Where the **next** speed class's bar and name go, as `[x, y]` for each.
///
/// # The authored position is a placeholder, so this reconstructs one
///
/// `zone_hud.xml` writes `<Image name="NextSpeedClassBG">` and its `<Text>` both
/// at `x="0" y="0"` inside `CurrentZonePanel`'s group - which is the *current*
/// row, underneath the bar already there, with the name to the left of that
/// row's own number. `x=0 y=0` is this dialect's "the runtime writes this"
/// idiom, the same one the lock-on reticle uses at `(-960, 540)`
/// ([`oag_title::hud::Sights`]), so the numbers carry no geometry and something
/// has to supply one.
///
/// **What the original does, from the maintainer's play**: an upcoming speed
/// class is named beside **the zone number it starts at**. So the bar sits on
/// that zone's ladder row and slides down as the bands widen - at zone 1 the
/// next bump is zone 2, one row down, which is what the reference frame
/// (a maintainer capture) shows.
///
/// # The rule: the name sits on its row's own line, inset like the current one
///
/// Two frames of the original, at zone 1 and zone 8, and the second is the one
/// that says it plainly. At zone 8 the ladder reads
///
/// ```text
///  8  SUB-RAPIER
///  9
/// 10
/// 11
/// 12  RAPIER
/// 13
/// ```
///
/// `RAPIER` is **level with its own `12`**, one line, the same font and size as
/// the digit beside it - not offset the way `SpeedClass` is offset from the big
/// `ZonePlus0`. So the vertical answer is the row's own `y`, and the horizontal
/// one is the inset `SpeedClass` already has from `ZonePlus0` (66 layout units,
/// which measures at ~39 screen pixels between the digit and the name on that
/// capture, against 42 predicted).
///
/// The bar behind it takes the same row and the panel's own horizontal inset,
/// keeping its authored size - the art is its own, only the anchor is
/// reconstructed.
///
/// **Confidence 80**, up from 72 when only the zone-1 frame existed: that frame
/// put the row-`n` line within six screen pixels of two competing readings and
/// could not separate them, and this one puts a *four-row* gap between the two,
/// where they differ by enough to see. Everything in the rule is read out of the
/// layout; no constant here was chosen to match a picture.
///
/// `None` when there is no next class, or when its row is past `ZonePlus10` -
/// the bottom of the ladder, where the original has nowhere to draw it either.
pub(super) fn zone_next_row(layout: &Layout, readout: &Readout) -> Option<([f32; 2], [f32; 2])> {
    let rows = readout.zone_next_in?;
    let row = layout.label(&format!("ZonePlus{rows}"))?;
    let head = layout.label(CURRENT_ROW_NUMBER)?;
    let panel = layout.sprite(CURRENT_ROW_PANEL)?;
    let class = layout.label(CURRENT_ROW_CLASS)?;
    // Horizontal only: `y` is the row's own line for both, which is what the
    // zone-8 frame shows. `ZonePlus0` and `ZonePlus<n>` are anchored
    // differently - one `middle`, the others `top` - so their raw `y` values are
    // not the same quantity and subtracting them would be a category error as
    // well as the wrong answer.
    Some((
        [panel.rect[0] + row.x - head.x, row.y],
        [class.x + row.x - head.x, row.y],
    ))
}

/// The current row's own number, which the two widgets above are placed
/// against. See [`zone_next_row`].
pub(super) const CURRENT_ROW_NUMBER: &str = "ZonePlus0";
/// The panel behind the current row.
pub(super) const CURRENT_ROW_PANEL: &str = "CurrentZonePanel";
/// The current row's class name.
pub(super) const CURRENT_ROW_CLASS: &str = "SpeedClass";

/// How far ahead of the current zone a `ZonePlus<N>` widget's row is, or `None`
/// for a widget that is not one./// How far ahead of the current zone a `ZonePlus<N>` widget's row is, or `None`
/// for a widget that is not one.
///
/// # The rule is in the name, and the frame reads it back
///
/// HD's Zone layout authors eleven of these down the left-hand column -
/// `ZonePlus0` at the current row and `ZonePlus1`-`ZonePlus10` below it - and
/// nothing but their placeholder strings says what they hold. Those
/// placeholders are `1` through `10`, one per widget, with `ZonePlus0`'s left
/// empty: `N` at rung `N`, which is `zone + N` for a zone counter still at
/// zero.
///
/// **A Zone frame of the running original reads `1` through `11`**
/// (a maintainer capture), with the current row's `1` beside
/// `SUB-VENOM` - zone 1; a second at zone 8 reads `8` through `18`. Confidence
/// **88**: the name, the placeholders and two frames all say `zone + N`, against
/// no disassembly of what writes them.
///
/// # Only the current row is gated on the zone, and the layout is what says so
///
/// The counter is zero from the grid until the first ten-second step, and
/// `Zone`/`Score` are both off for it - a HUD reading `ZONE 0` would be
/// reporting a zone the player is not in yet. An earlier revision extended that
/// to the whole ladder, which left the column blank for the first ten seconds of
/// every run.
///
/// **The authored placeholders are the zone-0 frame, spelled out.** `ZonePlus0`
/// carries no `string` at all and `ZonePlus1`-`ZonePlus10` carry `1` through
/// `10` - which is `zone + N` evaluated at `zone = 0`, with the current row
/// blank. So the disc itself says the rows ahead are numbered before the first
/// zone and the current one is not, and that is the rule rather than a choice
/// made here. It is also a third, independent confirmation of `zone + N`: the
/// shipped strings only line up that way if the arithmetic is right.
fn zone_plus(name: &str) -> Option<u32> {
    name.strip_prefix("ZonePlus")?.parse().ok()
}

/// A widget's `idstring` resolved through the language's table, or `None` when it
/// carries no id and so has no caption to draw.
pub(super) fn caption(label: &Label, strings: &oag_ui::language::StringTable) -> Option<String> {
    label
        .idstring
        .as_deref()
        .map(|id| strings.get_or_id(id).to_string())
}

/// Whether the place, rather than the total time, owns the top-right anchor.
///
/// # Why the total time disappears when a place appears
///
/// **`Arcade_HUD.xml` authors `TotalTime` and `Position` at exactly the same
/// anchor**, inside the same `<Item OffsetX="445" OffsetY="5">`:
///
/// ```text
/// <Text name="TotalTime"><Values scale="1.0" font="HUD" align="right" vertalign="bottom" x="0" y="30" .../>
/// <Text name="Position"> <Values scale="1.0" font="HUD" align="right" vertalign="bottom" x="0" y="30" .../>
/// ```
///
/// Same `x`, same `y`, same font, same scale, same alignment on both axes - so the
/// place's digit lands on the last digit of the time and at most one of the two can
/// be on screen. The captions overlap too: `TotalTimeTxt` is right-aligned to 445
/// and `PositionTxt` to 460, which is inside a `HUDSmall` "TOTAL".
///
/// **Coincidence is this dialect's way of saying "at most one of these is live"** -
/// the precedent is the thirteen weapon icons, every one authored at `x=240 y=35`,
/// of which [`pickup_sprites`] draws the one being carried. Confidence **95**;
/// reproduce with
///
/// ```sh
/// # Doubled backslashes: `just` runs the recipe through a shell, which eats one layer.
/// just wad cat --expand <image>:PSP_GAME/USRDIR/Data.wad 'Data\\XML\\Arcade_HUD.xml'
/// ```
///
/// **And the place is the one that wins, measured on the original.** Confidence
/// **95**, no longer the 55 this comment carried for its first hours: a single
/// race was driven on the real game (PPSSPP under Xvfb, `psp-drive.py menu
/// --single-race`, `pulse-psp-usa`, 2026-08-11) and its top-right corner reads
///
/// ```text
/// pos
/// 8 / 8
/// ```
///
/// on the grid and again fifty seconds into the lap - the place, the separator and
/// the field size, and **no total time anywhere on the screen**. Which is also
/// what the layout implies: `TimeTrial`, `Zone` and `Elimination` carry the total
/// time and no place, so the clock is not homeless without this anchor and the
/// place would be. The recipe is on `docs/reverse-engineering/ppsspp-debugger.md`.
///
/// The choice is per *layout*, not per readout: `Elimination_HUD.xml` has a
/// `TotalTime` and no `Position`, so a race with a field still shows its clock
/// there - which is why this asks the layout and not only the readout.
///
/// **Checks the coincidence itself, not merely that both widgets exist.**
/// 2048's `Arcade_HUD.xml` authors `TotalTime` at `(145, 70)` and `Position`
/// at `(945, 30)` - nowhere near each other - and a Vita3K frame of the
/// running original (`11-load-8.png`, `docs/formats/2048-hud.md`) shows
/// `TOTAL 0.29.76` and `POS 8/8` **at once**. The presence-only version read
/// this as Pulse's own coincident-anchor rule and hid `TotalTime` on every
/// 2048 race with a field, which no frame shows. `PositionTxt`'s own
/// visibility is [`readout.place`] alone, not this function - see its arm in
/// [`text_for`].
pub(super) fn place_owns_the_anchor(layout: &Layout, readout: &Readout) -> bool {
    let Some(position) = layout.label("Position") else {
        return false;
    };
    let Some(total_time) = layout.label("TotalTime") else {
        return false;
    };
    /// A few authoring pixels of slack for float aggregation across nested
    /// `<Item>` offsets - the two anchors this function looks for are either
    /// authored identically (Pulse/HD) or nowhere near each other (2048), so
    /// this is not a tolerance doing real work, just insurance against
    /// `f32` rounding in the composed sum.
    const ANCHOR_EPSILON: f32 = 0.5;
    readout.place > 0
        && (position.x - total_time.x).abs() < ANCHOR_EPSILON
        && (position.y - total_time.y).abs() < ANCHOR_EPSILON
}

/// The widget that draws the speed's unit when the layout has one of its own.
///
/// **`SpeedBarText`'s ` kmh` is Pulse's, and it is authored rather than
/// invented**: all five of Pulse's layouts write the widget's placeholder as
/// `string="0 kmh"`, unit included, and nothing beside it says `km/h` again.
///
/// HD writes the same placeholder - the XML is inherited - and then authors
/// this second widget at `x` ten pixels to its right, `idstring="RC_KMH"`,
/// three-quarter scale, which the language table renders as `KM/H`. Taking the
/// placeholder at its word there puts `0 kmh KM/H` on screen, the unit twice,
/// which is not a thing a shipped layout does.
///
/// So the value keeps the unit only on a layout that does not spell it out
/// separately. **Confidence 75**: the sibling widget is on the disc and its
/// string is in the language table, but the frame this was checked against
/// crops the speed readout off the right edge, so the recovered text has not
/// been read back off the original. It is the same shape of argument
/// [`place_owns_the_anchor`] makes from two coincident anchors.
pub(super) const SPEED_UNIT_WIDGET: &str = "SpeedBarTextKMH";

/// The string id that sibling carries (`KM/H`), by which a skin that leaves it unnamed is found.
const SPEED_UNIT_STRING: &str = "RC_KMH";

/// Everything the HUD needs that does not change from frame to frame.
///
/// Bundled rather than passed as four arguments because the caller assembles it
/// once at race load and holds it for the whole race.
#[derive(Debug, Clone, Copy)]
pub struct Context<'a> {
    /// The parsed layout for this race's mode.
    pub layout: &'a Layout,
    /// The language's string table, for `idstring` captions.
    pub strings: &'a oag_ui::language::StringTable,
    /// Every texture the layout names, packed into one sheet and keyed by the
    /// reference the layout spells. See [`sprite_draw`], which is the only
    /// thing that reads it.
    pub sheet: &'a crate::sprite::Sheet,
    /// How this title's HUD sprites reach the screen. See [`oag_title::HudArt`].
    pub art: &'a oag_title::HudArt,
    /// Line height of the `HUD` font, **as actually loaded**.
    ///
    /// Not the 25 the XML role table implies: if the disc font is missing the
    /// caller falls back to the 5x7 built-in set, whose line height is 8, and
    /// vertical alignment has to follow what is really on screen or every
    /// bottom-aligned value drifts by the difference.
    pub hud_line_height: f32,
    /// Line height of the `HUDSmall` font, as actually loaded.
    pub small_line_height: f32,
    /// Line height of the `Default` font (`pulse_text.fnt`), as actually
    /// loaded. Only the per-craft rows use it - see [`super::kill_tags`].
    pub default_line_height: f32,
    /// Line height of the skin's own face (`2097HUD`, `wo3HUD`), as loaded; the `HUD`
    /// face's again where the skin names none.
    pub skin_line_height: f32,
    /// The skin's own face, for the widths a retro skin's runtime chains widgets by
    /// ([`super::retro`]); `None` chains nothing.
    pub skin_atlas: Option<&'a oag_ui::font::Atlas>,
    /// The `HUD` face's `3`, for a title that centres the Zone score on a string of them
    /// ([`oag_title::ZoneScore::CentredOnThrees`]); `None` leaves it as authored.
    pub template_digit: Option<super::TemplateDigit>,
    /// What a widget with no `BorderColor` outlines its glyphs in.
    ///
    /// 57 of the 84 HUD-font widgets are in that position, and the original draws
    /// an outline on them regardless - see [`BORDER_CONSTANT`].
    pub default_border: [f32; 4],
    /// The `PlrTag` label of the title's `MPTag_HUD.xml`, which gives the multiplayer tags
    /// their face, scale and alignment; `None` where the layout did not load or the title has
    /// none. See [`crate::player_tags`].
    pub tag_label: Option<&'a Label>,
}

/// One frame's worth of HUD, split by which pass draws it.
///
/// Five lists rather than one because a [`crate::render::Renderer`] binds
/// exactly one font atlas, so the four text fonts cannot share a pass. Draw them
/// in field order: sprites, then `HUD`, `HUDSmall`, `Default` and skin text.
///
/// Splitting text across two passes means paint order is no longer strictly the
/// layout's document order *between* fonts. That is safe here because no label
/// overlaps another in any shipped layout - asserted by
/// `no_two_live_labels_overlap` rather than assumed.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Frame {
    /// Bars, backgrounds and icons, in paint order.
    pub sprites: Vec<Draw>,
    /// Text in the `HUD` font: the values.
    pub hud_text: Vec<Draw>,
    /// Text in the `HUDSmall` font: the captions.
    pub small_text: Vec<Draw>,
    /// Text in the `Default` font: the per-craft rows.
    pub default_text: Vec<Draw>,
    /// Text in the skin's own face (`2097HUD`, `wo3HUD`).
    pub skin_text: Vec<Draw>,
    /// For a split screen, where each view's draws start in the four lists, so the
    /// pass can scissor them to the view. Empty for a whole-screen frame, which is
    /// painted unclipped.
    pub spans: Vec<Span>,
    /// The rectangles whose pixels the bloom's bright pass reads at a mask of their own, in
    /// the HUD's grid: the speed bar's fill while a boost runs. See [`super::boost_smear`].
    pub glow: Vec<super::boost_smear::GlowStamp>,
    /// The rectangles, in the HUD's grid, of the sprites the `Dynamic HUD` warp cuts into
    /// columns ([`super::concave::COLUMNED`]): what a bent HUD draws as a strip.
    pub columns: Vec<[f32; 4]>,
}

/// One view's share of a [`Frame`]: its draws run from these indices of the five
/// lists to the next span's, and are clipped to `clip`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Span {
    /// The view's rectangle in the HUD's grid, `[x, y, width, height]`.
    pub clip: [f32; 4],
    /// Where its draws start in [`Frame::sprites`], [`Frame::hud_text`],
    /// [`Frame::small_text`], [`Frame::default_text`] and [`Frame::skin_text`].
    pub start: [usize; 5],
}

impl Frame {
    /// Whether there is nothing at all to draw.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.sprites.is_empty()
            && self.hud_text.is_empty()
            && self.small_text.is_empty()
            && self.default_text.is_empty()
            && self.skin_text.is_empty()
    }

    /// How many quads' worth of work this frame is, for a log line.
    #[must_use]
    pub fn len(&self) -> usize {
        self.sprites.len()
            + self.hud_text.len()
            + self.small_text.len()
            + self.default_text.len()
            + self.skin_text.len()
    }
}

/// Turns a widget's anchored `y` into the top edge the renderer draws text at.
///
/// [`crate::render::Renderer::render`] positions a line by its top edge, and the
/// layout anchors 94 of its 127 text widgets by their bottom or middle instead.
/// Ignoring that puts a bottom-anchored value a whole line below where it belongs:
/// on the lap counter, the difference between sitting on its caption and sitting
/// under the screen edge.
pub(super) fn top_edge(label: &Label, line_height: f32) -> f32 {
    let height = line_height * label.scale;
    match label.vertalign {
        VertAlign::Top => label.y,
        VertAlign::Middle => label.y - height / 2.0,
        VertAlign::Bottom => label.y - height,
    }
}

/// Builds the frame's draw list from a layout and a readout.
///
/// Paint order within each list is the layout's own document order, which is
/// back-to-front - the same rule [`crate::render::Renderer`] applies to every
/// other draw list in the game.
///
/// # An always-on name draws one widget, not every widget with that name
///
/// **HD's `speedlap_hud.xml` authors `BestLapImage` twice** - at `x=70` and
/// `x=355`, same `y`, same size, same source rectangle - where the arcade and
/// time-trial layouts author it once, at `x=70`. The second copy sits in the
/// same fragment as that layout's `GhostParent`/`GhostText`/`GhostTime` group:
/// it is the row a loaded ghost's lap time goes in, and this build loads no
/// ghost.
///
/// Matching by name alone therefore drew both, which put an empty rounded bar
/// beside the `BEST` row. A frame of the running original (`just rpcs3-race`,
/// speed lap, 2026-08-24) has **one** bar there and nothing in the space the
/// second occupies, so the first is the one that is up unconditionally.
///
/// The rule is *first occurrence*, in the layout's own document order, and it
/// is a no-op everywhere else: `BestLapImage` in HD's default-skin speed lap is
/// the only name any composed layout across the three titles authors twice
/// among its own always-on set - the two retro skins' speed-lap layouts author
/// it once - asserted by
/// `an_always_on_name_is_authored_once_bar_the_one_that_is_not` in
/// `crates/raceplay/tests/hd_hud_ground_truth.rs`.
///
/// **Confidence 70.** The frame is one state of one mode, and what the original
/// keys the ghost row on is unread; if the row turns out to be drawn and merely
/// too faint to see at that exposure, this rule is what to revisit.
#[must_use]
pub fn draw_list(cx: &Context<'_>, readout: &Readout) -> Frame {
    list(cx, readout, Sight::Drawn)
}

/// [`draw_list`] without the lock-on reticle, for a caller that places the reticle itself
/// (a split view's, which goes where that view's own sight is): the same frame as
/// [`draw_list`] given the readout with `sight` taken out, without copying the readout.
#[must_use]
pub fn draw_list_without_sight(cx: &Context<'_>, readout: &Readout) -> Frame {
    list(cx, readout, Sight::Left)
}

/// Whether [`list`] draws the readout's lock-on reticle.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Sight {
    Drawn,
    Left,
}

fn list(cx: &Context<'_>, readout: &Readout, sight: Sight) -> Frame {
    if readout.looking_back {
        return super::reverse_view::frame(cx, readout);
    }
    // The kill column is Pulse's alone - see [`oag_title::HudArt::kill_column`] -
    // and so are the message lines, [`oag_title::HudArt::message_slots`].
    let ungated;
    let kill_column = cx.art.kill_column || readout.score_rows;
    let readout = if (kill_column || (readout.kill_tags.is_empty() && readout.kill_target == 0))
        && (cx.art.message_slots
            || (readout.messages.iter().all(Option::is_none) && readout.time_gap.is_none()))
    {
        readout
    } else {
        ungated = Readout {
            kill_tags: if kill_column {
                readout.kill_tags.clone()
            } else {
                Vec::new()
            },
            kill_target: if kill_column { readout.kill_target } else { 0 },
            messages: if cx.art.message_slots {
                readout.messages.clone()
            } else {
                Default::default()
            },
            time_gap: readout.time_gap.clone().filter(|_| cx.art.message_slots),
            ..readout.clone()
        };
        &ungated
    };
    let mut frame = Frame::default();
    let mut stamped: Vec<[f32; 4]> = Vec::new();
    let mut absorbed: Vec<super::boost_smear::GlowStamp> = Vec::new();

    // An always-on name draws **once**, even where the layout authors it twice.
    // See `ONE_WIDGET_PER_NAME`.
    let mut drawn_once: Vec<&str> = Vec::new();
    let hide_panel = super::head_to_head::hides_place_panel(cx, readout);
    for sprite in &cx.layout.sprites {
        if (hide_panel && sprite.name == "PositionPanel")
            || super::dialect_2048::replaced_by_pad_meter(cx.art, &sprite.name, readout)
            || !(cx.art.always_on.contains(&sprite.name.as_str())
                || super::retro::shows(cx, sprite))
            || drawn_once.contains(&sprite.name.as_str())
        {
            continue;
        }
        drawn_once.push(sprite.name.as_str());
        // `EnergyBg`'s critical-threshold tint, 2048 only - see
        // `dialect_2048::energy_bg_tint`. Tried after HD's own runtime
        // mechanism so a title with both never has one silently mask the
        // other; only one of the two ever answers `Some` for a given name.
        let tinted = super::retro::tinted(cx, readout, sprite)
            .or_else(|| super::runtime::tinted(cx, readout, sprite))
            .or_else(|| super::dialect_2048::energy_bg_tint(sprite, readout));
        let fill = super::runtime::shield_fill(cx, readout, sprite);
        let backing = super::runtime::countdown_backing(cx, readout, sprite);
        let sprite = tinted.as_ref().unwrap_or(sprite);
        let tip_dx = super::bar_tip::dx(cx, readout, &sprite.name);
        let marked;
        let sprite = if tip_dx == 0.0 {
            sprite
        } else {
            marked = Sprite {
                rect: [
                    sprite.rect[0] + tip_dx,
                    sprite.rect[1],
                    sprite.rect[2],
                    sprite.rect[3],
                ],
                ..sprite.clone()
            };
            &marked
        };
        // `ShieldBar`'s absorb flash, painted *under* the bar - see
        // `shield_bar::tint`. `None` outside the absorb window.
        let mut flash = None;
        let mut added = None;
        let is_bar = bar_fraction(&sprite.name, readout, cx.art).is_some();
        let drawn = match bar_fraction(&sprite.name, readout, cx.art) {
            // A bar at zero is not drawn at all: a zero-width quad is a
            // degenerate triangle pair, and asking the rasteriser to do nothing
            // is worse than not asking.
            Some(fraction) if fraction <= 0.0 => None,
            Some(fraction) => {
                let tipped = cx
                    .art
                    .bar_tip
                    .is_some_and(|law| law.bars.iter().any(|bar| bar.fill == sprite.name));
                let extra = super::ext_draws::bar_extra(&readout.ext, &sprite.name);
                // A tipped bar's cropped fill ends in the art's pointed tip, so the added
                // share is split off that fill whole.
                // The fill is cropped without its strings and drawn from the widget's own
                // `src`; only a bar with an added share splits a whole copy.
                let mut cropped = if let Some(extra) = extra {
                    let (base, tail) = if tipped {
                        let whole = super::bar_tip::crop(sprite, fraction);
                        super::ext_draws::split_bar(&whole, 1.0, extra)
                    } else {
                        super::ext_draws::split_bar(sprite, fraction, extra)
                    };
                    added = tail.and_then(|tail| sprite_draw(&tail, cx.sheet));
                    base
                } else if let Some(cropped) = super::retro::cropped(cx, sprite, fraction) {
                    cropped
                } else if tipped {
                    super::bar_tip::crop_geometry(sprite, fraction)
                } else {
                    crop_geometry(sprite, fraction)
                };
                // `ShieldBar` alone: confirmed against the digits this
                // function formats, `"%"` and not `"kmh"`. See
                // `shield_bar::tint` for the three rules it applies.
                if sprite.name == "ShieldBar" {
                    flash = super::shield_bar::tint(
                        &mut cropped,
                        &sprite.src,
                        readout,
                        cx.art,
                        cx.sheet,
                    );
                }
                sprite_draw_from(&sprite.src, &cropped, cx.sheet)
            }
            // `EnergyBar`/`EnergyBarDelay`, 2048 only - see
            // `dialect_2048::vertical_bar_fraction`. The frames show `EnergyBar` live as
            // opaque white rather than its authored green at half alpha
            // (`dialect_2048::ENERGY_BAR_RUNTIME_COLOUR`); `EnergyBarDelay` is authored white.
            None => match super::dialect_2048::vertical_bar_fraction(&sprite.name, readout) {
                Some(fraction) if fraction <= 0.0 => None,
                Some(fraction) => {
                    let mut cropped = crop_vertically(sprite, fraction);
                    if let Some(colour) = super::dialect_2048::energy_bar_colour(&sprite.name) {
                        cropped.color = colour;
                    }
                    sprite_draw(&cropped, cx.sheet)
                }
                None => sprite_draw(sprite, cx.sheet),
            },
        };
        let element = super::ext_draws::element_of(&sprite.name);
        let recolour = !sprite.name.ends_with("Bg") && !sprite.name.ends_with("BG");
        let styled = |draw: Draw, recolour: bool| {
            element.map_or(draw.clone(), |element| {
                super::ext_draws::style(&readout.ext, element, recolour, draw)
            })
        };
        frame.sprites.extend(flash.map(|draw| styled(draw, false)));
        if cx
            .art
            .boost_smear
            .is_some_and(|law| law.stamp == sprite.name)
            && let Some(Draw::Sprite { rect, .. }) = &drawn
        {
            stamped.push(*rect);
        }
        if super::concave::COLUMNED.contains(&sprite.name.as_str())
            && let Some(Draw::Sprite { rect, .. }) = &drawn
        {
            frame.columns.push(*rect);
        }
        if let Some(law) = cx.art.absorb_glow.filter(|law| law.fill == sprite.name)
            && readout.shield_absorbing
            && let Some(Draw::Sprite { rect, .. }) = &drawn
        {
            absorbed.push(super::boost_smear::GlowStamp {
                rect: *rect,
                value: law.value,
            });
        }
        // A bar's fill keeps its own alpha, as does the shield fill; every other lit panel scales.
        frame.sprites.extend(
            drawn
                .map(|draw| if is_bar { draw } else { lit_draw(cx, draw) })
                .map(|draw| styled(draw, recolour)),
        );
        frame.sprites.extend(added.map(|draw| styled(draw, false)));
        frame
            .sprites
            .extend(backing.map(|draw| styled(lit_draw(cx, draw), recolour)));
        frame
            .sprites
            .extend(fill.map(|draw| styled(draw, recolour)));
    }
    frame.sprites.extend(
        super::runtime::arc_sprites(cx, readout)
            .into_iter()
            .chain(super::runtime::proximity_sprites(cx, readout))
            .map(|draw| lit_draw(cx, draw)),
    );
    frame.sprites.extend(super::assist::sprites(cx, readout));
    frame.sprites.extend(
        super::score_rows::sprites(cx.layout, readout)
            .iter()
            .filter_map(|sprite| sprite_draw(sprite, cx.sheet))
            .map(|draw| lit_draw(cx, draw)),
    );
    if let Some(line) = &readout.race_line {
        frame.sprites.extend(
            super::race_line::sprites(cx.layout, line)
                .iter()
                .filter_map(|sprite| sprite_draw(sprite, cx.sheet))
                .map(|draw| lit_draw(cx, draw)),
        );
    }

    // A title that draws its gauge as models (Pure) puts it where the always-on bars would be.
    frame
        .sprites
        .extend(super::bar_models::bar_model_draws(cx, readout));

    // The lock-on reticle, over the bars and under the text - it is the only
    // HUD sprite anchored on the *world* rather than on the screen, so it moves
    // across everything else and must not be under it.
    if let Some(sight) = readout.sight.as_ref().filter(|_| sight == Sight::Drawn) {
        frame
            .sprites
            .extend(super::sight_draw::sight_draws(cx, sight));
    }

    // 2048's state-gated fills, over their dim backgrounds - see
    // `dialect_2048::state_sprites` - and the running Shield's drain.
    for sprite in super::dialect_2048::state_sprites(cx.layout, cx.art, readout)
        .into_iter()
        .chain(super::dialect_2048::shield_drain(
            cx.layout, cx.art, readout,
        ))
    {
        frame.sprites.extend(sprite_draw(&sprite, cx.sheet));
    }

    // The radar's dots, over its bowl.
    for sprite in super::radar::dot_sprites(cx.layout, cx.art, readout) {
        frame.sprites.extend(sprite_draw(&sprite, cx.sheet));
    }

    frame.sprites.extend(
        super::dialect_2048::refused_pad(cx.layout, cx.art, readout)
            .and_then(|sprite| sprite_draw(&sprite, cx.sheet)),
    );

    super::pickup::draws(cx, readout, &mut frame.sprites);

    // Zone's next-class bar, which is conditional twice over and so cannot be
    // allow-listed: there has to *be* a next class, and it has to have a row on
    // screen. See `zone_next_row`, which is also what moves it.
    let next_row = zone_next_row(cx.layout, readout);
    if let Some((bar, _)) = next_row
        && let Some(sprite) = cx.layout.sprite(NEXT_CLASS_WIDGETS[0])
    {
        // Its own art and its own size; only the anchor is reconstructed.
        let mut moved = sprite.clone();
        moved.rect[0] = bar[0];
        moved.rect[1] = bar[1];
        frame.sprites.extend(sprite_draw(&moved, cx.sheet));
    }

    frame.sprites.extend(
        super::retro::lap_row_sprites(cx, readout)
            .unwrap_or_else(|| lap_split_sprites(cx, readout)),
    );
    frame.sprites.extend(super::detonator::sprites(cx, readout));
    frame
        .sprites
        .extend(super::zone_battle::sprites(cx, readout));
    frame.sprites.extend(super::zone_medal::sprite(cx, readout));

    // The time gap's icon, tinted as its text is. Up only with a line.
    if let Some(line) = &readout.time_gap
        && line.icon
        && let Some(sprite) = cx.layout.sprite("TimeDiffIcon")
    {
        let mut tinted = sprite.clone();
        tinted.color = line.color;
        frame.sprites.extend(sprite_draw(&tinted, cx.sheet));
    }

    frame.sprites.extend(incoming_warning_sprites(cx, readout));

    // What a message line and the time gap are drawn over, where the layout authors it.
    frame.sprites.extend(super::messages::backing(cx, readout));

    // Decided once for the frame rather than per widget: it is a fact about the
    // layout, the readout and the title together, and two widgets have to agree.
    let place_shown = place_owns_the_anchor(cx.layout, readout)
        || super::time_trial_pace::mode_hides_total_time(cx.art, readout);
    // Likewise a fact about the layout rather than about one widget.
    // The retro skins author the unit as an unnamed `RC_KMH` label beside the value, so the
    // sibling is found by its string as well as by HD's name for it.
    let speed_unit = cx.layout.label(SPEED_UNIT_WIDGET).is_none()
        && !cx
            .layout
            .labels
            .iter()
            .any(|label| label.idstring.as_deref() == Some(SPEED_UNIT_STRING));
    // `speed_unit`'s own pattern: `Position` carries the whole `8/8` only
    // where the layout authors no separate `Position Outof` to put the field
    // size in - see `text_for`'s own doc comment.
    let position_combined = cx.layout.label("Position Outof").is_none();

    // Head2Head's own gap readout replaces the place widgets wholesale.
    let head_to_head = super::head_to_head::draws(cx, readout, &mut frame);

    for label in &cx.layout.labels {
        if !is_screen_positioned(&label.name)
            || (head_to_head && super::head_to_head::owns(&label.name))
        {
            continue;
        }
        let placed = super::retro::placed(cx, readout, label)
            .or_else(|| super::dialect_2048::placed_sub_weapon(cx, readout, label));
        let label = placed.as_ref().unwrap_or(label);
        let tipped = super::retro::text(cx, readout, label)
            .or_else(|| super::bar_tip::text(cx.art, readout, &label.name, speed_unit))
            .or_else(|| super::runtime::countdown_text(cx, readout, &label.name))
            .or_else(|| {
                super::time_trial_pace::ladder_caption(cx.art, readout, &label.name, cx.strings)
            })
            .or_else(|| super::pickup_figures::text(cx.art, readout, label, cx.strings));
        // A score-over-target layout writes its own widgets over every other rule.
        let ruled = super::score_over::text(cx.layout, readout, &label.name, cx.strings);
        let generic = || {
            tipped.or_else(|| {
                text_for(
                    label,
                    readout,
                    cx.strings,
                    TextRules {
                        place_shown,
                        speed_unit,
                        classes: cx.art.zone_speed_classes,
                        shield_percent: cx.art.shield_percent,
                        position_combined,
                        total_precision: if cx.art.total_time_hundredths {
                            Precision::Hundredths
                        } else {
                            Precision::Tenths
                        },
                    },
                )
            })
        };
        let Some(text) = ruled.unwrap_or_else(generic) else {
            continue;
        };
        if text.is_empty() {
            continue;
        }
        // The kill column's rows are drawn at the size the row's own craft
        // gets: the player's larger. Everything downstream reads `label`.
        let scaled;
        let factor = super::score_over::scale(cx.layout, readout, label)
            .or_else(|| super::kill_tags::scale(readout, &label.name))
            .or_else(|| super::xp_popup::scale(readout, &label.name));
        let label = match factor {
            Some(factor) => {
                scaled = Label {
                    scale: label.scale * factor,
                    ..label.clone()
                };
                &scaled
            }
            None => label,
        };
        let line_height = match label.font {
            Font::Small => cx.small_line_height,
            Font::Default => cx.default_line_height,
            Font::Skin => cx.skin_line_height,
            Font::Hud => cx.hud_line_height,
        };
        // The next class's name is the one widget in any layout whose authored
        // position this build overrides, because the layout authors it as a
        // placeholder - `zone_next_row` carries the whole reasoning.
        let placed = next_row.filter(|_| label.name == NEXT_CLASS_WIDGETS[1]);
        let (score_dx, align) = super::zone_score::place(cx, readout, label, &text);
        let draw = Draw::Text {
            x: placed.map_or(
                label.x
                    + lap_one_dx(cx, readout, &label.name)
                    + super::time_trial_pace::trailing_one_dx(cx.art, &label.name, &text)
                    + super::bar_tip::dx(cx, readout, &label.name)
                    + super::zone_battle::dx(cx, readout, label)
                    + score_dx,
                |(_, text)| text[0],
            ),
            // The row's `y` is a **top** edge - every `ZonePlus1`-`ZonePlus10`
            // is `vertalign="top"` - and this label rides that line directly,
            // so it takes it unconverted rather than through `top_edge`.
            y: placed.map_or_else(|| top_edge(label, line_height), |(_, text)| text[1])
                - super::xp_popup::rise(readout, &label.name),
            scale: label.scale,
            color: super::retro::colour(cx, readout, &label.name)
                .or_else(|| super::score_over::colour(cx.layout, readout, &label.name))
                .or_else(|| super::messages::colour(readout, &label.name))
                .or_else(|| super::detonator::colour(readout, &label.name))
                .or_else(|| super::time_gap::colour(readout, &label.name))
                .or_else(|| super::time_trial_pace::time_trial_colour(readout, &label.name))
                .or_else(|| super::runtime::colour(cx, readout, &label.name))
                .map_or_else(
                    || lit_colour(cx, label.color),
                    |colour| lit_colour(cx, colour),
                ),
            // The layout's own `BorderColor`, which is what makes the HUD fonts'
            // baked outline visible as an outline rather than as more glyph. The
            // 57 widgets that name none still get one - the original draws it -
            // from the layout's `HudBGColour`. See `oag_ui::font::Atlas::luma`.
            border: Some(super::messages::fade_border(
                readout,
                &label.name,
                outline_colour(cx, label.border.unwrap_or(cx.default_border)),
            )),
            align,
            text,
            wrap_width: None,
        };
        let draw = match super::ext_draws::element_of(&label.name) {
            Some(element) => super::ext_draws::style(&readout.ext, element, true, draw),
            None => draw,
        };
        let shadow = text_shadow(cx, &draw);
        let list = match label.font {
            Font::Small => &mut frame.small_text,
            Font::Default => &mut frame.default_text,
            Font::Skin => &mut frame.skin_text,
            Font::Hud => &mut frame.hud_text,
        };
        list.extend(shadow.map(|draw| draw.stretched(label.stretch)));
        list.push(draw.stretched(label.stretch));
    }

    super::score_popup::append(&mut frame, cx, readout);
    // The whole HUD, sprites and text alike, slides with the drawn lean on the titles that
    // measured it - see `sway`.
    super::sway::slide(
        &mut frame,
        super::sway::offset(cx.art, readout.steer_lean_follower),
    );
    super::boost_smear::smear(&mut frame, cx.art, cx.layout, readout, &stamped, &absorbed);
    frame
}

/// `border` with its alpha replaced by [`oag_title::HudArt::text_outline_alpha`] where the title
/// has one.
pub(super) fn outline_colour(cx: &Context<'_>, mut border: [f32; 4]) -> [f32; 4] {
    if let Some(outline) = cx.art.text_outline_alpha {
        border[3] = outline.value.alpha();
    }
    border
}

/// `color` with its alpha taken through [`oag_title::HudArt::lit_alpha`]: the original's lit HUD
/// text and sprites carry the authored (or runtime-written) alpha times 0.8 in their vertex colour.
/// Never called for a text outline, a gradient bar or a shield fill, which the capture shows at
/// their own alpha.
pub(super) fn lit_colour(cx: &Context<'_>, mut color: [f32; 4]) -> [f32; 4] {
    if let Some(lit) = cx.art.lit_alpha {
        color[3] = lit.value.apply(color[3]);
    }
    color
}

/// The black twin the original draws under a text string ([`oag_title::HudArt::text_shadow`]): the
/// same string `dx`, `dy` layout units over, in the string's own border colour (`HudBGColour`
/// unless the widget authors one), at that colour's own alpha rather than [`lit_colour`]'s. `None`
/// for a title that draws none.
pub(super) fn text_shadow(cx: &Context<'_>, draw: &Draw) -> Option<Draw> {
    let shadow = cx.art.text_shadow?.value;
    let Draw::Text {
        x,
        y,
        scale,
        border: Some(border),
        align,
        text,
        wrap_width,
        ..
    } = draw
    else {
        return None;
    };
    Some(Draw::Text {
        x: x + shadow.dx as f32,
        y: y + shadow.dy as f32,
        scale: *scale,
        color: *border,
        border: Some(*border),
        align: *align,
        text: text.clone(),
        wrap_width: *wrap_width,
    })
}

/// `draw` with a flat sprite's colour scaled by [`lit_colour`]; a gradient sprite is returned as it is.
pub(super) fn lit_draw(cx: &Context<'_>, draw: Draw) -> Draw {
    match draw {
        Draw::Sprite { rect, uv, color } => Draw::Sprite {
            rect,
            uv,
            color: lit_colour(cx, color),
        },
        Draw::RotatedSprite {
            rect,
            uv,
            color,
            rotation,
        } => Draw::RotatedSprite {
            rect,
            uv,
            color: lit_colour(cx, color),
            rotation,
        },
        other => other,
    }
}

/// How far the lap counter's separator and total move left on lap one
/// ([`oag_title::hud::LapOneShift`]); zero for every other widget, lap and title.
pub(super) fn lap_one_dx(cx: &Context<'_>, readout: &Readout, name: &str) -> f32 {
    match cx.art.lap_one_shift {
        Some(shift) if readout.lap == 1 && readout.laps >= 1 && shift.widgets.contains(&name) => {
            shift.dx as f32
        }
        _ => 0.0,
    }
}

/// One layout sprite as a draw, or `None` for a sprite whose texture the sheet
/// does not hold.
///
/// A widget carrying a `RotationTheta` comes back as
/// [`Draw::RotatedSprite`] rather than [`Draw::Sprite`]. Both spin about the
/// same point - the rectangle's centre - so a `Centred="true"` widget, which
/// [`super::Layout`] has already converted to a top-left corner, still turns
/// about the position the layout authored. See [`Sprite::rotation`].
pub fn sprite_draw(sprite: &Sprite, sheet: &crate::sprite::Sheet) -> Option<Draw> {
    sprite_draw_from(&sprite.src, sprite, sheet)
}

/// [`sprite_draw`] with the sheet entry named by `src` rather than by `sprite.src`: how a
/// sprite cropped without its strings ([`crop_geometry`]) is drawn from its widget's own.
pub(super) fn sprite_draw_from(
    src: &str,
    sprite: &Sprite,
    sheet: &crate::sprite::Sheet,
) -> Option<Draw> {
    let placed = sheet.get(src)?;
    // The texture is packed into a shared sheet, so its own pixel coordinates
    // are offset by wherever the packer put it. The width and height are *not*
    // offset, and may be negative: 26 of HD's sprites author a negative
    // `TxtrWidth` to mirror a patch, and `ui.wgsl` walks the corner from
    // `uv.xy` by `uv.zw`, so a negative one runs backwards and mirrors. See
    // `crate::sprite::Sheet`.
    let (width, height) = if sprite.uv[2] == 0.0 && sprite.uv[3] == 0.0 {
        (placed.width as f32, placed.height as f32)
    } else {
        (sprite.uv[2], sprite.uv[3])
    };
    let uv = placed.sheet_rect([sprite.uv[0], sprite.uv[1], width, height]);
    if let Some([left, right]) = sprite.gradient {
        return Some(Draw::GradientSprite {
            rect: sprite.rect,
            uv,
            left,
            right,
        });
    }
    if sprite.rotation == 0.0 {
        return Some(Draw::Sprite {
            rect: sprite.rect,
            uv,
            color: sprite.color,
        });
    }
    Some(Draw::RotatedSprite {
        rect: sprite.rect,
        uv,
        color: sprite.color,
        rotation: sprite.rotation,
    })
}

/// The lit incoming-weapon warning groups: each one's background and the icon of the weapon that
/// raised it, drawn as the layout authors them (`crate::incoming`), or a mod's own art fitted to
/// the same slot ([`super::pickup::warning_icon_draw`]). A mod's art the sheet lacks lights no
/// group at all, as a pickup's missing icon draws nothing.
fn incoming_warning_sprites(cx: &Context, readout: &Readout) -> Vec<Draw> {
    use super::incoming::Look;
    let shown = &readout.incoming;
    let mut draws = Vec::new();
    for look in [&shown.forward, &shown.rear].into_iter().flatten() {
        let icon = match look {
            Look::Title(icon) => cx
                .layout
                .sprite(icon.widget())
                .and_then(|sprite| sprite_draw(sprite, cx.sheet)),
            Look::Mod { side, src } => super::pickup::warning_icon_draw(cx, src, *side),
        };
        if icon.is_none() && matches!(look, Look::Mod { .. }) {
            continue;
        }
        let background = cx
            .layout
            .sprite(look.side().background())
            .and_then(|sprite| sprite_draw(sprite, cx.sheet));
        draws.extend(background);
        draws.extend(icon);
    }
    draws
}
