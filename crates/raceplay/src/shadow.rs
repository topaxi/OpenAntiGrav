//! Where each craft's `blob` shadow goes this frame.
//!
//! The half of [`oag_render::shadow`] that needs the collision world, and so
//! cannot live in a crate that depends on nothing but `oag-core` and `wgpu`.
//! It casts, and the render crate draws.
//!
//! **Presentation, not simulation.** Nothing here writes `World`, nothing here
//! is hashed, and a shadow that placed itself differently on two machines
//! would move no state - which is why the query runs at draw time from the
//! pose the tick left behind, rather than being recorded during the step. See
//! `docs/architecture/determinism.md`.

use crate::RaceSim;
use oag_bytes::ByteOrder;
use oag_physics::collide::{Ray, Raycaster, Surface};
use oag_render::shadow::{self, Placement};
use oag_vex::shadow_occluder::Occluder;
use oag_vex::vex;

use super::Race;

/// How many hits one downward cast may return.
///
/// The cast has to see past a non-hoverable surface rather than stopping at
/// it: a craft beside a wall gets the *wall* from a nearest-hit query, and its
/// shadow would stand up the wall's face. Four is the same order
/// `oag_physics::wall`'s own per-probe buffer uses, and one cast down through
/// the road never approaches it.
const MAX_HITS: usize = 4;

impl Race {
    /// One [`Placement`] per craft that is over a floor, in slot order.
    ///
    /// Slot order and slot-indexed silhouettes: [`Placement::silhouette`] is
    /// the grid slot, so a caller pairs it with its own per-slot texture
    /// without a second mapping to keep in step.
    ///
    /// A craft with no floor under it inside its own probe reach - airborne
    /// off a jump, or over a gap - contributes **nothing** rather than a
    /// shadow at its last known height.
    #[must_use]
    pub fn shadow_placements(&self) -> Vec<Placement> {
        self.core.sim.shadow_placements_of(
            |slot| self.view.body_between(&self.core, slot),
            |slot| self.view.wreck_gone(slot),
        )
    }
}

impl RaceSim {
    /// [`Race::shadow_placements`] with the craft's body read through `body`
    /// instead of the draw alpha: `ship_tick_body` for the placements of this tick
    /// exactly, which is what a cache of the hull gather is built from.
    #[must_use]
    pub fn shadow_placements_of(
        &self,
        body: impl Fn(usize) -> oag_physics::Body,
        wreck_gone: impl Fn(usize) -> bool,
    ) -> Vec<Placement> {
        let mut out = Vec::with_capacity(self.world.ship_count as usize);
        for slot in 0..self.world.ship_count as usize {
            let ship = &self.world.ships[slot];
            // A wreck the big blast squashed casts nothing.
            if !ship.in_world() || wreck_gone(slot) {
                continue;
            }
            // The body as this draw places it, so the blob stays under a hull
            // drawn between ticks - see `between_ticks`.
            let body = &body(slot);
            let up = body.up();
            // The craft's own hover target - the height its spring holds it
            // at, and so the height its shadow is full strength at. The disc's
            // number by way of `oag_physics::hover`; what is ours is the span
            // past it the shadow fades over.
            let ride = oag_physics::hover::target_height(
                &ship.handling,
                ship.physics.mag_lock_blend,
                ship.physics.slowdown_timer,
            );
            // Cast past the hover reach, because the shadow outlives contact:
            // a craft off a jump is well above anything the spring still
            // finds, and a cast that stopped there would cut the shadow off at
            // full strength.
            let reach = ride * shadow::FADE_REACH;
            // Cast along the craft's **own** down axis rather than world
            // gravity, the same choice `hover::probe` documents: it is what
            // makes a magstrip and an inverted section work at all.
            let ray = Ray::new(body.position, -up, reach);
            // `None` for the skip: no craft is a collider in this world - the
            // ships are stepped against the track's own geometry and each
            // other through `oag_physics::pair`, not through the raycaster -
            // so there is no self-hit to avoid. See `race::tick`, which leaves
            // `Environment::self_collider` at its default for the same reason.
            let mut hits = [None; MAX_HITS];
            let found = self.collision.raycast_all(ray, None, false, &mut hits);
            // Nearest *hoverable* hit, not nearest hit. `raycast_all` returns
            // storage order rather than a distance sort - deliberately, see
            // its own docs - so the minimum is taken here.
            let Some(hit) = hits
                .iter()
                .flatten()
                .take(found)
                .filter(|hit| hit.surface.is_hoverable())
                .min_by(|a, b| a.distance.total_cmp(&b.distance))
            else {
                continue;
            };
            debug_assert!(matches!(hit.surface, Surface::Floor | Surface::MagFloor));
            let height = (body.position - hit.point).dot(up);
            let strength = shadow::fade(height, ride);
            if strength <= 0.0 {
                continue;
            }
            // The hull's own footprint, straight off `<Misc>` and **not**
            // through the `0.75` global `oag_physics::wall::hull_extent`
            // applies: that scale builds the collision box, and what casts a
            // shadow is the model a player sees. The two numbers agree on the
            // craft's size - Feisar's `<Misc>` length is 13.0 against a drawn
            // bounding radius of 6.45 - so the unscaled one is the one that
            // matches the hull on screen.
            out.push(Placement {
                contact: hit.point,
                normal: hit.normal,
                forward: body.forward(),
                half_length: ship.handling.dimensions.length * 0.5,
                half_width: ship.handling.dimensions.width * 0.5,
                strength,
                silhouette: slot,
            });
        }
        out
    }

    /// How far the circuit's own nearest hoverable floor stands above `at`,
    /// measured along `normal` - negative when it lies below.
    ///
    /// Looks a unit above and two below, which is what bounds [`oag_render::shadow::conform_to_floor`]. `None` where no floor is in that
    /// span. The question a shadow polygon asks of the road it is laid over:
    /// anything positive is the road in front of it.
    #[must_use]
    pub fn floor_above(
        &self,
        at: oag_core::math::Vec3,
        normal: oag_core::math::Vec3,
    ) -> Option<f32> {
        let n = normal.normalize_or_zero();
        let ray = Ray::new(at + n, -n, 3.0);
        let mut hits = [None; MAX_HITS];
        let found = self.collision.raycast_all(ray, None, false, &mut hits);
        hits.iter()
            .flatten()
            .take(found)
            .filter(|hit| hit.surface.is_hoverable())
            .min_by(|a, b| a.distance.total_cmp(&b.distance))
            .map(|hit| (hit.point - at).dot(n))
    }
}

/// The entry a craft's authored shadow silhouette sits at: `textures\
/// ambient_shadow` beside the hull model `ship_entry` names, in the platform's
/// own texture spelling.
///
/// **Measured, not guessed**: all nine of Wipeout HD's single-channel `B8`
/// textures are `/data/ships/<team>/textures/ambient_shadow.gtf`, listed one
/// by one in `crates/texture/tests/gtf_ground_truth.rs`; 2048 ships one as
/// `hdships/Zone/Textures/Ambient_Shadow.gxt` and Omega one as
/// `hdships/zone/Textures/Ambient_Shadow.gnf`, both beside the Zone hull
/// alone (`docs/rendering/shadows.md`). Taken from the hull's own directory
/// rather than composed from the roster's `ship_dir` and a team id, so a race
/// whose hull lives elsewhere - 2048 and Omega's Zone craft sits under
/// `hdships` while their native roster sits under `Ships` - finds the image
/// beside the model it belongs to. Written with backslashes because that is
/// the spelling a WAD name hash needs, and the PSARC reader folds them - see
/// `oag_assets::psarc::normalise`.
fn silhouette_entry(archives: &oag_assets::Archives, ship_entry: &str) -> String {
    let dir = ship_entry.rsplit_once('\\').map_or("", |(dir, _)| dir);
    let gtf = format!(r"{dir}\textures\ambient_shadow.gtf");
    archives.resolve_texture(&gtf).unwrap_or_else(|| {
        // Held nowhere: name the platform's own spelling, which is the file a
        // reader would look for.
        let spelled = oag_assets::texture_name::spellings(archives.layout.platform, &gtf);
        spelled.into_iter().nth(1).unwrap_or(gtf)
    })
}

/// One `blob` silhouette per grid slot, in `teams`' own order.
///
/// The disc's own image where the source ships one and a generated falloff
/// where it does not, and the report says which happened for every slot -
/// the difference between "this is the artists' silhouette" and "this is a
/// circle we drew" is exactly the kind that disappears silently otherwise.
///
/// **Tried on every title rather than gated on one.** The entry name is
/// beside each slot's own hull, so a title that ships one is found by looking
/// and a title that does not misses cleanly. Nothing about the attempt claims
/// another title *should* have one: `blob` `0x3e0` and `textureBlob` `0x3df`
/// are authored zero times on the Pulse disc, which is why the fallback
/// exists at all. In a Zone race on 2048 and Omega every slot's hull is the
/// Zone craft's ([`oag_title::ZoneCraft::OwnShipAt`]), so every slot gets its
/// silhouette; outside Zone none of their native craft has one.
pub fn silhouettes(
    archives: &mut oag_assets::Archives,
    teams: &[String],
    race: &oag_title::RaceDefaults,
    mode: oag_race::Mode,
    report: &mut Vec<String>,
) -> Vec<shadow::Silhouette> {
    let mut out = Vec::with_capacity(teams.len());
    let mut fallbacks = 0;
    for (slot, team) in teams.iter().enumerate() {
        let ships = race.ships_for(team);
        let hull = ships.hull_entry_name(team, oag_livery::entry::own_craft(ships, mode), None);
        let name = silhouette_entry(archives, &hull);
        match super::assets::decode_texture(archives, &name) {
            Ok(image) => {
                report.push(format!(
                    "slot {slot}: {name}, {}x{} - the disc's own shadow silhouette",
                    image.width, image.height
                ));
                out.push(shadow::Silhouette {
                    width: image.width,
                    height: image.height,
                    rgba: image.rgba,
                    generated: false,
                });
            }
            Err(_) => {
                // Reported per slot, not once: a set where seven teams decode
                // and one does not is a decode bug, and a summary line would
                // hide it.
                report.push(format!(
                    "slot {slot}: no {name} - the blob shadow falls back to a generated \
                     falloff, which is this project's and not the disc's"
                ));
                out.push(shadow::Silhouette::falloff(FALLOFF_SIZE));
                fallbacks += 1;
            }
        }
    }
    // Said at `debug` here, and warned by `Scene::shadow_geometry` the first
    // frame the `blob` tier is on. The tier is off by default, so a generated
    // falloff nothing draws is not an invention in front of anyone; one a
    // player has switched on is, and that is when the log names it.
    if fallbacks > 0 {
        log::debug!(
            "blob shadow: {fallbacks} of {} slot(s) have no silhouette on the disc; a \
             generated falloff stands in only if the `blob` tier is chosen",
            teams.len()
        );
    }
    out
}

/// The generated falloff's resolution.
///
/// 64x64. Ours, like the falloff itself: it is a smooth radial ramp with no
/// detail to lose, and this is the size at which a shadow filling a good part
/// of the screen still has no visible steps.
const FALLOFF_SIZE: u32 = 64;

/// One craft's authored shadow hull per grid slot, where its model carries one.
///
/// **The `original` tier's geometry**, read out of the same `.vex` the hull
/// mesh comes from: a `Dynamic Shadow Occluder` `0x3c3` node, which 119 of the
/// Pulse disc's 129 are. A model with none contributes `None` and the report
/// says so - a craft with no authored hull casts no `original` shadow rather
/// than borrowing another team's.
///
/// **The first one in the file, and the file order is the tie-break.** A model
/// can author more than one (`shadowShape` beside `shadow_lodShape`, the LOD
/// variant), and which of them the original picks per frame is *unread* - so
/// this takes the first and says how many it passed over, rather than choosing
/// a rule nothing supports.
pub fn hulls(
    archives: &mut oag_assets::Archives,
    teams: &[String],
    race: &oag_title::RaceDefaults,
    mode: oag_race::Mode,
    report: &mut Vec<String>,
) -> Vec<Option<Occluder>> {
    let mut out = Vec::with_capacity(teams.len());
    for (slot, team) in teams.iter().enumerate() {
        // The baseline hull's own occluder regardless of a Normal/Concept
        // pick: `oag_title::race::HullVariant` swaps the drawn model, not
        // its shadow geometry, and threading the player's choice through
        // here would only matter the day the two shapes are shown to
        // disagree.
        let ships = race.ships_for(team);
        let name = ships.hull_entry_name(team, oag_livery::entry::own_craft(ships, mode), None);
        let blob = archives.read_name(&name).ok();
        // A hull of this project's own casts its own file's occluder, or none
        // (`docs/formats/own-hull.md`, "The shadow").
        if let Some(own) = blob.as_deref().and_then(|blob| {
            oag_livery::own_hull::find(archives, ships, mode, blob)
                .ok()
                .flatten()
        }) {
            let hull = own
                .shadow
                .as_ref()
                .and_then(|s| Occluder::from_triangles(&s.positions, &s.triangles));
            report.push(match &hull {
                Some(hull) => format!(
                    "slot {slot}: the own hull's shadow occluder - {} face(s), {} vertex slot(s)",
                    hull.faces.len(),
                    hull.vertices.len()
                ),
                None => format!(
                    "slot {slot}: the own hull authors no usable shadow occluder - this craft \
                     casts no `original` shadow"
                ),
            });
            out.push(hull);
            continue;
        }
        let found = blob.and_then(|blob| {
            let tree = vex::nodes(&blob).ok()?;
            let found: Vec<usize> = tree
                .iter()
                .enumerate()
                .filter(|(_, node)| node.class_id == CLASS_OCCLUDER)
                .map(|(index, _)| index)
                .collect();
            let first = *found.first()?;
            let hull = Occluder::parse(&blob[tree[first].payload()], ByteOrder::Little)?;
            // **Placed, not raw.** The payload's vertices are in the space of
            // whatever `Transform` nodes enclose the occluder, exactly as a
            // mesh node's are; `world_transforms` composes that chain, and the
            // occluder's own class contributes the identity to it. Skipping
            // this draws the right hull in the wrong frame - which still looks
            // like a shadow, and is how it went unnoticed until someone said
            // the shape was off.
            let placement = vex::world_transforms(&blob, &tree);
            let hull = hull.placed(placement.get(first)?);
            Some((
                hull,
                found.len(),
                tree[first].name.clone().unwrap_or_default(),
            ))
        });
        match found {
            Some((hull, count, node)) => {
                report.push(format!(
                    "slot {slot}: {name} authors {count} shadow hull(s); {node} is the one \
                     drawn - {} face(s), {} vertex slot(s)",
                    hull.faces.len(),
                    hull.vertices.len()
                ));
                out.push(Some(hull));
            }
            None => {
                report.push(format!(
                    "slot {slot}: {name} authors no Dynamic Shadow Occluder - this craft casts \
                     no `original` shadow, and nothing stands in for it"
                ));
                out.push(None);
            }
        }
    }
    out
}

/// Class id of `Dynamic Shadow Occluder`, from the class-ID table at
/// `0x08ab2370`.
const CLASS_OCCLUDER: u32 = 0x3c3;

/// Both shadow tiers' per-slot assets, in one call.
///
/// One call rather than two at the load site, which is at the 1,000-line rule.
/// They belong together anyway: read off the same models in the same slot
/// order, and loaded whatever `graphics.shadows` says, because the setting
/// applies live and a race must not have to reload to honour it: `blob`'s silhouettes ([`silhouettes`]) and `original`'s
/// hulls ([`hulls`]).
pub fn assets(
    archives: &mut oag_assets::Archives,
    teams: &[String],
    title: &oag_title::Title,
    mode: oag_race::Mode,
    resolution: oag_display::display::ShadowResolution,
    report: &mut Vec<String>,
) -> Assets {
    Assets {
        silhouettes: silhouettes(archives, teams, title.race, mode, report),
        hulls: hulls(archives, teams, title.race, mode, report),
        ship_axis: None,
        resolution,
        hull_shade: title.hull_shade,
        occlusion_clear: 0.0,
        occlusion_box: title.occlusion_box,
    }
}

/// What a race's shadows are built from: what [`assets`] read off the craft, how many
/// texels the maps get, and how the craft's title shades a hull.
#[derive(Debug, Default)]
pub struct Assets {
    /// One `blob` shadow silhouette per grid slot, slot 0 the player's: the disc's own where
    /// the source ships one (Wipeout HD's nine `ambient_shadow.gtf`) and a generated falloff
    /// where it does not.
    pub silhouettes: Vec<shadow::Silhouette>,
    /// One authored shadow hull per grid slot, for the `original` tier, where the craft's
    /// own model carries one. `None` where it does not, and the load report says which: a
    /// craft with no `Dynamic Shadow Occluder` casts no `original` shadow.
    pub hulls: Vec<Option<Occluder>>,
    /// The axis the craft maps are cast along where the circuit authors one apart from its
    /// sun: 2048's `Lighting.Ship shadow direction`, towards the light, unit length. `None`
    /// casts along the circuit's sun.
    pub ship_axis: Option<[f32; 3]>,
    /// The player's `graphics.shadow_resolution` ([`crate::Options::shadow_resolution`]).
    pub resolution: oag_display::display::ShadowResolution,
    /// How the hull takes the sun's shade under the `original` tier: the craft's title's
    /// [`oag_title::Title::hull_shade`].
    pub hull_shade: oag_title::shadow::HullShade,
    /// What the craft's sun-occlusion map clears to on this race's circuit and mode:
    /// `1.0` (full sun where no road covers the craft's box) or `0.0`
    /// ([`occlusion_clear`]).
    pub occlusion_clear: f32,
    /// How the craft's sun-occlusion box is fitted: the craft's title's
    /// [`oag_title::Title::occlusion_box`].
    pub occlusion_box: oag_title::shadow::OcclusionBox,
}

/// The render-side fit for a title's [`oag_title::shadow::OcclusionBox`].
#[must_use]
pub fn box_fit(
    occlusion_box: oag_title::shadow::OcclusionBox,
) -> oag_render::shadow::occlusion::BoxFit {
    match occlusion_box {
        oag_title::shadow::OcclusionBox::Square => oag_render::shadow::occlusion::BoxFit::Square,
        oag_title::shadow::OcclusionBox::CraftCube => {
            oag_render::shadow::occlusion::BoxFit::CraftCube
        }
    }
}

/// What a race on `track` in `mode` clears its craft's sun-occlusion map to, from the
/// circuit's title ([`oag_title::shadow::OcclusionClear`]). The circuit's key is the disc's own:
/// its `PI_Track` entry by environment directory and direction, then the title's card alias
/// table where it keeps one (2048 names `Talons_Junction` where the executable compares
/// `17_Track`). A circuit the definition does not name clears black, and says so in `report`.
pub fn occlusion_clear(
    archives: &mut oag_assets::Archives,
    title: &'static oag_title::Title,
    track: &str,
    mode: oag_race::Mode,
    report: &mut Vec<String>,
) -> f32 {
    let rule = title.occlusion_clear;
    if rule == oag_title::shadow::OcclusionClear::BLACK {
        return 0.0;
    }
    let id = super::load::original_laws::circuit_id(archives, title, track);
    let aliases = title
        .front_end
        .map_or(&[][..], |front_end| front_end.card_track_aliases);
    let key = id
        .as_deref()
        .map(|id| oag_title::track_alias::key_for(aliases, id).unwrap_or(id));
    let zone = mode == oag_race::Mode::Zone;
    let value = rule.value(key, zone);
    if key.is_none() && !zone {
        report.push(format!(
            "sun occlusion clear: no PI_Track in the plugin definition matches {track}; black"
        ));
    }
    value
}

/// How a title's sun-occlusion map is stored and drawn, from how its hull takes the map.
pub(crate) fn mask_law(
    shade: oag_title::shadow::HullShade,
) -> oag_render::shadow::occlusion::MaskLaw {
    use oag_render::shadow::occlusion::MaskLaw;
    match shade {
        oag_title::shadow::HullShade::RoadMask => MaskLaw::LinearLightmapOnly,
        oag_title::shadow::HullShade::RoadMaskTimesSelf
        | oag_title::shadow::HullShade::CircuitAndSelf { .. } => MaskLaw::SrgbEncoded,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oag_render::shadow::occlusion::MaskLaw;
    use oag_title::shadow::{HullShade, OcclusionClear};

    /// Only HD and 2048 clear their sun-occlusion map to anything but black, on the same six
    /// keys; Pulse, Pure and Omega stay black whatever the circuit or mode.
    #[test]
    fn only_hd_and_2048_clear_white_and_on_the_same_six_keys() {
        for title in [oag_pulse::TITLE, oag_pure::TITLE, oag_omega::TITLE] {
            assert_eq!(
                title.occlusion_clear,
                OcclusionClear::BLACK,
                "{}",
                title.name
            );
            assert_eq!(title.occlusion_clear.value(Some("17_Track"), true), 0.0);
        }
        for title in [oag_hd::TITLE, oag_2048::TITLE] {
            let rule = title.occlusion_clear;
            assert_eq!(rule.white_tracks.len(), 6, "{}", title.name);
            assert_eq!(rule.value(Some("24_Track"), false), 1.0);
            assert_eq!(rule.value(Some("02_Track"), false), 0.0);
            assert_eq!(rule.value(None, false), 0.0);
            assert_eq!(rule.value(None, true), 1.0, "{}: Zone", title.name);
        }
    }

    /// 2048 fits its occlusion box to the craft's own cube; every other title keeps the square.
    #[test]
    fn only_2048_fits_the_occlusion_box_to_the_craft_cube() {
        use oag_render::shadow::occlusion::BoxFit;
        assert_eq!(box_fit(oag_2048::TITLE.occlusion_box), BoxFit::CraftCube);
        for title in [
            oag_pulse::TITLE,
            oag_pure::TITLE,
            oag_hd::TITLE,
            oag_omega::TITLE,
        ] {
            assert_eq!(
                box_fit(title.occlusion_box),
                BoxFit::Square,
                "{}",
                title.name
            );
        }
    }

    /// 2048's hull takes the road's mask alone, stored linear; HD and Omega keep theirs.
    #[test]
    fn only_2048_takes_the_road_mask_alone_and_linear() {
        assert_eq!(oag_2048::TITLE.hull_shade, HullShade::RoadMask);
        assert_eq!(
            mask_law(oag_2048::TITLE.hull_shade),
            MaskLaw::LinearLightmapOnly
        );
        for title in [oag_hd::TITLE, oag_omega::TITLE, oag_pulse::TITLE] {
            assert_ne!(title.hull_shade, HullShade::RoadMask, "{}", title.name);
            assert_eq!(
                mask_law(title.hull_shade),
                MaskLaw::SrgbEncoded,
                "{}",
                title.name
            );
        }
    }
}
