//! One hull, plume and nozzle per grid slot, off the player's own disc.
//!
//! Until this module existed every craft on the grid wore the player's hull:
//! `race::load` read one `Ship.vex` and `Scene::new` cloned it eight times, so
//! a race was eight identical ships in one livery and one nozzle position for
//! the whole field.
//!
//! **The hulls are genuinely different models, not one model repainted.**
//! Measured across the eight teams the PSP disc's own plugin definition
//! declares: 845 to 1,497 triangles, 1,273 to 1,650 vertices, radius 6.45 to
//! 7.09. That is worth stating because the *Zone* hull is the other way round -
//! every team's `Zone.vex` decodes to the same 1213 vertices / 1149 triangles /
//! 8 meshes, and only its paint varies (see `oag_title::race::ShipPaths::hull_entry_name`). So a
//! livery here is a model load, and a Zone livery would be a texture swap.
//!
//! # What is recovered and what is ours
//!
//! **The hull paths are the disc's**: `oag_title::race::ShipPaths::hull_entry_name` builds
//! `Data\Ships\<Team>\Ship.vex` from the team id the definition declares, and
//! `PI_TeamModel`'s `location` is a *file stem* (the literal `"ship"`), not a
//! team name - which is the naming trap `HANDOVER.md` records. Nothing here
//! invents a path.
//!
//! **Which team flies which slot is Pulse's own draw**, recovered off
//! `RaceSession_DrawAiRoster` and confirmed live: every team but the player's, shuffled,
//! seven of them racing. [`teams_for_slots`] reproduces it off the race seed
//! where the original reads the wall clock - see [`oag_race::roster`] for what is measured
//! and what is chosen.
//!
//! # Short lists and long ones
//!
//! Both happen, and neither is an error:
//!
//! - **Longer than the grid.** The four Pulse DLC packs each add a team, so a
//!   player with all of them has twelve for eight slots. Seven of the eleven
//!   eligible race, and which seven is the draw's.
//! - **Shorter than the grid.** Wipeout Pure declares its own, a PS2 set may
//!   not carry every hull under the PSP's name, and one team's `Ship.vex` does
//!   not resolve at all on either disc. The list is then cycled, so the field
//!   is as varied as the data allows, and the report says a livery repeated.
//!
//! Every failure is reported and none is silent: a hull that will not load
//! falls back to the player's, and the report names the slot and the reason.
//! Eight identical ships is exactly what a working feature looks like from the
//! outside, which is why the absence has to be legible in the log.

use anyhow::{Context, Result};
use oag_core::math::Vec3;
use oag_mesh::mesh::{self, Model};
use oag_race::Mode;
use oag_vex::vex;

use entry::{boost_entry_name, ps2_texture_set};

mod absorb;
mod arc_anchor;
pub mod engine_light;
pub mod entry;
mod flare;
mod locator_pair;
pub mod own_hull;
pub mod own_shield;
pub use flare::{Scale, Spike};
mod shield;
pub mod ship_debris;
pub mod ship_skin;
pub mod wreck;
pub mod zone_end;
pub mod zone_livery;

pub use shield::cockpit_shield;
use shield::shell;
pub use ship_debris::ShipDebrisModels;
pub use wreck::Wreck;
pub use zone_end::ZoneEndModels;

/// Everything a single grid slot draws that belongs to its team.
#[derive(Debug)]
pub struct Livery {
    /// The team id this slot flies, e.g. `Feisar`. What the report names, and
    /// **not** a display name - see `catalogue`'s "an id is not a name".
    pub team: String,
    /// The hull: `Data\Ships\<Team>\Ship.vex`, or `Zone.vex` in Zone mode.
    pub hull: Model,
    /// The `Engine Flare` locator in this hull's own model space, which is
    /// where this craft's exhaust ribbon and flare are anchored.
    ///
    /// Per team because the hulls differ: mounting eight ribbons on one team's
    /// nozzle put the flare inside the fuselage on some of them.
    pub nozzle: Option<Vec3>,
    /// The `Engine Flare` locator's Z axis in the same space as [`Self::nozzle`] (row 2 of its
    /// matrix, the `0.75` hull scale still on it), when the hull has one.
    pub nozzle_axis: Option<Vec3>,
    /// The `Ship Muzzle` locator in this hull's own model space: the weapon node a
    /// charging Plasma's head is parented to. Per team; Assegai's is `(0, 0, 5.653)`
    /// (`docs/ghidra/functions/psp-pulse-usa/plasma.md`, "the head's matrix and node").
    pub muzzle: Option<Vec3>,
    /// The additive plume a speed pad reveals, `shipboost.vex` beside the hull.
    ///
    /// **On Wipeout HD this is the `EF_Boost` group of the flare model**, not a
    /// file of its own - HD ships no `shipboost.vex` and the plume is a subtree
    /// of `engineflare.vex`. See [`flare::per_team`].
    pub boost: Option<Model>,
    /// The always-on engine flame, for a title that authors one as a model.
    ///
    /// `None` on Pulse, Pure and the PS2 port, whose flare is a sprite the
    /// exhaust pipeline draws rather than geometry - see
    /// [`oag_title::flare::Flare`].
    pub flare: Option<Model>,
    /// The five spike shapes of that flare, each split out of its group for
    /// its own per-frame flicker scale. Empty where the title authors none.
    pub flare_spikes: Vec<Spike>,
    /// Where the flare model's `EF_Main` and `EF_Boost` groups sit in this
    /// hull's model space, and so what each group's length scale is about. The
    /// `engineflare.vex` authors them, ahead of the [`Self::nozzle`] locator;
    /// see [`flare::per_team`]. `None` where the title authors no flare model.
    pub flare_origins: FlareOrigins,
    /// The additive shell a fired Shield pickup raises,
    /// `shipshield.vex` beside the hull - or `Data\Weapons\shield.vex` on a
    /// source that carries no per-team one, which is every Pure source.
    ///
    /// Per team for the reason [`Self::boost`] is, and more so: the shell is
    /// modelled to the hull it wraps, so one team's around another's would sit
    /// inside the fuselage in places and outside it in others. See
    /// [`crate::race::shield_entry_names`].
    pub shield: Option<Model>,
    /// The `ShieldColour` the shell's own material authors: the colour the
    /// raised shield settles to. `None` where the shell is not an `.rcsmodel`
    /// (the PSP and PS2 shells carry no such parameter) or has no shell.
    pub shield_colour: Option<[f32; 4]>,
    /// The `Ship Collision Fx` locators in this hull's own model space, the
    /// spark anchors the original picks the nearest of.
    ///
    /// Per team for the same reason [`Self::nozzle`] is: the hulls are
    /// different models, so a locator set belongs to the one it was authored
    /// on.
    pub collision_fx: Vec<SparkAnchor>,
    /// Wipeout HD's `absorb` locators, model space, where its absorb burst
    /// plays - empty on every source that has no such class. See [`absorb`].
    pub absorb: Vec<Vec3>,
    /// The hull redrawn under `absorb_surface.mip` for the second after an
    /// absorb - see [`absorb::overlay`]. `None` wherever it is not built.
    pub absorb_overlay: Option<Model>,
    /// The same under [`absorb::LEACH`], while this craft's LeachBeam pulses.
    pub leach_overlay: Option<Model>,
    /// The hull's `0x2000` extra pass - the environment-mapped second texture
    /// drawn over it every frame; see `oag_render::shine`. `None` wherever
    /// it is not built.
    pub shine: Option<Model>,
    /// What the craft becomes once it has blown up, `shipwreck.vex` - see
    /// [`wreck`]. `None` wherever the source ships none or the title's wreck is
    /// not measured. **No extra pass**: the wreck's mesh words carry no `0x2000`.
    pub wreck: Option<Wreck>,
    /// The Zone end's shell and debris, on the one craft a Zone race draws it for (the player's
    /// slot); `None` everywhere else. Set by the race's loader, which knows the title's
    /// [`oag_title::destroyed::ZoneEnd`] - see [`zone_end`].
    pub zone_end: Option<std::sync::Arc<ZoneEndModels>>,
    /// The pieces an ordinary craft breaks into, race-wide and carried by the player's slot like
    /// [`Self::zone_end`]; `None` where the title throws none or they did not load - see
    /// [`ship_debris`].
    pub ship_debris: Option<std::sync::Arc<ShipDebrisModels>>,
    /// HD's `AbsorbEffect` shell - see [`absorb::shell`]. `None` elsewhere.
    pub absorb_shell: Option<Model>,
    /// The plume's own authored texture-transform animation.
    ///
    /// **Per team, and this is not a formality.** Eight per-team plumes sampled
    /// through one team's keyframes is the kind of wrong that renders
    /// plausibly. Every team read so far carries the identical track, which
    /// makes it *currently* invisible and is not a reason to share one.
    pub boost_uv: Option<vex::TexTransform>,
    /// Wipeout HD's engine light: `EngineLightData.xml` and the flare
    /// locator's axis, or `None` on every title that authors neither. See
    /// [`engine_light::load`].
    pub engine_light: Option<engine_light::EngineLight>,
    /// Wipeout HD's `cannon_flash` locators, model space, `[left, right]` -
    /// both `None` on every source that authors none. See [`locator_pair`].
    pub cannon_flash: [Option<oag_core::math::Mat4>; 2],
    /// Wipeout HD's `wingtip` locators (`wingtip_left`, `wingtip_right`), model space,
    /// `[left, right]` - both `None` on every source that authors none. See [`locator_pair`].
    pub wingtip: [Option<oag_core::math::Mat4>; 2],
    /// The `arc_anchor_point` locator the magstrip arc wake hangs on, model
    /// space. `None` where the hull authors none. See [`arc_anchor`].
    pub arc_anchor: Option<oag_core::math::Mat4>,
}

/// One `Ship Collision Fx` locator, in its hull's own model space: where a
/// spark burst spawns, and which way its authored `+Y` points.
///
/// Both fields come off the same 4x4 payload
/// [`oag_vex::vex::class_world_transforms`] decodes - `position` is the
/// matrix's row 3, `up` its row 1 (see `oag_vex::vex::transform`'s own doc
/// comment for the row convention). Composing `up` with the hull's own live
/// matrix, the way `position` already is every tick, is what lets a burst's
/// spray direction follow a banking craft instead of assuming world up -
/// see `oag_fx::psys::System::advance`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SparkAnchor {
    /// The locator's own position, model space.
    pub position: Vec3,
    /// The locator's authored `+Y` axis, model space. `(0, 1, 0)` on every
    /// locator measured so far - see `docs/formats/pob.md`'s "the authored
    /// emitter-node frame" section - but read from the file rather than
    /// assumed, so a hull whose locator is not a pure translation is still
    /// played correctly rather than silently flattened to world up.
    pub up: Vec3,
}

/// The per-race context [`load`]/[`one`] need beyond the team list, the
/// archives and the report - grouped so neither function's own parameter
/// list grows past `clippy::too_many_arguments` every time a title fact
/// joins it.
#[derive(Debug, Clone, Copy)]
pub struct LoadContext<'a> {
    /// Where a team's hull, plume, shield and handling stats resolve - see
    /// [`oag_title::RaceDefaults::ships_for`].
    pub race: &'a oag_title::RaceDefaults,
    /// Which mode's rules the race runs under - selects `ShipPaths::hull_entry_name`'s
    /// Zone/non-Zone branch.
    pub mode: Mode,
    /// This title's own engine-flare mechanism - geometry, a sprite, or
    /// unread. See [`oag_title::flare::Flare`].
    pub flare: &'a oag_title::flare::Flare,
    /// Whether to build the absorb hull overlay - the titles whose `Looks::hull_overlay` rule
    /// applies (Pulse, Pure), and only while `oag_fx::hull_overlay::DRAWN` says so. See
    /// [`absorb::overlay`].
    pub hull_overlay: bool,
    /// Whether to build the LeachBeam hull overlay too - on where the title has a LeachBeam and
    /// [`Self::hull_overlay`] is: Pure draws the absorb overlay and ships no `leachbeam_surface.mip`.
    pub leach_overlay: bool,
    /// Whether to build the hull's extra pass - Pulse's alone, and only while
    /// `oag_render::shine::DRAWN` says so. See `oag_render::shine`.
    pub hull_shine: bool,
    /// Whether to load each team's `shipwreck.vex` - Pulse on a PSP disc alone,
    /// the one source its swap trigger and its flags were read and captured on.
    /// See [`wreck`].
    pub hull_wreck: bool,
    /// Whether to load HD's absorb shell. See [`absorb::shell`].
    pub absorb_shell: bool,
    /// Whether the shield shell is our own, built off the hull, instead of the one the disc
    /// authors (`graphics.own_shield`, on a title whose `Looks::own_shield` offers it). See
    /// [`own_shield::shell`].
    pub own_shield: bool,
    /// Each craft's Zone livery name, `(team id, name)`, off the plugin
    /// definition's `PI_TeamModel name="zone"` - empty outside Zone and for a
    /// title that authors none. See `zone_livery`.
    pub zone_liveries: &'a [(String, String)],
    /// Each craft's Eliminator skin, `(team id, archive entry)`: the `PI_ModelSkin` named by
    /// [`oag_title::RaceDefaults::eliminator_skin`], resolved per team. Empty outside an
    /// Eliminator race and for a title that forces none. See [`forced_paint`].
    pub forced_skins: &'a [(String, String)],
    /// The hull stem the circuit forces on every craft, the player's pick included: the
    /// `PI_Track` type's own ([`oag_title::RaceDefaults::hull_by_track_type`]). `None` flies each
    /// slot's own.
    pub circuit_hull: Option<&'static str>,
    /// The livery folder the player's craft (slot 0) is painted from in place of its own. See
    /// [`LiveryFolder`]. `None` keeps the hull's own. A seated person's is in their [`Paint`].
    pub player_livery: Option<LiveryFolder<'a>>,
    /// What the race's scene target stores, which the hull's baked colours are encoded for.
    pub store: oag_display::scene_store::SceneStore,
}

/// A craft painted from another livery folder of its own directory: Wipeout HD/Fury's and
/// Omega's `PI_TeamModel` `texturelocation` (`SKIN1` is Feisar in `livery2`, `normal` in
/// `livery1`). Every texture the hull names under [`Self::own`] is read from [`Self::worn`]
/// instead, the same path substitution the Zone livery makes (`zone_livery`). The census that
/// makes this a folder swap: every texture a Feisar hull names in `livery1` is shipped under
/// `livery2`..`livery4` too, on HD's PS3 disc and on Omega (`docs/formats/race-setup.md`,
/// "HD-era model unlocks"). A texture the worn folder does not hold draws nothing and is reported:
/// the own folder's would be another livery's paint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LiveryFolder<'a> {
    /// The folder the hull's materials name (the directory's own model's `texturelocation`).
    pub own: &'a str,
    /// The folder the picked model is painted from.
    pub worn: &'a str,
    /// Whether a texture the worn folder lacks is read from the own folder instead: the Zone
    /// hull's livery does (the own folder holds its default skin), a model's livery does not
    /// (the own folder's texture is another livery's paint).
    pub fall_back: bool,
}

impl LiveryFolder<'_> {
    /// The archive path a texture request becomes, or `None` when `path` is not under
    /// [`Self::own`] and is read as asked. The rule a race's hull build applies, for a caller that
    /// builds a hull of its own (a front-end preview).
    #[must_use]
    pub fn rewrite(&self, path: &str) -> Option<String> {
        let lower = path.to_ascii_lowercase().replace('\\', "/");
        let from = format!("/{}/", self.own.to_ascii_lowercase());
        lower
            .contains(&from)
            .then(|| lower.replacen(&from, &format!("/{}/", self.worn.to_ascii_lowercase()), 1))
    }
}

/// A hull file and a paint job picked for one craft.
///
/// What a person seated at a slot picked on Ship Select, borrowed from the
/// caller: [`load`] takes one per seated slot after the first. Two slots share one loaded
/// craft only when team and all of this match.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Paint<'a> {
    /// The hull stem override, `ShipPaths::hull_entry_name`'s own.
    pub hull_variant: Option<&'a str>,
    /// A `PI_ModelSkin`'s archive entry, already resolved by [`ship_skin::resolve`].
    pub skin: Option<&'a str>,
    /// The [`LiveryFolder`] the hull is painted from. Slot 0's is
    /// [`LoadContext::player_livery`].
    pub livery: Option<LiveryFolder<'a>>,
}

/// The paint an Eliminator race gives `team`: the plain hull and the title's forced skin, whatever
/// the player picked. `Ship_LoadModel`'s `case 8`/`case 0x12` builds `%s\Ship.vex` and applies the
/// `Eliminator` skin with no unlock check ([`oag_title::RaceDefaults::eliminator_skin`]). A team
/// with no entry in `forced_skins` keeps the plain paint rather than a skin the disc does not name.
fn forced_paint<'a>(forced_skins: &'a [(String, String)], team: &str) -> Paint<'a> {
    Paint {
        hull_variant: None,
        skin: forced_skins
            .iter()
            .find(|(id, _)| id == team)
            .map(|(_, entry)| entry.as_str()),
        livery: None,
    }
}

/// Loads one [`Livery`] per entry of `teams`, in that order.
///
/// Each distinct team is read once however many slots fly it, because a
/// twelve-team field on an eight-slot grid is the *long* case and the short one
/// repeats - see the module docs.
///
/// # Errors
///
/// Only if the **first** team's hull cannot be read or built. That one is the
/// player's, and a race with no hull for the player is not a race; every other
/// failure falls back to slot 0's hull and says so in `report`.
///
/// `hull_variant` is `ShipPaths::hull_entry_name`'s own override, applied
/// to **slot 0**, plus each slot `seats` names: it is the RACE page's own pick
/// for a person's craft, and nothing offers an opponent a choice of their own -
/// see `oag_title::race::HullVariant`'s doc comment for why there is no unlock
/// model behind it either. `seats[i]` is slot `i + 1`'s, for a split screen
/// whose second and later people each picked their own craft; empty is every
/// race that has one person.
///
/// The player's `hull_variant` also reaches **every** slot's shield shell, as
/// `team_model`: the original's `ShipShield_Construct` reads the `FE_TeamModel`
/// registry value itself, so a Concept player's field all raises `extrashield`.
/// See [`crate::race::shield_entry_names`].
///
/// `skin` is the *other* half of that axis and lands on slot 0 (and a seated
/// slot) for the same reason: a `PI_ModelSkin`'s own `.dat`, already resolved to an archive entry
/// by [`ship_skin::resolve`], repainting the hull this slot just built. **Which
/// skin a race flies is chosen, not measured** - see that module's own docs
/// for what the original appears to do instead and what would settle it.
pub fn load(
    archives: &mut oag_assets::Archives,
    teams: &[String],
    ctx: &LoadContext,
    hull_variant: Option<&str>,
    skin: Option<&str>,
    seats: &[Paint<'_>],
    report: &mut Vec<String>,
) -> Result<Vec<Livery>> {
    let forced = ctx.mode == Mode::Eliminator && ctx.race.eliminator_skin.is_some();
    let hull_variant = hull_variant.filter(|_| !forced);
    let paint_of = |slot: usize, team: &str| -> Paint<'_> {
        if forced {
            return forced_paint(ctx.forced_skins, team);
        }
        match slot {
            0 => Paint {
                hull_variant,
                skin,
                livery: ctx.player_livery,
            },
            _ => seats.get(slot - 1).copied().unwrap_or_default(),
        }
    };
    let mut out: Vec<Livery> = Vec::with_capacity(teams.len());
    // Our own shield's shells are built after the grid, all at once: the slots whose hull is
    // waiting for one, and the slots that wear another slot's craft and so its shell.
    let mut waiting: Vec<(usize, Vec<u8>)> = Vec::new();
    let mut wearing: Vec<(usize, usize)> = Vec::new();
    for (slot, team) in teams.iter().enumerate() {
        let paint = paint_of(slot, team);
        let seated = (1..=seats.len()).contains(&slot);
        // Already loaded for an earlier slot: clone rather than re-read, which
        // is what makes a repeated livery cost nothing. Never true for slot 0
        // itself, so a variant pick can only ever land once, on the player. A
        // seated person's craft clones only a craft painted exactly as theirs,
        // and an opponent never clones a seated person's.
        let source = out.iter().enumerate().position(|(index, other)| {
            let other_seated = (1..=seats.len()).contains(&index);
            other.team == *team
                && if seated {
                    paint_of(index, &other.team) == paint
                } else {
                    !other_seated
                }
        });
        if let Some(first) = source {
            let source = &out[first];
            let livery = Livery {
                zone_end: None,
                ship_debris: None,
                team: team.clone(),
                hull: source.hull.clone(),
                nozzle: source.nozzle,
                nozzle_axis: source.nozzle_axis,
                muzzle: source.muzzle,
                collision_fx: source.collision_fx.clone(),
                absorb: source.absorb.clone(),
                absorb_overlay: source.absorb_overlay.clone(),
                leach_overlay: source.leach_overlay.clone(),
                shine: source.shine.clone(),
                wreck: source.wreck.clone(),
                absorb_shell: source.absorb_shell.clone(),
                boost: source.boost.clone(),
                boost_uv: source.boost_uv.clone(),
                flare: source.flare.clone(),
                flare_spikes: source.flare_spikes.clone(),
                flare_origins: source.flare_origins,
                shield: source.shield.clone(),
                shield_colour: source.shield_colour,
                engine_light: source.engine_light,
                cannon_flash: source.cannon_flash,
                wingtip: source.wingtip,
                arc_anchor: source.arc_anchor,
            };
            report.push(format!(
                "slot {slot}: {team}, the same livery as slot {first} - the source declares \
                 fewer teams than the grid has slots"
            ));
            wearing.push((slot, first));
            out.push(livery);
            continue;
        }

        match one(
            archives,
            team,
            ctx.race.ships_for(team),
            ctx,
            (paint.hull_variant, hull_variant),
            (paint.skin, paint.livery),
            report,
        ) {
            Ok((livery, hull_file)) => {
                waiting.extend(hull_file.map(|blob| (slot, blob)));
                out.push(livery);
            }
            Err(error) if slot == 0 => return Err(error),
            Err(error) => {
                // Never silent: eight identical ships is what a working feature
                // looks like from the outside.
                report.push(format!(
                    "slot {slot}: {team} has no usable hull ({error}) - it wears slot 0's instead"
                ));
                wearing.push((slot, 0));
                let player = &out[0];
                out.push(Livery {
                    zone_end: None,
                    ship_debris: None,
                    team: player.team.clone(),
                    hull: player.hull.clone(),
                    nozzle: player.nozzle,
                    nozzle_axis: player.nozzle_axis,
                    muzzle: player.muzzle,
                    collision_fx: player.collision_fx.clone(),
                    absorb: player.absorb.clone(),
                    absorb_overlay: player.absorb_overlay.clone(),
                    leach_overlay: player.leach_overlay.clone(),
                    shine: player.shine.clone(),
                    wreck: player.wreck.clone(),
                    absorb_shell: player.absorb_shell.clone(),
                    boost: player.boost.clone(),
                    boost_uv: player.boost_uv.clone(),
                    flare: player.flare.clone(),
                    flare_spikes: player.flare_spikes.clone(),
                    flare_origins: player.flare_origins,
                    shield: player.shield.clone(),
                    shield_colour: player.shield_colour,
                    engine_light: player.engine_light,
                    cannon_flash: player.cannon_flash,
                    wingtip: player.wingtip,
                    arc_anchor: player.arc_anchor,
                });
            }
        }
    }
    own_shield::raise(&mut out, &waiting, report);
    if ctx.own_shield {
        for (slot, from) in wearing {
            out[slot].shield = out[from].shield.clone();
        }
    }
    Ok(out)
}

/// Where a team's flare groups sit in its hull's model space: the point each
/// group's model is baked at, which its scale is about.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FlareOrigins {
    /// `EF_Main`.
    pub always: Option<Vec3>,
    /// `EF_Boost`.
    pub boost: Option<Vec3>,
}

/// One team's hull, nozzle and plume.
///
/// `(hull_variant, team_model)`: the hull stem this slot flies, and the
/// player's own, which names every craft's shield shell.
///
/// The second value is the hull's `.vex` where the craft is waiting for [`own_shield::raise`] to
/// build its shell.
fn one(
    archives: &mut oag_assets::Archives,
    team: &str,
    ships: oag_title::race::ShipPaths,
    ctx: &LoadContext,
    (hull_variant, team_model): (Option<&str>, Option<&str>),
    (skin, livery): (Option<&str>, Option<LiveryFolder>),
    report: &mut Vec<String>,
) -> Result<(Livery, Option<Vec<u8>>)> {
    let hull_name = ships.hull_entry_name(
        team,
        entry::own_craft(ships, ctx.mode),
        ctx.circuit_hull.or(hull_variant),
    );
    let blob = archives
        .read_name(&hull_name)
        .with_context(|| format!("reading {hull_name}"))?;
    // **A PS3 hull's geometry is in the `.rcsmodel` beside it**, so it is read
    // from the pair: textured, with the file's own vertex normals where it
    // authors them (Zone's hull reads 42,919); see `oag_mesh::mesh::rcs` for
    // what is decoded and what is not. A source
    // with no sibling draws nothing and says so rather than substituting
    // anything.
    if oag_vex::vex::geometry_is_external(&blob) {
        let worn = livery.filter(|_| entry::own_craft(ships, ctx.mode).is_none());
        let sibling = mesh::rcs::sibling_name(&hull_name);
        let geometry = sibling.as_deref().and_then(|s| archives.read_name(s).ok());
        // **A sibling that will not decode is the same outcome as no sibling**,
        // and it is Wipeout 2048 that made the distinction matter: it ships a
        // `.rcsmodel` for every craft and the container is not HD's, so this
        // used to be a hard error that stopped the race rather than a craft
        // that does not draw. Which of the two happened is in the report,
        // because they need different work to fix.
        let built = match geometry {
            None => Err(format!(
                "{hull_name}: a .vex with external geometry and no .rcsmodel beside it"
            )),
            // 2048's container is a different file under the same extension
            // and needs no `.vex` at all - see `oag_mesh::mesh::rcs::psp2`.
            Some(geometry) => {
                let zone = zone_livery::swap(ships, ctx.mode, ctx.zone_liveries, team, report);
                let mut textures =
                    zone_livery::Reads::new(zone.or(worn)).named(entry::craft_label(ctx.mode));
                let built = if mesh::rcs::psp2::is_psp2(&geometry) {
                    mesh::rcs::psp2::build(&hull_name, &geometry, None, &mut |path| {
                        textures.read(archives, path)
                    })
                    .map(|(mut model, built)| {
                        model.seat_flaps_on_vex(&blob);
                        (model, built.describe())
                    })
                } else {
                    mesh::rcs::build(
                        &hull_name,
                        &blob,
                        &geometry,
                        &mut |path| textures.read(archives, path),
                        ctx.store,
                        |c| c.mesh,
                    )
                    .map(|(model, built)| (model, built.describe()))
                }
                .map_err(|error| format!("{hull_name}: {error:#}"));
                if let Some(line) = textures.describe(team) {
                    report.push(line);
                }
                built
            }
        };
        let (hull, built) = match built {
            Ok(pair) => pair,
            Err(why) => {
                report.push(format!(
                    "{why} - nothing draws for this craft, and the race still runs"
                ));
                let none = Livery {
                    zone_end: None,
                    ship_debris: None,
                    team: team.to_string(),
                    hull: mesh::Model::none(&hull_name),
                    nozzle: None,
                    nozzle_axis: None,
                    muzzle: None,
                    collision_fx: Vec::new(),
                    absorb: Vec::new(),
                    absorb_overlay: None,
                    leach_overlay: None,
                    shine: None,
                    wreck: None,
                    absorb_shell: None,
                    boost: None,
                    boost_uv: None,
                    flare: None,
                    flare_spikes: Vec::new(),
                    flare_origins: FlareOrigins::default(),
                    shield: None,
                    shield_colour: None,
                    engine_light: None,
                    cannon_flash: [None, None],
                    wingtip: [None, None],
                    arc_anchor: None,
                };
                return Ok((none, None));
            }
        };
        report.push(format!("{hull_name}: {built}"));
        // **No skin on this branch, and that is not a gap.** A `.dat` is a
        // paletted 4bpp swap onto a `\TEXTUREn.TGA` slot, which is the PSP
        // pipeline; HD and 2048 carry no such file and name no
        // `PI_ModelSkin` at all. A caller that asked for one on a PS3 or Vita
        // source hears so rather than getting silence.
        if let Some(skin) = skin {
            report.push(format!(
                "{skin}: a ship skin is a PSP-pipeline texture swap and {hull_name} takes its                  geometry from a .rcsmodel - the craft keeps its own paint"
            ));
        }
        let (nozzle, nozzle_axis, collision_fx) = locators(archives, &hull_name, &blob, report);
        let absorb = absorb::locators(archives, &hull_name, &blob, report);
        let cannon_flash = locator_pair::locators(
            locator_pair::CANNON_FLASH,
            archives,
            &hull_name,
            &blob,
            report,
        );
        let wingtip =
            locator_pair::locators(locator_pair::WINGTIP, archives, &hull_name, &blob, report);
        let arc_anchor = arc_anchor::locator(archives, &hull_name, &blob, report);
        let (light_dir, light_team) = entry::model_directory_with(
            archives,
            ships,
            team,
            entry::light_craft(ships, ctx.mode),
            oag_tables::enginelight::entry_name_in,
            report,
        );
        let engine_light = engine_light::load(
            archives,
            light_team,
            light_dir,
            ships.dir,
            ctx.flare,
            nozzle_axis,
            report,
        );
        // **The plume comes from here too on this title.** HD ships no
        // `shipboost.vex`; `EF_Boost` inside the flare model is what a speed
        // pad reveals, so both halves come out of one load. See
        // `flare::per_team`.
        let lit = authored_flare(archives, team, ships, ctx, nozzle, report);
        // A Detonator craft raises no shield: `Ship_ReloadModelForSkin` skips
        // `ShipShield_Construct` in mode `0xe`, and the folder's `shipshield` is the outline
        // placeholder (`detonator-hull.md`, "The hull", 82).
        let shield = if ctx.mode == Mode::Detonator && ships.detonator.is_some() {
            report.push(format!(
                "{team}: a Detonator craft raises no shield - the folder's shipshield is not loaded"
            ));
            None
        } else {
            // Authored about its hull like the flare: the Zone directory's
            // own shell where it ships one.
            let (shell_dir, shell_team) = entry::model_directory_with(
                archives,
                ships,
                team,
                entry::own_craft(ships, ctx.mode),
                |dir, team| entry::stem_entry_name(dir, team, entry::SHIELD_STEM),
                report,
            );
            shell(
                archives, shell_team, shell_dir, team_model, ctx.store, report,
            )
        };
        let livery = Livery {
            zone_end: None,
            ship_debris: None,
            team: team.to_string(),
            nozzle,
            nozzle_axis,
            muzzle: vex::ship_muzzle(&blob).map(Vec3::from),
            collision_fx,
            absorb,
            absorb_overlay: None,
            leach_overlay: None,
            shine: None,
            // Not drawn for a shared Zone hull: modes 6 and 14 hide the model and play their own
            // sequence (`zone_end`).
            wreck: if ctx.hull_wreck && (ctx.mode != Mode::Zone || ships.zone.flies_the_pick()) {
                let paint = ships
                    .zone
                    .flies_the_pick()
                    .then(|| zone_livery::swap(ships, ctx.mode, ctx.zone_liveries, team, report))
                    .flatten()
                    .or(worn);
                wreck::load(archives, team, ships, ctx.mode, ctx.store, paint, report)
            } else {
                None
            },
            absorb_shell: {
                let (absorb_dir, absorb_team) = entry::model_directory_with(
                    archives,
                    ships,
                    team,
                    entry::own_craft(ships, ctx.mode),
                    |dir, team| entry::stem_entry_name(dir, team, absorb::SHELL_STEM),
                    report,
                );
                absorb::shell(
                    archives,
                    absorb_team,
                    absorb_dir,
                    ctx.absorb_shell,
                    ctx.store,
                    report,
                )
            },
            hull,
            boost: lit.boost,
            flare: lit.always,
            flare_spikes: lit.spikes,
            flare_origins: FlareOrigins {
                always: lit.always_origin,
                boost: lit.boost_origin,
            },
            boost_uv: None,
            // **The shell is loaded on PS3 too**, unlike the plume: HD carries a
            // per-team `shipshield.vex` with its geometry in the `.rcsmodel`
            // beside it, under the same stem Pulse uses, for all eight teams and
            // Zone. `shell` takes the same external-geometry branch this hull
            // just took. See `crate::race::shield_entry_names`.
            shield_colour: shield.as_ref().and_then(|(_, colour)| *colour),
            shield: shield.map(|(model, _)| model),
            engine_light,
            cannon_flash,
            wingtip,
            arc_anchor,
        };
        return Ok((livery, None));
    }
    let mut hull = mesh::build_with_textures(&hull_name, &blob, None)?;
    // The PS2 signature: `Texture` nodes exist (the model wants textures) but
    // every one is missing (its embedded block was empty). Only then is the
    // directory-position heuristic worth trying - see `ps2_texture_set`.
    if !hull.textures.is_empty()
        && hull.textures.iter().all(Option::is_none)
        && let Some(external) = ps2_texture_set(archives, &hull_name)
    {
        hull = mesh::build_with_textures(&hull_name, &blob, Some(&external))?;
    }
    // **After the PS2 rebuild above, never before it.** That branch replaces
    // `hull` wholesale, so a skin applied earlier would be thrown away with
    // the model it was painted onto.
    if let Some(skin) = skin {
        ship_skin::apply(archives, skin, &hull_name, &mut hull, report);
    }
    // Before every model built off the hull below (its shield, overlays and shine pass).
    let own = own_hull::for_host(archives, ships, ctx.mode, &hull_name, &blob)
        .filter(|own| own_hull::apply(own, &mut hull, &blob, report));
    report.push(format!(
        "{hull_name}: {} triangle(s), model centre {:?}, radius {:.2}",
        hull.indices.len() / 3,
        hull.centre,
        hull.radius
    ));

    let (mut nozzle, mut nozzle_axis, mut collision_fx) =
        locators(archives, &hull_name, &blob, report);
    // `Ship Muzzle` and `cannon_flash` stay the model's: the simulation reads them off the
    // `.vex` (`oag_raceplay::load::muzzle`), and the drawn weapon must leave where it does.
    if let Some(own) = &own {
        let anchors = own_hull::anchors(own);
        if let Some((at, axis)) = anchors.flare {
            (nozzle, nozzle_axis) = (Some(at), Some(axis));
        }
        if !anchors.collision_fx.is_empty() {
            collision_fx = anchors.collision_fx;
        }
        report.push(format!(
            "{hull_name}: own hull anchors - engine_flare {}, {} collision fx \
             (the model's own where the file places none)",
            if anchors.flare.is_some() {
                "placed"
            } else {
                "the model's"
            },
            collision_fx.len()
        ));
    }
    let engine_light = engine_light::load(
        archives,
        team,
        ships.dir,
        ships.dir,
        ctx.flare,
        nozzle_axis,
        report,
    );

    let (boost, boost_uv) = plume(archives, team, ships, ctx.mode, report);
    // With our own shield on, a hull that cannot give one draws no shield (reported) rather than
    // the disc's shell under our palette.
    let (shield, shield_colour) = if ctx.own_shield {
        (None, None)
    } else {
        match shell(archives, team, ships.dir, team_model, ctx.store, report) {
            Some((model, colour)) => (Some(model), colour),
            None => (None, None),
        }
    };
    // Nothing on a title whose flare is a sprite, which is every source that
    // reaches this branch today - the match is here rather than at the PS3
    // branch alone so a fourth source is answered by its own axis and not by
    // which decoder its hull happened to take.
    let lit = authored_flare(archives, team, ships, ctx, nozzle, report);
    let wreck = if ctx.hull_wreck {
        wreck::load(archives, team, ships, ctx.mode, ctx.store, None, report)
    } else {
        None
    };
    let [absorb_overlay, leach_overlay] = [
        (absorb::ABSORB, ctx.hull_overlay),
        (absorb::LEACH, ctx.hull_overlay && ctx.leach_overlay),
    ]
    .map(|(which, wanted)| absorb::overlay(archives, &hull, &blob, which, wanted, report));
    let shine = if ctx.hull_shine {
        let shine = mesh::shine_pass::build(&hull);
        report.push(match &shine {
            Some(model) => {
                let weighted = model
                    .draws
                    .iter()
                    .filter(|d| mesh::shine_pass::is_masked(model, d))
                    .count();
                format!(
                    "{hull_name}: {} extra-pass batch(es) under their second texture, \
                     {weighted} weighted by their own texture's alpha (oag_render::shine)",
                    model.draws.len()
                )
            }
            None => format!("{hull_name}: no 0x2000 extra-pass batch - no shine pass"),
        });
        shine
    } else {
        None
    };
    let muzzle = vex::ship_muzzle(&blob).map(Vec3::from);
    let livery = Livery {
        zone_end: None,
        ship_debris: None,
        team: team.to_string(),
        hull,
        nozzle,
        nozzle_axis,
        muzzle,
        collision_fx,
        absorb: Vec::new(),
        absorb_overlay,
        leach_overlay,
        shine,
        wreck,
        absorb_shell: None,
        boost,
        boost_uv,
        flare: lit.always,
        flare_spikes: lit.spikes,
        flare_origins: FlareOrigins {
            always: lit.always_origin,
            boost: lit.boost_origin,
        },
        shield,
        shield_colour,
        engine_light,
        cannon_flash: [None, None],
        wingtip: [None, None],
        arc_anchor: None,
    };
    Ok((livery, ctx.own_shield.then_some(blob)))
}

/// The flare this title authors as geometry, or nothing at all.
///
/// **A `Sprite` title yields nothing here and that is not a gap**: its flare is
/// six camera-facing vertices the exhaust pipeline draws from a texture, which
/// is a different mechanism entirely rather than a missing model. See
/// [`oag_title::flare::Flare`].
fn authored_flare(
    archives: &mut oag_assets::Archives,
    team: &str,
    ships: oag_title::race::ShipPaths,
    ctx: &LoadContext,
    nozzle: Option<Vec3>,
    report: &mut Vec<String>,
) -> flare::Flare {
    match ctx.flare {
        oag_title::flare::Flare::PerTeam(authored) => {
            // The flare file is authored about its hull, so it comes from the
            // directory the hull did: Zone's own on HD, not the player's team.
            let (ship_dir, team) = entry::model_directory(ships, team, ctx.mode);
            flare::per_team(
                archives, team, ship_dir, authored, nozzle, ctx.store, report,
            )
        }
        oag_title::flare::Flare::Sprite(_) | oag_title::flare::Flare::Unread => {
            flare::Flare::default()
        }
    }
}

/// The hull's `Engine Flare` and `Ship Collision Fx` locators, from whichever
/// file of the pair actually carries them.
///
/// **Wipeout HD keeps them in a separate `Locators.vex`.** Pulse and the PS2
/// port put every locator node in the hull's own `.vex`, so the hull blob is
/// the whole answer there. On the PS3 set `Ship.vex` carries the class ids and
/// **no nodes of either class**, while `Locators.vex` beside it carries one
/// `Engine Flare` and ten `Ship Collision Fx` - which is why HD's engine flare
/// never attached: the effect loaded and there was no nozzle to hang it on.
///
/// The sibling is only read when the hull yields nothing, so a Pulse or PS2
/// source never looks for a file it does not ship, and a set that carries both
/// keeps the hull's own answer.
fn locators(
    archives: &mut oag_assets::Archives,
    hull_name: &str,
    blob: &[u8],
    report: &mut Vec<String>,
) -> (Option<Vec3>, Option<Vec3>, Vec<SparkAnchor>) {
    let mut source = hull_name.to_string();
    let mut flare = engine_flare(blob);
    let mut collision_fx = collision_fx_locators(blob);

    if flare.is_none()
        && collision_fx.is_empty()
        && let Some(name) = sibling_entry(hull_name, LOCATORS_ENTRY)
        && let Ok(sibling) = archives.read_name(&name)
    {
        flare = engine_flare(&sibling);
        collision_fx = collision_fx_locators(&sibling);
        if flare.is_some() || !collision_fx.is_empty() {
            source = name;
        }
    }

    let nozzle = flare.map(|(position, _)| position);
    let nozzle_axis = flare.map(|(_, axis)| axis);
    match flare {
        Some((at, axis)) => report.push(format!(
            "{source}: engine_flare locator at {at:?} in model space, Z axis {axis:?}"
        )),
        None => report.push(format!(
            "{hull_name}: no Engine Flare node - this craft's exhaust will not be drawn"
        )),
    }
    report.push(if collision_fx.is_empty() {
        format!("{hull_name}: no Ship Collision Fx nodes - sparks anchor at the contact point")
    } else {
        format!(
            "{source}: {} Ship Collision Fx locator(s) for the spark anchor",
            collision_fx.len()
        )
    });

    (nozzle, nozzle_axis, collision_fx)
}

/// The file HD keeps its locator nodes in, beside the hull.
const LOCATORS_ENTRY: &str = "Locators.vex";

/// `name` with its last path component replaced by `file`.
///
/// Both separators, because a WAD entry is spelled with backslashes and a
/// PSARC path with forward ones, and this runs on whichever the caller was
/// handed.
fn sibling_entry(name: &str, file: &str) -> Option<String> {
    let at = name.rfind(['\\', '/'])?;
    Some(format!("{}{file}", &name[..=at]))
}

/// The `Engine Flare` locator's position and Z axis in a hull's own model
/// space - the matrix's row 3 and row 2, the same rows
/// `EngineFlare_SubmitSpuLight` reads off the node's world matrix
/// (`+0x30`/`+0x20`; see [`engine_light`]).
///
/// Takes the **first** node if a model somehow had several. Every team checked
/// has exactly one, so this is a total order on a set of size one rather than a
/// policy.
fn engine_flare(ship_blob: &[u8]) -> Option<(Vec3, Vec3)> {
    // The id from the file's own version word, not the version-6 constant: on a
    // version-4 ship `0x3bf` is some other class entirely, so a hit would be a
    // flare mounted on whatever that is. `None` means no flare, which is what an
    // unrecovered id honestly gives.
    let class = vex::classes_of(ship_blob).ok()?.engine_flare?;
    let nodes = vex::nodes(ship_blob).ok()?;
    let m = vex::class_world_transforms(ship_blob, &nodes, class)
        .into_iter()
        .next()?;
    Some((Vec3::new(m[12], m[13], m[14]), Vec3::new(m[8], m[9], m[10])))
}

/// Every `Ship Collision Fx` locator in a hull's own model space - the same
/// 4x4-payload decode as [`engine_flare`], kept all rather than first: the
/// original picks the nearest to each contact. [`SparkAnchor::up`] is read
/// off the same matrix `engine_flare` discards the rotation of, rather than
/// assumed - see [`SparkAnchor`]'s own doc comment.
fn collision_fx_locators(ship_blob: &[u8]) -> Vec<SparkAnchor> {
    // Version-keyed, on the same terms as [`engine_flare`].
    let Ok(Some(class)) = vex::classes_of(ship_blob).map(|classes| classes.ship_collision_fx)
    else {
        return Vec::new();
    };
    let Ok(nodes) = vex::nodes(ship_blob) else {
        return Vec::new();
    };
    vex::class_world_transforms(ship_blob, &nodes, class)
        .into_iter()
        .map(|m| SparkAnchor {
            position: Vec3::new(m[12], m[13], m[14]),
            up: Vec3::new(m[4], m[5], m[6]),
        })
        .collect()
}

/// The plume `ExhaustFlare_Init` reveals once `boost_timer` passes
/// `exhaust::BOOST_GATE`: `shipboost.vex`, or `Zoneboost.vex` in Zone mode,
/// matching whichever hull `ShipPaths::hull_entry_name` picked.
///
/// Absence is reported rather than failing the race: the PS2 set may not carry
/// it under the same name the PSP one does, and a missing boost plume is a
/// missing feature, not a broken load.
///
/// **The authored vertex alpha is left alone here, and the blend at the draw
/// site weights by it per fragment.** This used to premultiply alpha into the
/// RGB, and that was a real bug rather than a compensation: premultiplying at a
/// vertex and then letting the rasteriser interpolate is not the same
/// arithmetic as interpolating and then multiplying, and for this model the
/// difference is the whole visual.
///
/// What the authored data holds, measured on every batch of every PSP team's
/// `shipboost.vex` and pinned by `boost_plume_ground_truth.rs`, is why:
///
/// - the vertex colours are exactly **two** values, `(255, 98, 5, 0)` on the rim
///   and `(255, 255, 255, 255)` in the core, 29 and 22 of a 51-vertex batch,
///   nothing between;
/// - `pulse_boost2_ADD` is 64x16 with a **constant alpha of 238**, so the
///   texture supplies no gradient either.
///
/// Premultiplied per vertex, the rim becomes `(0, 0, 0)` and what crosses the
/// fin is black-to-white: **the authored orange exists nowhere on it**, which is
/// exactly the "reads white and un-orange" symptom. Weighted per fragment,
/// colour interpolates orange-to-white while alpha interpolates `0`-to-`1` and
/// the two meet at the fragment, leaving a dimmed orange fringe that fades out -
/// the original's own feathered edge.
///
/// Measured against the first matched-pose pad capture, over the magenta
/// signature in a crop around the craft: the original reads `(224, 166, 227)`,
/// the premultiplied build `(151, 93, 212)` - blue-dominant, hue lost - and the
/// raw build `(222, 168, 230)`, within three units per channel on all three. See
/// the draw site in `race::Scene::new` for the full table and for what remains
/// unrecovered: the GE's own route for this alpha, since
/// `Mesh_SetBatchDrawState` programs `GU_FIX` white on both sides *after* the
/// material's own display list.
///
/// Two suspects were raised and **refuted** earlier, recorded so nobody spends
/// the same afternoon on them. The plume's authored `u` never leaves the first
/// texel (`[0.000, 0.008]` against a `v` of `[0.031, 0.953]`), so it samples one
/// column of `pulse_boost2_ADD`; rendering with `u` scaled by 128, and again
/// with `u`/`v` swapped, changed the picture not at all. And the texture is
/// neither dropped nor mis-bound: replacing it with hard horizontal stripes
/// banded the two trailing streaks while leaving the wedges flat. What that
/// second test did expose is still open - the two short batches (9 and 10
/// vertices) decode to a **single** UV point, `u [0.008, 0.008]`, `v [0.031,
/// 0.031]`, so no texture content can reach them whatever the scale, while the
/// 51-vertex batches carry a real `v` sweep and do band.
///
/// **The load-time texel re-encode that used to sit here is gone, and putting it
/// back would be a double-encode.** It existed only to cancel `Drawable`'s
/// `Rgba8UnormSrgb` upload, whose sampler linearised the disc's bytes before the
/// shader saw them. That upload is raw now
/// ([ADR-0020](../../../docs/architecture/adr/0020-gamma-authoritative-colour-space.md)),
/// so the sampler already hands the shader the disc's own values and there is
/// nothing left to compensate for. The effect it was compensating for is real -
/// `One`/`One` on linearised texels crushes the halo's mid-tones by ~30% of
/// encoded brightness - which is why the fix moved to the upload rather than
/// being dropped.
fn plume(
    archives: &mut oag_assets::Archives,
    team: &str,
    ships: oag_title::race::ShipPaths,
    mode: Mode,
    report: &mut Vec<String>,
) -> (Option<Model>, Option<vex::TexTransform>) {
    let Some(boost_name) = boost_entry_name(ships, team, mode) else {
        report.push(format!("{team}: names no standalone boost-plume model"));
        return (None, None);
    };
    let Ok(blob) = archives.read_name(&boost_name) else {
        report.push(format!(
            "{boost_name}: not in the archive set - no boost plume for this team"
        ));
        return (None, None);
    };
    let mut model = match mesh::build_with_textures(&boost_name, &blob, None) {
        Ok(model) => model,
        Err(error) => {
            report.push(format!(
                "{boost_name}: {} bytes, does not parse ({error}) - no boost plume for this team",
                blob.len()
            ));
            return (None, None);
        }
    };
    report.push(format!(
        "{boost_name}: {} triangle(s) - drawn additively while the plume is up",
        model.indices.len() / 3
    ));
    // The same PS2 signature the hull takes at [`one`], on the same gate and
    // for the same reason: `Texture` nodes exist and every one of them is
    // missing, because a PS2 model's own texture block is empty by design and
    // its pixels are the archive entry directly before it. The gate is what
    // keeps a PSP plume - one embedded `pulse_boost2_ADD` - out of this branch
    // entirely, and it must stay narrow enough never to overwrite a model that
    // already decoded on its own. See `ps2_texture_set`.
    if !model.textures.is_empty() && model.textures.iter().all(Option::is_none) {
        ps2_skin(archives, &boost_name, &blob, &mut model, report);
    }
    // The authored u-scroll: the keyframe block after each mesh's material
    // array, which the engine lerps per frame and feeds the GE as
    // `TEXOFFSET`/`TEXSCALE`. Both plume meshes carry the identical track on
    // every team read, so the first mesh that has one speaks for the model.
    let mesh_class = vex::classes_of(&blob).ok().and_then(|classes| classes.mesh);
    let transform = vex::nodes(&blob).ok().and_then(|nodes| {
        nodes
            .iter()
            .filter(|node| Some(node.class_id) == mesh_class)
            .find_map(|node| vex::mesh_tex_transform(&blob[node.payload()]))
    });
    if let Some(transform) = &transform {
        report.push(format!(
            "{boost_name}: authored uv scroll, {} offset key(s) over {} frames",
            transform.offset.times.len(),
            transform.offset.period(),
        ));
    }
    // **The PS2 plume hangs off two moving anchors and the PSP one off
    // nothing**, which is the second half of what the two files disagree
    // about. Reported rather than assumed because the placement and the
    // motion both come from it: geometry under an `Anim Transform` is baked
    // in that node's own space, so a plume whose table is never written draws
    // at the craft's origin with its two fins collapsed together. See
    // `race::scene::frame`'s draw loop, which writes it from the plume's own
    // reveal timer.
    if !model.anim_nodes.is_empty() {
        report.push(format!(
            "{boost_name}: {} anchor(s) with authored motion - the plume is placed \
             and animated by them, not by the mesh alone",
            model.anim_nodes.len(),
        ));
    }
    (model.into(), transform)
}

/// Re-skins a PS2 model from the texture set in the archive entry before it.
///
/// Split out rather than inlined the way [`one`]'s is, because a missing
/// plume or shield is a reported absence and not an error: every branch here
/// leaves `model` drawable and says in the report which one it took. A
/// silently untextured model and a correctly skinned one look the same in a
/// log that only counts triangles. [`plume`] and [`shield_model`] both call it.
///
/// **The lookup is the same directory-position rule the hull and the track
/// already use** - see `ps2_texture_set` and `docs/formats/ps2-texture.md`.
/// This is a third model type answering to it, not a new heuristic: every one
/// of the PS2 disc's 24 plume files (twelve teams, `shipboost` and
/// `Zoneboost` each) declares exactly two `Texture` nodes and is preceded by a
/// set that decodes exactly two entries.
fn ps2_skin(
    archives: &mut oag_assets::Archives,
    name: &str,
    blob: &[u8],
    model: &mut mesh::Model,
    report: &mut Vec<String>,
) {
    let slots = model.textures.len();
    let Some(external) = ps2_texture_set(archives, name) else {
        report.push(format!(
            "{name}: {slots} empty texture slot(s) and the preceding archive entry is \
             not a texture set - it draws untextured"
        ));
        return;
    };
    let found = external.entry_count();
    let decoded = external.decoded_count();
    match mesh::build_with_textures(name, blob, Some(&external)) {
        Ok(rebuilt) => {
            *model = rebuilt;
            report.push(format!(
                "{name}: {decoded} of {found} texture(s) from the preceding archive entry, \
                 into {slots} slot(s)"
            ));
        }
        Err(error) => report.push(format!(
            "{name}: the preceding archive entry holds {found} texture(s) but re-skinning \
             failed ({error}) - it draws untextured"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Both separators, because a WAD entry is spelled with backslashes and a
    /// PSARC path with forward ones and this runs on either.
    #[test]
    fn a_sibling_replaces_only_the_last_path_component() {
        assert_eq!(
            sibling_entry(r"Data\Ships\Detonator\Ship.vex", LOCATORS_ENTRY).as_deref(),
            Some(r"Data\Ships\Detonator\Locators.vex")
        );
        assert_eq!(
            sibling_entry("/data/ships/detonator/ship.vex", LOCATORS_ENTRY).as_deref(),
            Some("/data/ships/detonator/Locators.vex")
        );
        assert_eq!(sibling_entry("Ship.vex", LOCATORS_ENTRY), None);
    }
}
