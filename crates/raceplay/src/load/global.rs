//! `Data\XML\HandlingStats.xml`: the engine-wide block, and the four numbers a
//! race takes out of it for its own speed class.
//!
//! Split out of [`super`] under the 1,000-line rule in
//! `scripts/check-file-size.py`. A move, with one behaviour change carried in
//! with it: the per-class lookup is keyed on the **name** the disc spells rather
//! than on a position in the four-wide census, so a title whose ladder is
//! not Pulse's reaches its own block. See [`resolve`].

use super::*;

mod pilot_assist;

/// What a race takes out of the engine-wide `<Global>` block.
///
/// Every field has a stated fallback and every fallback is *reported*, because
/// each one is a feature quietly not happening rather than a crash - and a speed
/// pad that does nothing reads as a bug in the force law, which is the wrong
/// place to look for it.
pub(super) struct GlobalTunables {
    /// `<GlobalClass><SpeedupPads/></GlobalClass>` for this race's rung.
    pub(super) pad_tunables: handling::SpeedupPads,
    /// `<Special/>`, of which one attribute is read.
    pub(super) special: handling::Special,
    /// `<GlobalClass><GravityMul airborne/></GlobalClass>`, **identity** when
    /// absent rather than zero: a zero would leave a grounded craft weightless,
    /// which is a broken race and not a degraded one.
    pub(super) class_gravity_scale: f32,
    /// `<StartBoost/>`, or `None` where the file authors none (Pure) or cannot
    /// be read: no launch boost, rather than one on invented numbers.
    pub(super) start_boost: Option<oag_physics::launch::StartBoost>,
    /// `<Zone/>`, on Zone mode only.
    pub(super) zone: Option<handling::Zone>,
    /// `<GlobalClass><WeaponPad refresh_time/></GlobalClass>`.
    pub(super) weapon_pad_refresh: f32,
    /// Both Pilot Assist levels' laws for the player's craft, with their sources
    /// ([`pilot_assist`]).
    pub(super) pilot_assist: oag_physics::pilot_assist::Laws,
    /// `<Collision shipWallCofR>`, or `None` where the file authors none (Pulse, Pure):
    /// the craft-wall restitution then stays the engine's own.
    pub(super) wall_restitution: Option<f32>,
    /// `<Collision shipShipCofR>`, or `None` where the file authors none: where the title's pair
    /// resolver reads it, craft rebound off each other at it.
    pub(super) pair_restitution: Option<f32>,
    /// `<GlobalClass><AIShipKillBalancing/></GlobalClass>` for this race's rung, where the
    /// title's damage code reads it (`crate::ai_kill_floor`).
    pub(super) ai_kill_floor: Option<handling::AiShipKill>,
}

/// Reads one disc's `<Global>` block, reporting why it cannot.
///
/// Three distinct failures, reported as three distinct lines. The decoder was
/// deliberately tightened so an incomplete `<Global>` names the element,
/// attribute or class that is missing rather than returning a zero, and
/// collapsing that into one "unreadable" would throw the whole point away -
/// especially now that `<Zone>` and `<SpeedupPads>` share one result, so a
/// malformed pad block would otherwise be reported as a missing Zone law.
pub(super) fn read(
    archives: &mut oag_assets::Archives,
    report: &mut Vec<String>,
) -> Option<handling::Global> {
    match archives.read_name(handling::GLOBAL_ENTRY) {
        Err(e) => {
            report.push(format!("{}: {e}", handling::GLOBAL_ENTRY));
            None
        }
        Ok(blob) => match handling::global_from_blob(&blob) {
            Err(e) => {
                report.push(format!("{}: {e}", handling::GLOBAL_ENTRY));
                None
            }
            Ok(None) => {
                report.push(format!(
                    "{} carries no <Global> block",
                    handling::GLOBAL_ENTRY
                ));
                None
            }
            Ok(some) => some,
        },
    }
}

/// Resolves the rung `options.class` names, out of `global` (the craft's disc)
/// and `circuit` (the track's). On a single-disc race they are one block.
///
/// The craft's decides how it flies. The circuit's decides only what its pads
/// and damage code do: the weapon-pad refresh and the AI kill floor (ADR-0113).
///
/// # The per-class lookup is by name
///
/// `Global::class_named` answers out of the four arrays for Pulse's rungs and
/// out of `Global::extra` for anything else, so Wipeout Pure's fifth
/// `<GlobalClass name="VECTOR">` is reachable and no title that authors four
/// grows a fifth entry. A rung this file does not author comes back `None` and
/// is **reported** - never filled in from a neighbouring rung, which would be
/// racing on borrowed numbers.
///
/// Every measured disc authors a `VECTOR` block here, Pulse's included, so the
/// presence of one says nothing about whether a title offers the rung. That is
/// decided by the per-team files, via `oag_title::SpeedClasses`.
#[cfg_attr(any(target_os = "psp", target_os = "horizon"), optimize(size))]
#[inline(never)]
pub(super) fn resolve(
    global: Option<&handling::Global>,
    circuit: Option<&handling::Global>,
    options: &Options,
    stats: &handling::Stats,
    title: &oag_title::Title,
    report: &mut Vec<String>,
) -> GlobalTunables {
    let class = global.and_then(|global| global.class_named(&options.class));
    if global.is_some() && class.is_none() {
        report.push(format!(
            "{}: no <GlobalClass name=\"{}\">, so no speed pads, unscaled gravity \
             and no weapon-pad debounce",
            handling::GLOBAL_ENTRY,
            options.class
        ));
    }

    // An absent or unreadable file means no boost and no auto-speed rather than
    // invented numbers. Said out loud, because a speed pad that quietly does
    // nothing reads as a physics bug and gets looked for in the force law.
    let pad_tunables = match class {
        Some((pads, _, _)) => pads,
        None => {
            report.push("speed pads apply no boost this run".to_string());
            handling::SpeedupPads::default()
        }
    };

    // `<Special speedpad_jump>`, out of the same file and with the same fallback
    // reasoning: a zero means the boost simply does not tilt, which is a missing
    // feature rather than a broken race. Reported for the same reason the pad
    // tunables are: a tilt that silently reads zero is indistinguishable from a
    // tilt that is not implemented, and this is the only place the number's
    // journey off the disc is observable.
    let special = global.map(|global| global.special).unwrap_or_default();
    report.push(format!(
        "<Special speedpad_jump>: {} - the boost tilts {:.2} degrees toward the \
         hull's up while the pitch axis is held up",
        special.speedpad_jump,
        special.speedpad_jump.atan().to_degrees()
    ));

    // Named `airborne` in the XML and applied to the *grounded* term; see
    // `oag_tables::handling::GravityMul`, which reads the VFPU pair chain out.
    let class_gravity_scale = match class {
        Some((_, mul, _)) => {
            let scale = mul.airborne;
            report.push(format!(
                "<GravityMul>: grounded gravity scaled by {scale} for the {} class",
                options.class
            ));
            scale
        }
        None => {
            report.push("gravity is unscaled this run".to_string());
            1.0
        }
    };

    // Every mode on the Zone mask runs the auto-speed branch: Detonator with its stage as the
    // count (`docs/ghidra/functions/ps3-hdfury-eu/detonator-speed.md`).
    let zone = if options.mode.on_zone_mask() {
        match global {
            Some(global) => report.push(format!(
                "<Zone>: start {}, increment {} per zone, recharge {}",
                global.zone.start, global.zone.increment, global.zone.recharge
            )),
            None => report.push("this run has no auto-speed".to_string()),
        }
        global.map(|g| g.zone)
    } else {
        None
    };

    // The weapon-pad debounce, out of the same `<GlobalClass>` block as the two
    // above and with the same "absent means the feature is off" fallback. A zero
    // stamp leaves a pad armed on every entry; a craft is then handed a pickup per
    // crossing (the edge in `SimRace::test_weapon_pads`), never one per tick.
    //
    // **Eliminator is a different case on each title.** Pulse stamps
    // `<WeaponPad elimination_refresh_time>`, an order of magnitude shorter than
    // `refresh_time` (`0.05` against `0.55`). HD, 2048 and Omega author `0.15` but
    // never stamp a pad in Eliminator, so the pad stays armed
    // (`docs/gameplay/pickups.md`, "Eliminator and the pads, per title"): the stamp
    // is zero. A title with no second figure (Pure, which has no Eliminator) falls
    // back to the ordinary one.
    let pads_stamp_in_eliminator = title.weapons.pads_stamp_in_eliminator.value;
    let circuit_pad = circuit
        .and_then(|global| global.class_named(&options.class))
        .map(|(_, _, pad)| pad);
    let weapon_pad_refresh = match circuit_pad {
        Some(_) if options.mode == Mode::Eliminator && !pads_stamp_in_eliminator => {
            report.push(
                "<WeaponPad>: this title never stamps a pad in Eliminator, so a pad stays armed"
                    .to_string(),
            );
            0.0
        }
        Some(pad) if options.mode == Mode::Eliminator => {
            pad.elimination_refresh_time.unwrap_or(pad.refresh_time)
        }
        Some(pad) => pad.refresh_time,
        None => 0.0,
    };

    let start_boost =
        global
            .and_then(|global| global.start_boost)
            .map(|b| oag_physics::launch::StartBoost {
                window_start: b.window_start,
                window_end: b.window_end,
                stall_end: b.stall_end,
                overall_duration: b.overall_duration,
                stall_mul: b.stall_mul,
                normal_mul: b.normal_mul,
                boost_mul: b.boost_mul,
                graded: options.mode.grades_launch(),
            });
    report.push(match start_boost {
        Some(b) => format!(
            "<StartBoost>: a launch boost for {} s after GO, graded by when thrust first lands",
            b.overall_duration
        ),
        None => "<StartBoost>: absent, so no launch boost this run".to_string(),
    });

    let wall_restitution = global
        .and_then(|global| global.collision)
        .map(|collision| collision.ship_wall_cof_r);
    report.push(match wall_restitution {
        Some(e) => format!("<Collision shipWallCofR>: a craft rebounds off a wall at {e}"),
        None => format!(
            "<Collision>: absent, so the wall restitution is the engine's {}",
            oag_physics::wall::BODY_RESTITUTION
        ),
    });

    let pair_restitution = global
        .and_then(|global| global.collision)
        .map(|collision| collision.ship_ship_cof_r);
    report.push(match pair_restitution {
        Some(e) => {
            format!("<Collision shipShipCofR>: two craft rebound at {e} where the title reads it")
        }
        None => "<Collision>: absent, so a pair rebounds at the engine's own".to_string(),
    });

    let ai_kill_floor = ai_kill_floor(circuit, title, &options.class, report);

    let ship = stats.class_named(&options.class);
    let pilot_assist = pilot_assist::resolve(global, ship, &options.class, report);

    GlobalTunables {
        pilot_assist,
        pad_tunables,
        special,
        class_gravity_scale,
        start_boost,
        zone,
        weapon_pad_refresh,
        wall_restitution,
        pair_restitution,
        ai_kill_floor,
    }
}

/// The AI kill floor for `class`: the file's numbers where the title's damage code reads
/// them, `None` (said in the report) where it does not or the file authors none.
fn ai_kill_floor(
    global: Option<&handling::Global>,
    title: &oag_title::Title,
    class: &str,
    report: &mut Vec<String>,
) -> Option<handling::AiShipKill> {
    if !title.destroyed.value.ai_kill_floor {
        return None;
    }
    let rule = global.and_then(|global| global.ai_ship_kill_named(class));
    report.push(match rule {
        Some(rule) => format!(
            "<AIShipKillBalancing>: an original-driver opponent under {}% of its pool is destroyed, \
             the floor falling {} per kill, for the {class} class",
            rule.energy, rule.energy_step
        ),
        None => format!(
            "<AIShipKillBalancing>: none for the {class} class, so no AI kill floor this run"
        ),
    });
    rule
}
