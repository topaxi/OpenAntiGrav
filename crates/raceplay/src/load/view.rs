//! The view phase of a load: everything only the picture and the sound of a race are
//! built from, read after the sim phase ([`super::load_sim`]) and off what it read.
//!
//! Its steps run in the order a whole load runs them, and each group's report lines go
//! where the sim phase marked its [`Seam`], so the report reads as one pass.

use super::bloom_note::bloom_note;
use super::flare_sprite;
use super::seams::{Seam, Seams};
use super::*;
use environment::cloud_layer;

/// Reads the picture's and the sound's half of a race off what [`super::load_sim`] read:
/// the [`ViewSetup`] and the drawn assets, and the [`Loaded`] that carries both halves.
///
/// # Errors
///
/// Propagates a track model, sky or pad set that will not build, and the player's own hull
/// failing to read or build.
pub fn load_view(sim: SimLoad, options: &Options) -> Result<Box<Loaded>> {
    let SimLoad {
        mut setup,
        modules,
        title,
        craft_title,
        eliminator_popups,
        circuit: track,
        report: sim_report,
        seams: sim_seams,
        mut archives,
        mut craft,
        texture_pack,
        track_blob,
        label,
        track_classes,
        nodes,
        water,
        foreign_art: track_art,
        stats,
        stats_name,
        team,
        hull_variant,
        circuit_hull,
        slot_hulls: _,
        zone_file_read,
        extension_sources,
        track_stats,
        vex_geometry: sim_vex_geometry,
        extents: _,
        active_mods,
        race_mods,
        mods_differ: _,
        pads_armed,
    } = sim;
    let _pack = texture_pack;
    let mut report = Vec::new();
    let mut seams = Seams::default();
    let (ai, start_position, handling, slot_teams, weapons) = (
        &setup.ai,
        &setup.start_position,
        &setup.handling,
        &setup.slot_teams,
        &setup.weapons,
    );

    // Read beside everything below and collected where the serial load read them.
    // The cue banks are the craft's title's; the circuit's `<VrFx>` is read off its own disc.
    let split_vr_fx = craft
        .is_some()
        .then(|| audio::circuit_vr_fx(&mut archives, &track, options.mode));
    let banks = audio::BanksJob::start(
        options,
        audio::BanksInputs {
            title: craft_title,
            craft_source: craft.is_some(),
            vr_fx: split_vr_fx,
            mode: options.mode,
            track: track.clone(),
            slot_teams: slot_teams.clone(),
            language: options.language.clone(),
            lineage: craft_title
                .archives
                .add_ons
                .iter()
                .find(|add_on| Some(add_on.campaign) == options.add_on_campaign.as_deref())
                .map(|add_on| add_on.sounds),
            no_effects: options.no_effects,
        },
    );

    seams.mark(Seam::TrackArt, &report);
    oag_assets::load_trace::phase("foreign track art");
    let (mut drawn, mut foreign_art) = match &options.foreign_track {
        Some(path) => {
            let (model, extras) = track_art::foreign_drawn(
                path,
                &label,
                &nodes,
                track_art,
                &setup.speedup_pads,
                &setup.weapon_pads,
                &pads_armed,
                options.water,
                title,
                &mut archives,
                &mut report,
            );
            (Some(model), extras)
        }
        None => (None, crate::foreign::art::Extras::default()),
    };
    // `<AirbrakeGraphics>` is the fifth pre-scaled field and it *is* converted
    // here, by its own function: it is per team rather than per class, and it
    // is graphics, so it deliberately never enters `Handling`.
    let airbrake_graphics = oag_gameplay::airbrake_graphics_for(&stats);

    seams.mark(Seam::Cameras, &report);
    oag_assets::load_trace::phase("cameras");
    let (chase, chase_close, internal, backward) = cameras::resolve(
        craft_title,
        &stats,
        &stats_name,
        options,
        handling,
        &team,
        zone_file_read,
        &mut report,
    );
    debug_assert_eq!(
        chase, setup.chase,
        "the drawn far view and the simulation's lock-on rig are the same rig"
    );

    // What the scene target stores, which baked colours are encoded for; told before the staging.
    let store = environment::scene_store(title, &track_blob, options.ribbon);

    seams.mark(Seam::Looks, &report);
    oag_assets::load_trace::phase("livery and grid");
    let looks = roster::looks(
        craft_of(&mut craft, &mut archives),
        craft_title,
        options,
        (&team, circuit_hull),
        &mut report,
    );
    seams.mark(Seam::Liveries, &report);
    let roster::Grid {
        hd_trail_red,
        mut liveries,
    } = roster::grid(
        craft_of(&mut craft, &mut archives),
        craft_title,
        options,
        looks,
        slot_teams,
        (hull_variant, circuit_hull, store),
        &mut report,
    )?;

    seams.mark(Seam::Scene, &report);
    oag_assets::load_trace::phase("shadow and weapon models");
    let mut shadows = super::shadow::assets(
        craft_of(&mut craft, &mut archives),
        slot_teams,
        craft_title,
        options.mode,
        options.shadow_resolution,
        &mut report,
    );
    super::shadow::take_circuit_light(&mut shadows, &track_blob, &mut report);
    shadows.occlusion_clear =
        super::shadow::occlusion_clear(&mut archives, title, &track, options.mode, &mut report);
    // Every weapon's own body, per title; a Detonator race's mine and bomb are its own
    // (`oag_title::DetonatorObjects`).
    let detonator_objects = craft_title
        .race
        .detonator
        .and_then(|detonator| detonator.objects)
        .filter(|_| options.mode == Mode::Detonator);
    let detonator_weapons;
    let replaces_circuit_pads = craft_title
        .race
        .detonator
        .is_some_and(|detonator| detonator.pads.replaces_circuit_pads.value);
    let wm = match &detonator_objects {
        Some(objects) => {
            detonator_weapons =
                weapon_models::detonator_weapon_models(craft_title.weapon_models, objects);
            &detonator_weapons
        }
        None => craft_title.weapon_models,
    };
    let (
        rocket_model,
        mut mine_model,
        mut bomb_model,
        cannon_model,
        plasma_blast_models,
        mut bomb_blast_models,
        leach_ball_model,
    ) = weapon_models::load_bodies(craft_of(&mut craft, &mut archives), wm, store, &mut report);
    if let Some(entry) = craft_title.destroyed.value.gaseous_flash {
        bomb_blast_models.gaseous = weapon_models::load_optional(
            craft_of(&mut craft, &mut archives),
            Some(entry),
            "the destroyed craft's gaseous flash (nothing else is drawn in its place)",
            false,
            store,
            &mut report,
        );
    }
    if let Some(objects) = &detonator_objects {
        let pads = setup
            .speedup_pads
            .iter()
            .chain(&setup.weapon_pads)
            .map(|pad| Mat4::from_cols_array(&pad.to_world))
            .collect();
        bomb_blast_models.detonator = weapon_models::load_detonator_objects(
            craft_of(&mut craft, &mut archives),
            objects,
            pads,
            store,
            &mut report,
        );
    }
    if options.mode == Mode::ZoneBattle {
        bomb_blast_models.light_barrier = weapon_models::load_light_barrier(
            craft_of(&mut craft, &mut archives),
            craft_title.race.zone_battle,
            store,
            &mut report,
        );
    }
    let hides_circuit_pads = replaces_circuit_pads && bomb_blast_models.detonator.pad.is_some();
    // The cockpit half of the shield, on the same terms and for the same
    // reason: not per team, not per track, one entry for every craft in the
    // game. The shell beside it *is* per team and loads with the livery above.
    let (shield_cockpit, shield_cockpit_alpha) = oag_livery::cockpit_shield(
        craft_of(&mut craft, &mut archives),
        wm.cockpit_shield
            .filter(|_| roster::own_event(options, craft_title, &track)),
        store,
        &mut report,
    );

    // Shared with the sky and the pads below: all three are node classes inside
    // the same track file, and a material in any of them names a texture by its
    // ordinal among *all* of the file's `Texture` nodes, not a per-class one -
    // see `mesh::build_sky`'s doc comment. Resolved once here, against the track
    // model's own embedded textures, and reused rather than re-read from the
    // archive and re-decoded per model.
    let mut ps2_track_textures: Option<mesh::Ps2TextureSet> = None;

    // **A PS3 circuit's geometry is in the `.rcsmodel` beside it.** Both the
    // meshes its `.vex` places - which on HD are all props - and the far larger
    // set of chunks no node references, which is the road itself; see
    // `oag_mesh::mesh::rcs::build_scene`. A source with no sibling falls back
    // to the derived ribbon, which draws the circuit this project can derive
    // rather than nothing at all, and says so, so nobody mistakes an invented
    // surface for the disc's art.
    //
    // **Two spellings are tried, in this order: `track.rcsmodel`, then the
    // Omega Collection's `track.final.rcsmodel`.** No circuit ships both (see
    // `mesh::rcs::siblings`), so the order only decides which title's
    // lookup pays a second, failing read - every other title's pays none.
    oag_assets::load_trace::phase("track model");
    let geometry_read = oag_assets::load_trace::span("track geometry read");
    let (ps3_geometry, geometry_name) =
        if oag_vex::vex::geometry_is_external(&track_blob) && !options.ribbon {
            geometry::sibling_model(
                &mut archives,
                &track,
                options.mode == Mode::Zone && options.zone_model,
                &mut report,
            )
        } else {
            (None, None)
        };
    drop(geometry_read);
    stages::checkpoint()?;
    // The circuit's staging, all four readers at once: its light rig, its
    // distance fog, its bloom block and the Zone stage grade laid over the
    // first two. Every one of them reports what it found and substitutes
    // nothing for what it did not - see `environment::staging`. Read ahead of
    // the track model, which it does not need, so the craft's pipelines start
    // compiling from here (`crate::scene::early`); its report lines go where
    // they always went, after the track model's.
    oag_assets::load_trace::phase("circuit staging");
    let mut staging_report = Vec::new();
    let environment::Staging {
        light,
        authored_fog,
        hd_bloom,
        omega_tonemap,
        wo_composite,
        zone_grade,
        ship_shadow_axis,
    } = environment::staging(
        &mut archives,
        &track,
        environment::GeometryKind::of(ps3_geometry.as_deref()),
        title,
        options.mode,
        options.zone_stage,
        &mut staging_report,
    );
    setup.zone_waves = zone_grade.as_ref().and_then(|grade| grade.wave_cues());
    // A comparison's held exposure over the circuit's adapting one.
    let wo_composite = wo_composite.map(|params| oag_post::wo_composite::Params {
        exposure: options.exposure_hold.map_or(
            oag_post::wo_composite::Exposure::Adapting,
            oag_post::wo_composite::Exposure::Held,
        ),
        ..params
    });
    let hd_bloom = hd_bloom.map(|p| p.with_eight_bit(options.scene_precision.is_eight_bit()));
    lod_bias::models(
        &mut liveries,
        [&mut mine_model, &mut bomb_model],
        title.looks.material_lod_levels(),
    );
    let platform = archives.layout.platform;
    geometry::cull_hulls(&mut liveries, title.looks, platform);
    let craft_pipelines = (!title.looks.hull_lights.applies(platform)
        && !title.looks.psp_glow_mask.applies(platform)
        && !pulse_ps2::is_pulse_ps2(title, &archives))
    .then(|| {
        crate::scene::early::start_craft(
            &crate::scene::early::Staged {
                light,
                circuit_lighting: options.circuit_lighting,
                looks: title.looks,
                zone_grade: zone_grade.clone(),
                hd_bloom,
                omega_tonemap,
                wo: wo_composite.is_some(),
            },
            || crate::scene::early::CraftModels {
                hulls: liveries.iter().map(|l| l.hull.clone()).collect(),
                shields: liveries.iter().filter_map(|l| l.shield.clone()).collect(),
                absorb_shells: liveries
                    .iter()
                    .filter_map(|l| l.absorb_shell.clone())
                    .collect(),
                weapons: [
                    &rocket_model,
                    &mine_model,
                    &bomb_model,
                    &cannon_model,
                    &leach_ball_model,
                ]
                .into_iter()
                .flatten()
                .cloned()
                .collect(),
            },
        )
    })
    .flatten();
    // **Built here rather than below, because whether it built decides the
    // fallback.** A `.rcsmodel` that will not decode is the same outcome for a
    // race as none at all - the derived ribbon - and Wipeout 2048 made the
    // distinction matter: it ships one beside every circuit, in a container
    // that is not HD's, and that used to stop the race. The report says which.
    // The pads read the same geometry as the track model and nothing the model builds, so they
    // go beside it; whether the model built decides below whether their result is used.
    // The track model and the pads name the same floor and pad textures: each decodes once
    // between them (`mesh::rcs::shared_pictures`).
    let pictures = mesh::rcs::shared_pictures::SharedPictures::default();
    let pads_job = match &ps3_geometry {
        Some(geometry) if !mesh::rcs::psp2::is_psp2(geometry) => Some(pads::PadsJob::start(
            options,
            &track,
            &track_blob,
            geometry,
            store,
            &pictures,
        )),
        _ => None,
    };
    let model_build = oag_assets::load_trace::span("track model build");
    let (rcs_model, mut behind_glass) = pictures.scoped(|| {
        geometry::track_model(
            &mut archives,
            &track,
            &track_blob,
            &ps3_geometry,
            geometry_name.as_deref(),
            title.looks,
            options.mode,
            store,
            options.water,
            geometry::hidden_pads(
                hides_circuit_pads,
                options.weapons_on(),
                // A circuit drawn from its own geometry is a disc one, with no table.
                options.weapon_pad_mask(title, &oag_trackfile::PadRules::default()),
                // The sim's answer; a circuit with no speed pads has none to hide.
                !setup.speedup_pads.is_empty(),
            ),
            &mut report,
        )
    });
    drop(model_build);
    // The target's size is the original's, or a fraction of it
    // (`graphics.reflection_resolution`); a circuit with no target has nothing to resize.
    if !behind_glass.groups.is_empty() || behind_glass.mirror.is_some() {
        behind_glass.resolution = options.reflection_resolution;
        let (original, size) = (behind_glass.size, behind_glass.drawn_size());
        if options.reflection_resolution.is_auto() {
            report.push(match options.reflection_timed {
                Some(true) => format!(
                    "{track}: the glass and sea target starts at {}x{} under reflection resolution \
                     auto, and steps to half and quarter by its own timed cost",
                    original.0, original.1
                ),
                Some(false) => format!(
                    "{track}: the glass and sea target stays at {}x{} under reflection resolution \
                     auto: nothing times its pass here, so there is no cost to step it by",
                    original.0, original.1
                ),
                None => format!(
                    "{track}: the glass and sea target starts at {}x{} under reflection resolution \
                     auto, and steps to half and quarter by its own timed cost where the frame loop \
                     can time it",
                    original.0, original.1
                ),
            });
        } else if size != original {
            report.push(format!(
                "{track}: the glass and sea target is {}x{} at reflection resolution {} (the \
                 original's is {}x{})",
                size.0, size.1, options.reflection_resolution, original.0, original.1
            ));
        }
    }
    report.extend(bloom_note(&track, options.bloom, title.looks.reduced_bloom));
    stages::checkpoint()?;
    let ribbon = options.ribbon
        || drawn.is_some()
        || (oag_vex::vex::geometry_is_external(&track_blob) && rcs_model.is_none());
    // **Everything else built out of the track `.vex` is PSP-shaped geometry.**
    // The sky and the per-node visibility read a `Mesh`-layout payload, which a
    // PS3 file does not have - its `Skycube` is in the `.rcsmodel` too, keyed
    // by a hash this project has not tied back to that class. So they are
    // skipped on a PS3 source for the same reason they are skipped on a
    // ribbon build, and reported the same way: absent, not invented.
    let vex_geometry = !ribbon && rcs_model.is_none();
    // Whether the `.rcsmodel` *built*, not merely whether one was found: a sibling
    // that will not decode falls back to the ribbon.
    let rcs_drawn = rcs_model.is_some();
    // Both pad classes, decoded once and shared between the two blocks below. Only
    // HD's node tree has a recovered `Speedup Pad`/`Weapon Pad` class id; a 2048
    // source stays `(None, None)`, as `sky_model`'s own HD/2048 split just past it.
    let pad_models = oag_assets::load_trace::span("pad models: wait");
    let (ps3_pad_model, ps3_weapon_pad_model) = match (&ps3_geometry, pads_job) {
        (Some(geometry), Some(job)) if rcs_drawn => pictures.scoped(|| {
            job.finish(
                &mut archives,
                &track,
                &track_blob,
                (geometry, store),
                &mut report,
            )
        })?,
        _ => (None, None),
    };
    drop(pad_models);

    let mut track_model = if let Some(model) = rcs_model {
        model
    } else if ribbon {
        drawn
            .take()
            .unwrap_or_else(|| track_render::build_model(&label, ai))
    } else {
        let mut track_model = mesh::build_with_textures(&track, &track_blob, None)?;
        // Same PS2 signature and the same directory-position heuristic as the
        // ship above. Checked separately for tracks specifically (not just
        // assumed from the ship result): the entry directly before a track's
        // own `.vex` decodes as a texture set with the same entry count as the
        // model's `Texture` nodes on 27 of the 32 `<n>_Track`/`track_reversed`
        // pairs on the PS2 disc, off by only 1-2 slots (never more) on the
        // rest - see `docs/formats/ps2-texture.md`.
        if !track_model.textures.is_empty()
            && track_model.textures.iter().all(Option::is_none)
            && let Some(external) = ps2_texture_set(&mut archives, &track)
        {
            track_model = mesh::build_with_textures(&track, &track_blob, Some(&external))?;
            ps2_track_textures = Some(external);
        }
        water::apply(&mut track_model, options.water, title, &track, &mut report);
        track_shadow::apply(
            &mut track_model,
            &track_blob,
            (title, archives.layout.platform),
            &mut report,
        );
        geometry::with_batch_cull(track_model, title.looks, archives.layout.platform)
    };
    environment::settle_spots(&mut archives, &track, &mut track_model, &mut report);
    pads::match_pad_bars(
        &mut track_model,
        &track_blob,
        &pads_armed.weapon,
        &mut report,
    );
    // HD's zoom-streak ring on a title that draws none of its own: the player's
    // `graphics.boost_zoom`, honoured only where the title offers it. Chosen, not
    // measured - see `crate::zoom`.
    let borrowed_zoom = options.boost_zoom.filter(|_| title.race.borrows_zoom_ring);
    report.append(&mut staging_report);
    let mut probes = if geometry_name
        .as_deref()
        .is_some_and(mesh::rcs::siblings::is_zone_model)
        && options.add_on_campaign.is_none()
    {
        // The original asks for `trackZonek.probes` there and the disc spells it
        // `trackZone.probes`, so its crafts run without (`docs/rendering/2048-zone-composite.md`,
        // "The hull's light"). An HD or Fury Campaign cell is outside that family and keeps the
        // circuit's own.
        crate::env_probes::Baked::default()
    } else {
        environment::read_probes(&mut archives, &track, ps3_geometry.as_deref(), &mut report)
    };
    if options.mode == oag_race::Mode::Zone
        && title.race.zone_frame.is_some_and(|f| !f.hull_maps_drawn)
        && let Some(sh) = probes.sh.as_mut()
    {
        sh.without_maps();
    }
    let scene_lights = probes
        .hd
        .as_ref()
        .map(oag_vex::probes::Probes::scene_lights);
    // `fc01_dummy`'s pixel is the circuit's fog colour, which only the staging
    // knows: write it into the vertices that carry the placeholder.
    environment::fill_flat_fog(
        &mut track_model,
        authored_fog,
        light.output_scale,
        zone_grade
            .as_ref()
            .is_some_and(crate::zone_grade::ZoneGrade::fogs_placeholder),
        zone_grade
            .as_ref()
            .is_some_and(crate::zone_grade::ZoneGrade::paints_growing),
        &mut report,
    );
    let spu_vertex_lights = engine_light::spu_vertex_lights_enabled(
        &mut archives,
        &track,
        ps3_geometry.is_some(),
        &mut report,
    );
    // The track's authored fog volumes. Empty for a ribbon build, and empty for
    // the four circuits that author no `fogCube` at all - both ordinary, and
    // both meaning the race renders unfogged.
    let fog_volumes = if !vex_geometry {
        Vec::new()
    } else {
        let nodes = oag_vex::vex::nodes(&track_blob).unwrap_or_default();
        let volumes = oag_vex::fog::volumes(&track_blob, &nodes);
        report.push(match volumes.first() {
            None => "the track authors no fogCube; the race is unfogged".to_string(),
            Some(v) => format!(
                "fog: {} volume(s), {:.0} units across, {:.0}..{:.0} at the near end",
                volumes.len(),
                v.edge,
                v.near_end.near,
                v.near_end.far,
            ),
        });
        volumes
    };

    stages::checkpoint()?;
    oag_assets::load_trace::phase("sky and pad models");
    // The ribbon build draws an invented surface rather than the disc's art, so
    // it gets no sky either: the two belong to the same "show what shipped" mode.
    let sky_scene = (title, options.mode, store);
    // A circuit's own table takes the dome with its sun flare gone; a circuit graded by the
    // title-wide fallback takes the dome alone.
    let own_stage_sky = matches!(
        options.mode,
        oag_race::Mode::Zone | oag_race::Mode::ZoneBattle
    ) && zone_grade
        .as_ref()
        .is_some_and(crate::zone_grade::ZoneGrade::draws_stage_sky);
    let fallback = zone_grade
        .as_ref()
        .and_then(crate::zone_grade::ZoneGrade::fallback);
    let stage_sky =
        own_stage_sky || (options.mode.on_zone_mask() && fallback.is_some_and(|f| f.stage_sky));
    let mut sky_model = if let Some(geometry) = &ps3_geometry {
        environment::ps3_sky_model(
            &mut archives,
            &track,
            geometry,
            sky_scene,
            stage_sky,
            &mut report,
        )
    } else if let Some(sky) = foreign_art.own_sky.take() {
        Some(sky)
    } else if let Some(entry) = &foreign_art.sky {
        track_art::foreign_sky(&mut archives, entry, &mut report)
    } else if let Some(sky) =
        track_art::host_zone_sky(&mut archives, &track, sky_scene, &mut report)
    {
        Some(sky)
    } else if !vex_geometry {
        None
    } else {
        let mut sky = mesh::build_sky(&track, &track_blob, ps2_track_textures.as_ref())?;
        mesh::unlit_sky(&mut sky, &mut report);
        if sky.indices.is_empty() {
            report.push(unrecovered_or_absent(
                track_classes,
                track_classes.skycube,
                "Skycube",
                "the sky stays black",
            ));
            None
        } else {
            report.push(format!(
                "drawing the track's sky: {} triangle(s), {} material(s)",
                sky.indices.len() / 3,
                sky.draws.len() + sky.alpha_tested_draws.len() + sky.transparent_draws.len(),
            ));
            Some(sky)
        }
    };

    // The sky's reflection map is built beside the rest of the load, so the scene finds it ready.
    let sky_map = super::sky_map::SkyMapJob::start(
        sky_model.as_ref(),
        mesh::vex_water::is_tagged(&track_model),
    );

    // Same reasoning as the sky: a ribbon build shows an invented surface, so it
    // shows none of the disc's art meshes, pads included. The PS3 path is
    // `ps3_pad_model`, decoded above beside `ps3_weapon_pad_model` - see
    // `pads::ps3_pad_models`' own doc comment for why HD needs a pass of its
    // own rather than reusing `mesh::build_pads`' PSP-shaped one.
    let pad_model = if ps3_pad_model.is_some() {
        ps3_pad_model
    } else if !vex_geometry {
        foreign_art.pads.take()
    } else {
        let pads = mesh::build_pads(&track, &track_blob, ps2_track_textures.as_ref())?;
        if pads.indices.is_empty() {
            report.push(unrecovered_or_absent(
                track_classes,
                track_classes.speedup_pad,
                "Speedup Pad",
                "no pad plates are drawn",
            ));
            None
        } else {
            report.push(format!(
                "drawing the track's speedup pads: {} triangle(s), {} material(s)",
                pads.indices.len() / 3,
                pads.draws.len() + pads.alpha_tested_draws.len() + pads.transparent_draws.len(),
            ));
            Some(pads)
        }
    };
    // The pickup pads, kept separate for the reason `mesh::build_weapon_pads`
    // gives: a merged buffer could not show one gameplay object without the
    // other. **Nothing hands anything out yet** - see the roadmap.
    // **Decoded here regardless of `options.mode`.** Whether it actually reaches
    // the screen is a `Scene::new` decision, not this one - see its own comment
    // and `Mode::weapons_enabled`. Keeping the decode unconditional is what lets
    // `the_weapon_pads_are_drawn_where_they_trigger` check the geometry against
    // the trigger volumes on every mode's own default `Options`, and it mirrors
    // the original's own order: `World_CollectNodeLists` always walks the tree
    // before anything asks whether weapons are on. The PS3 path is
    // `geometry::weapon_pad_model` - see its own doc comment for why.
    stages::checkpoint()?;
    let weapon_pad_model = if rcs_drawn {
        geometry::weapon_pad_model(ps3_weapon_pad_model, options.weapons_on(), &mut report)
    } else if !vex_geometry {
        crate::foreign::art::weapon_pads(&mut foreign_art, options.weapons_on(), &mut report)
    } else {
        let pads = mesh::build_weapon_pads(&track, &track_blob, ps2_track_textures.as_ref())?;
        if pads.indices.is_empty() {
            report.push(unrecovered_or_absent(
                track_classes,
                track_classes.weapon_pad,
                "Weapon Pad",
                "no pickup plates are drawn",
            ));
            None
        } else {
            report.push(format!(
                "{} the track's weapon pads: {} triangle(s), {} material(s)",
                if options.weapons_on() {
                    "drawing"
                } else {
                    "decoded but not drawing (weapons off in this mode)"
                },
                pads.indices.len() / 3,
                pads.draws.len() + pads.alpha_tested_draws.len() + pads.transparent_draws.len(),
            ));
            Some(pads)
        }
    };
    report.push(format!(
        "drawing the track's {}: {} triangle(s), radius {:.0}",
        match (vex_geometry, rcs_drawn) {
            (true, _) => "art meshes",
            (false, true) => "art meshes out of the .rcsmodel beside it",
            (false, false) if track.starts_with("foreign:") => "foreign track model",
            (false, false) => "driveable ribbon",
        },
        track_model.indices.len() / 3,
        track_model.radius
    ));

    // A Detonator race draws its own `Detonator_Pad` on every speed and weapon pad in place of the
    // circuit's own (`docs/ghidra/functions/ps3-hdfury-eu/detonator-emp.md`, "Do the circuit's
    // own pads still draw?"): where the title's pad model loaded, the circuit's two pad models
    // are dropped.
    let circuit_pad_key = craft_title
        .race
        .detonator
        .and_then(|d| d.pads.circuit_weapon_pad_key)
        .filter(|_| options.mode == Mode::Detonator && detonator_objects.is_none());
    let (pad_model, weapon_pad_model) = if let Some(key) = circuit_pad_key {
        // A title with no Detonator pad model: every pad carries the race circuit's own weapon
        // pad, in place of the circuit's speed and weapon pads (`docs/gameplay/detonator-pulse.md`).
        let places: Vec<[f32; 16]> = setup
            .speedup_pads
            .iter()
            .chain(&setup.weapon_pads)
            .map(|pad| pad.to_world)
            .collect();
        match pads::circuit_weapon_pads(&mut archives, title, &track, &places, key, &mut report) {
            Some(model) => (Some(model), None),
            None => (pad_model, weapon_pad_model),
        }
    } else if hides_circuit_pads {
        report.push(
            "detonator: the circuit's own speed and weapon pads are not drawn under the \
             Detonator pad"
                .to_string(),
        );
        (None, None)
    } else {
        (pad_model, weapon_pad_model)
    };
    for model in [
        Some(&liveries[0].hull),
        Some(&track_model),
        sky_model.as_ref(),
        pad_model.as_ref(),
        weapon_pad_model.as_ref(),
    ]
    .into_iter()
    .flatten()
    {
        if let Some(line) = untextured_note(model) {
            report.push(line);
        }
    }
    oag_assets::load_trace::phase("gantry and visibility");
    // Before the visibility build, as the billboard placeholders' strip is: a screen with
    // nothing to show leaves the draw list.
    let brightness = environment::billboard_brightness(&mut archives, &track);
    let mut screens = crate::video_screens::load(
        &mut archives,
        crate::video_screens::Wanted {
            title,
            mode: options.mode,
            track: &track,
            opener: options.screen_video.as_ref(),
            quality: options.advert_cards,
            brightness,
        },
        &mut track_model,
        &mut report,
    );
    let (gantry, visibility, adverts, zone_equaliser) = gantry_visibility::build(
        &mut archives,
        &track,
        &mut track_model,
        &track_blob,
        ai,
        ps3_geometry.as_deref(),
        geometry_name.as_deref(),
        vex_geometry,
        gantry_visibility::adverts_for(title, options.mode, fallback),
        gantry_visibility::gantry_card(title),
        gantry_visibility::zone_shares_texture(title, options.mode, fallback),
        fallback.is_some(),
        options,
        start_position.as_ref(),
        screens.as_mut(),
        &mut report,
    );
    let visibility = visibility.or_else(|| {
        let pvs = foreign_art.sections.take()?;
        Some(TrackVisibility::of_track_file(
            &track_model,
            pvs,
            ai,
            &mut report,
        ))
    });
    // Every stub went to an advert card or the equaliser: nothing to decode the movie for.
    if screens
        .as_ref()
        .is_some_and(crate::video_screens::Screens::is_empty)
    {
        screens = None;
        report.push(
            "video screens: every stub shows an advert card, the movie is closed".to_string(),
        );
    }
    // What `vex_geometry` comes to above with nothing built: an `.rcsmodel` that
    // builds and one that does not both leave it false, so only the request,
    // a foreign track and the file's own export decide it. `pulse_psp` below
    // reads it, and through `track_stats` the finished thrust does.
    debug_assert_eq!(
        vex_geometry, sim_vex_geometry,
        "the sim phase reads the track's own geometry where the view draws it"
    );
    stages::reach(stages::Stage::TrackBuilt)?;

    seams.mark(Seam::CollisionModel, &report);
    oag_assets::load_trace::phase("collision model");
    let collision_model = if options.collision {
        let soup = render_collision::build_model(
            &label,
            &nodes,
            render_collision::Style::Wireframe,
            false,
        );
        report.push(format!(
            "drawing the collision soup: {} triangle(s) as outlines",
            soup.indices.len() / 3
        ));
        Some(soup)
    } else {
        None
    };
    stages::reach(stages::Stage::WorldBuilt)?;
    // The player's own, and reported by `livery::load` beside the hull it was
    // read off. Sparks are slot 0's today - `oag_fx::sparks` triggers off
    // the player's contacts alone - so this takes slot 0's locators rather than
    // carrying eight sets nothing reads.
    oag_assets::load_trace::phase("effects library");
    let collision_fx = liveries[0].collision_fx.clone();
    let absorb_burst = super::absorb::absorb_burst_for(craft_title);
    let absorb_anchors = super::absorb::anchors(absorb_burst, &liveries);
    let mut effects = psys::Library::new();
    // A biased sheet is sampled down every sprite's levels, whoever's sprite it is.
    if title.looks.every_texture_lod_levels() != 0.0 {
        effects.chain_every_sprite();
    }
    let circuit_weather = vex_geometry
        && title
            .looks
            .circuit_weather
            .applies(archives.layout.platform);

    seams.mark(Seam::Effects, &report);
    effect_library::load(
        effect_library::Sources {
            archives: &mut archives,
            craft: &mut craft,
            title,
            craft_title,
            track: &track,
            vex_geometry,
            mode: options.mode,
        },
        &mut effects,
        &mut report,
    );
    effects.repack_if_unplaced();
    let craft_platform = craft_of(&mut craft, &mut archives).layout.platform;
    for name in craft_title.effects.names_on(craft_platform) {
        report.extend(super::assets::sheet_note(name, &effects));
    }
    // The ribbon's texture is a title axis, not a constant: Pulse and Pure name
    // one, HD authors a template whose material names its own - craft content,
    // hence `craft_title`. See `oag_title::exhaust::Exhaust`.
    let (noise, trail_blend, trail_shape) = assets::trail_texture(
        craft_of(&mut craft, &mut archives),
        craft_title,
        &mut report,
    );
    let mods = mod_assets::ModAssets::new(&extension_sources, craft_title, options);
    let (mod_shaders, mod_effects) =
        mods.shaders_and_effects(&mut archives, &mut effects, &mut report);
    let vr_fx = audio::circuit_vr_fx(&mut archives, &track, options.mode);
    let ps2_trail = title.looks.ps2_trail.applies(archives.layout.platform);
    let handles = trail_hits::gate(
        craft_title,
        super::EffectHandles::resolve(craft_title, &effects)
            .with_vr_fx(vr_fx)
            .with_own(mod_effects)
            .with_shaders(mod_shaders),
    );
    if handles.vr_quake() {
        report.push(format!(
            "effects: the circuit's <VrFx> is on: the Quake plays {} with no lift",
            oag_title::engine_effects::QUAKE_VR_EFFECT
        ));
    }
    // The enabled mods' effects on the disc's triggers, after everything else so no sprite
    // on the sheet moves, and over a gated trail hit.
    let trail_colours = crate::taken_effects::TrailColours::read(
        craft_title.exhaust,
        ps2_trail,
        noise.as_ref(),
        trail_shape.as_ref(),
    );
    let handles = crate::taken_effects::load(
        options,
        craft_title,
        craft_of(&mut craft, &mut archives),
        &mut effects,
        trail_colours,
    )
    .lend(handles, &mut report);

    stages::checkpoint()?;
    oag_assets::load_trace::phase("sound banks: wait");
    let (mut sounds, announcer, class_announcer) =
        banks.finish(craft_of(&mut craft, &mut archives), &mut report);
    mods.sounds(&mut sounds, &mut report);
    stages::checkpoint()?;
    oag_assets::load_trace::phase("rumble and track emitters");
    let rumble = crate::rumble_library::load(&mut archives, &mut report);
    let track_emitters = audio::track_emitters(
        &mut archives,
        title.race.sounds,
        &track,
        &track_blob,
        &mut report,
    );

    if trail_shape.is_some() {
        report.push(
            "the ribbon's geometry is HD's own, measured from the running game: a 54-sample \
             three-fin tube in the craft's frame, half-width 0.5, white-to-red vertex ramp, \
             alpha = intensity x speed ramp, u stretched by speed and scrolled by the flare's \
             wrapping phase (docs/ghidra/functions/ps3-hdfury-eu/engine-trail.md)"
                .into(),
        );
        report.push(
            "read and not drawn on HD: the flame spikes' per-shape random flicker \
             (0.65..0.85), the Fury afterburner's second boost blend, and the sprite \
             flare's chromatic fringe and occlusion query (its 4:1 quad, distance \
             fade, cos^32 highlight and alpha walk draw by the traced law, on every \
             craft but the viewing player's - exhaust::hd::Sprite). The flame \
             surface's Speed*time scroll draws now: time is engine shader parameter \
             slot 0, a global seconds clock (renderer.md)"
                .into(),
        );
        report.push(
            "a craft flying into a trail sparks: WO_TRAIL_HITSHIP, red variant when the \
             ribbon's owner is Fury-skinned, spawned every tick on the intruder's hull \
             anchor nearest the contact and carrying half its velocity. The consumer, \
             spawner, colour select, rate and velocity are read; the geometric test is \
             this engine's - RaceView::advance_trail_hits names it"
                .into(),
        );
    }

    oag_assets::load_trace::phase("trail, flare and wake textures");
    // The flare is a title axis too, and a second one rather than a variant of
    // the ribbon's: Pulse and Pure name a sprite texture, HD authors a
    // per-team model - craft content too. See `oag_title::flare::Flare`.
    let flare = assets::flare_texture(
        craft_of(&mut craft, &mut archives),
        craft_title,
        &mut report,
    );
    let flare_sprite = flare_sprite::tuning(
        craft_of(&mut craft, &mut archives),
        craft_title,
        &mut report,
    );

    // The LeachBeam ribbon's own texture - see `assets::leach_beam_texture`.
    // A table that failed to load keeps asking, as it always did.
    let leach_authored = weapons.as_ref().is_none_or(|w| w.leach_beam().is_some());
    let leach_beam_texture = assets::leach_beam_texture(
        craft_of(&mut craft, &mut archives),
        wm.leachbeam_ball.is_some(),
        leach_authored,
        &mut report,
    );

    let magstrip_wake = magstrip_wake::load(
        craft_of(&mut craft, &mut archives),
        (wm, craft_title, options),
        &liveries,
        &mut report,
    );

    oag_assets::load_trace::phase("hud");
    // The plugin list is the craft's title's, and an empty one is a real
    // answer: a title whose front end is unrecovered declares no languages, so
    // the HUD draws its captions as their own `idstring` keys and says so, as
    // it already did for a source whose plugins would not parse.
    let language_plugins = craft_title
        .front_end
        .map_or::<&[&str], _>(&[], |front_end| front_end.language_plugins);
    // **The HUD follows the craft**, art included - `load_hud` reads its
    // atlas, font and sight art out of whichever `Archives` it is given.
    // **`options.language`, not `None`** - see that field's own doc for the
    // bug this closes: every launch site now sets it from the live
    // `settings::Settings::language` before `load` ever runs.
    let mod_icons = crate::extensions::mod_icons(
        &extension_sources,
        &craft_title.slug(),
        options.foreign_track.as_deref(),
        &mut report,
    );
    let hud = load_hud(
        craft_of(&mut craft, &mut archives),
        craft_title,
        options.mode,
        language_plugins,
        options.language.as_deref(),
        options,
        &track,
        crate::hud::SplitViews::of(options),
        &mod_icons,
        &mut report,
    );
    let row_names = roster::row_names(
        craft_of(&mut craft, &mut archives),
        craft_title,
        slot_teams,
        &setup.row_teams,
        &hud.strings,
    );

    // The countdown's `<Mode3D><Model>` mesh and the medals' `<ImageModel>`s - see `load::countdown`.
    // Read from the same disc as the HUD that places them: the craft's (ADR-0112).
    let start_art = countdown::models(&hud, craft_of(&mut craft, &mut archives), &mut report);
    let medal_rig = title.race.detonator.and_then(|detonator| {
        let ps4 = title
            .front_end
            .and_then(|front_end| front_end.model_lighting);
        detonator
            .medal_rig
            .value
            .map(|path| (path, ps4.is_some_and(|lighting| lighting.ps4)))
    });
    let medal_models = countdown::medal_models(
        &hud,
        craft_of(&mut craft, &mut archives),
        medal_rig,
        &mut report,
    );
    stages::reach(stages::Stage::CraftsBuilt)?;
    oag_assets::load_trace::phase("cockpit, intro and clouds");
    let circuit_fx = vex_geometry
        && title
            .looks
            .circuit_effects
            .applies(archives.layout.platform);
    let road_ripple = vex_geometry && title.looks.road_ripple.applies(archives.layout.platform);
    let pre_race = intro::rule(title, &archives).filter(|_| !ribbon);
    let hull_lights = vex_geometry && title.looks.hull_lights.applies(archives.layout.platform);
    // A track file authors a surface's glow and shine itself, and the hulls and plumes on it stamp
    // the mask as on a disc circuit.
    let own_surfaces = vex_geometry || options.foreign_track.is_some();
    let psp_glow_mask = own_surfaces && title.looks.psp_glow_mask.applies(archives.layout.platform);
    let track_module = modules.has_track_module();
    let sight = super::Sighting::of(&hud);
    // The simulation's lock grid is the title's and never the HUD STYLE's: a skin authored on
    // another grid (`oag_title::HudSkin::grid`) moves only the drawn reticle.
    let title_grid = title
        .race
        .circuit_lineage(&track)
        .and_then(|lineage| lineage.grid)
        .unwrap_or(archives.layout.platform);
    debug_assert!(
        hud.space != oag_display::space::Space::of(title_grid)
            || sight.lock_screen == setup.sight.lock_screen,
        "the HUD's lock grid is the one the simulation was given"
    );
    debug_assert_eq!(
        (sight.leach_law, sight.chase_gain, sight.span),
        (
            setup.sight.leach_law,
            setup.sight.chase_gain,
            setup.sight.span
        ),
        "the HUD's lock law is the one the simulation was given"
    );

    seams.mark(Seam::Flyby, &report);
    let cockpit_hit_noise =
        weapon_models::load_cockpit_hit(craft_of(&mut craft, &mut archives), wm, &mut report);
    let destroy_stations = if foreign_art.cameras.is_empty() {
        super::destroy_camera::stations(
            circuit_fx,
            &title.destroyed.value.camera,
            &track_blob,
            &mut report,
        )
    } else {
        std::mem::take(&mut foreign_art.cameras)
    };
    let intro_camera = intro::read(&mut archives, &track, options, pre_race, &mut report);
    let intro_voice = intro::read_voice(&mut archives, title, &track, pre_race, &mut report);

    seams.mark(Seam::Finish, &report);
    // Part of the HUD, so the craft's title's, out of its disc (ADR-0113).
    let mut now_playing = crate::now_playing::View::read(
        craft_of(&mut craft, &mut archives),
        craft_title,
        &hud,
        &mut report,
    );
    if let Some(song) = options.hud.as_ref().and_then(|hud| hud.song.as_ref()) {
        match now_playing.as_mut() {
            Some(view) => view.pin(song),
            None => {
                report.push("now playing: --hud-song given, but the title has no display".into())
            }
        }
    }
    if options
        .hud
        .as_ref()
        .is_some_and(|hud| hud.head_to_head.is_some())
        && let Some(gap) = crate::hud::head_to_head_pin_gap(hud.layout.as_ref())
    {
        log::warn!("--hud-head-to-head: {gap}");
        report.push(format!("--hud-head-to-head: {gap}"));
    }
    let demo_overlay = intro::read_demo_screen(&mut archives, title, options, &hud, &mut report);
    let track_panel = intro::read_panel(
        &mut archives,
        title,
        &track,
        pre_race,
        options.language.as_deref(),
        &mut report,
    );
    let look = title.clouds.filter(|_| !ribbon);
    let clouds = cloud_layer(&mut archives, &track_blob, look, options.mode, &mut report);
    let cannon_quad_textures =
        weapon_models::cannon_quads(craft_of(&mut craft, &mut archives), wm, &mut report);
    let ghost_static =
        weapon_models::load_ghost_static(craft_of(&mut craft, &mut archives), wm, &mut report);
    let native_crafts = flare_sprite::native_crafts(craft_title, slot_teams);
    let detonator = (craft_title.race.detonator).filter(|_| options.mode == Mode::Detonator);
    let view = ViewSetup {
        trail_sparks: options.trail_sparks,
        request: Some(options.replay_setup_on(&track)),
        active_mods,
        race_mods,
        row_names,
        campaign_event: false,
        score_pass: None,
        zone_target: None,
        hd_trail: trail_shape.is_some().then_some(hd_trail_red),
        ps2_trail,
        shield_targets: roster::shield_targets(
            options,
            craft_title,
            (craft_of(&mut craft, &mut archives).layout.platform, &track),
            (&liveries, shield_cockpit_alpha),
        ),
        shield_palette: roster::shield_palette(
            options,
            craft_title,
            (craft_of(&mut craft, &mut archives).layout.platform, &track),
        ),
        hd_plasma_blast: wm.plasma_blast_hd.is_some(),
        plasma_blast_law: wm.plasma_blast_pulse.map(|blast| blast.law),
        disruptor_halo_law: wm.disruptor_halo,
        disruptor_craft_law: wm.disruptor_craft,
        hd_bomb_blast: wm.bomb_blast_hd.is_some(),
        bomb_shockwave_fades: wm.bomb_blast_pulse.is_some_and(|b| b.shockwave_fades),
        hd_missile_blast: wm.missile_blast_hd.is_some()
            || wm
                .missile_trail
                .is_some_and(|trail| trail.blast_streak.is_some()),
        weapon_lights: craft_title.weapon_lights,
        detonator_cannon_lights: options.mode == Mode::Detonator
            && craft_title
                .race
                .detonator
                .is_some_and(|detonator| detonator.cannon_lights),
        detonator_rounds_as_cannon: options.mode == Mode::Detonator
            && craft_title
                .race
                .detonator
                .is_some_and(|detonator| detonator.objects.is_none()),
        detonator_emp_repulsor: options.mode == Mode::Detonator
            && craft_title
                .race
                .detonator
                .is_some_and(|detonator| detonator.emp_borrows_repulsor),
        score_popup_style: match options.mode {
            Mode::Detonator => craft_title
                .race
                .detonator
                .and_then(|detonator| detonator.floats_score.value),
            _ => eliminator_popups,
        },
        detonator_emp_light: options.mode == Mode::Detonator
            && craft_title
                .race
                .detonator
                .is_some_and(|detonator| detonator.emp_light),
        detonator_mine_reach: mine_model
            .as_ref()
            .filter(|_| options.mode == Mode::Detonator && detonator_objects.is_none())
            .map(crate::detonator_look::model_reach),
        detonator_mine_spin: detonator.and_then(|d| d.mine_spin),
        detonator_bomb_spin: detonator.and_then(|d| d.bomb_spin),
        detonator_ammo_gauge: craft_title
            .race
            .detonator
            .and_then(|detonator| detonator.ammo_gauge)
            .filter(|_| options.mode == Mode::Detonator),
        detonator_hull_charge: craft_title
            .race
            .detonator
            .and_then(|detonator| detonator.hull_charge)
            .filter(|_| options.mode == Mode::Detonator),
        screen_flash: craft_title.looks.measured_draws.applies(craft_platform),
        quake_flash: craft_title.effects.quake_look.flash,
        craft_blast_carry: craft_title.effects.craft_blast_carry.is_some(),
        plasma_head_unscaled: craft_title.effects.plasma_head_unscaled.is_some(),
        plasma_launch_carried: crate::plasma_launch::carried(
            craft_title,
            options.add_on_campaign.as_deref(),
        ),
        cannon_ports: if craft_title.hd_lineage_event(options.add_on_campaign.as_deref()) {
            Vec::new()
        } else {
            liveries.iter().map(|livery| livery.cannon_flash).collect()
        },
        bomb_effects: craft_title.effects.bomb_effects,
        mine_glow: craft_title.effects.mine_glow,
        shockwaves: craft_title.effects.shockwaves,
        ripples: craft_title.effects.ripples,
        absorb_burst,
        absorb_anchors,
        hit_spark_anchors: super::hit_sparks::anchors(craft_title, &liveries),
        weapon_spark_anchors: super::hit_sparks::weapon_anchors(craft_title, &liveries),
        floor_contact_sparks: craft_title.floor_contact_sparks,
        cockpit_hit_noise,
        wreck_anchors: super::wreck_fx::anchors(craft_title, &liveries),
        zone_end: liveries.first().and_then(|livery| livery.zone_end.clone()),
        ship_debris: liveries
            .first()
            .and_then(|livery| livery.ship_debris.clone()),
        ship_debris_spec: craft_title.destroyed.value.ship_debris,
        // Pulse's ship shockwave goes with its blast; HD's is thrown on a different edge and its
        // shockwave is unread.
        wreck_shockwave: craft_title
            .effect_on(oag_title::Trigger::WreckExplosion)
            .is_some()
            && craft_title.destroyed.value.blast_at == oag_title::destroyed::BlastAt::DwellEnd,
        wreck_blast_carry: craft_title
            .effects
            .wreck_blast_carry
            .map(|carry| carry.factor),
        destroy_stations,
        intro_camera,
        intro_voice,
        sight,
        magstrip_wake: magstrip_wake.anchors,
        magstrip_pob: wm.magstrip_pob,
        water,
        leach_strip: magstrip_wake.leach_anchors,
        missile_trail: magstrip_wake.missile_trail,
        wingtip: magstrip_wake.wingtip,
        airbrake_graphics,
        chase_close,
        internal,
        backward,
        nozzles: liveries.iter().map(|livery| livery.nozzle).collect(),
        nozzle_axes: liveries.iter().map(|livery| livery.nozzle_axis).collect(),
        engine_lights: engine_light::per_slot(&liveries, title, &track),
        spu_vertex_lights,
        hull_points: oag_mesh_render::mesh_render::HullPointLights::none(),
        hull_ambient_fixed: false,
        spark_anchors: liveries
            .iter()
            .map(|livery| livery.collision_fx.iter().map(|a| a.position).collect())
            .collect(),
        collision_fx,
        flare_sprite,
        flame: flare_sprite::flame(craft_title),
        ribbon: flare_sprite::ribbon(craft_title),
        native_crafts,
        no_ribbon: flare_sprite::without_ribbon(craft_title, native_crafts),
        wakes: flare_sprite::wakes(craft_title, native_crafts),
        flare_delays: flare_sprite::delays(craft_title, slot_teams),
        scenery_fx: Default::default(),
        scene_lights,
        effects,
        handles,
        sounds,
        track_emitters,
        announcer,
        class_announcer,
        rumble,
        zoom_ring: title.race.zoom_ring.or(borrowed_zoom),
        zoom_borrowed: borrowed_zoom.is_some(),
        mine_blast_colours: craft_title
            .effects
            .mine_blast_recolour
            .and(zone_grade.as_ref())
            .map(crate::zone_grade::ZoneGrade::detonator_mine_rgba8)
            .unwrap_or_default(),
        capture_hud: options.hud.clone(),
        hud_waits_for_go: title
            .race
            .hud_waits_for_go
            .value
            .contains(&options.mode.name()),
        look_back_hides_hud: title.race.look_back_hides_hud.value,
        hull_shake: title.race.hull_shake.map(|shake| shake.value),
        hull_draw_factor: crate::camera::hull_draw_factor(craft_title, options.mode),
        now_playing,
        world_clock_offset: options.world_clock_offset,
        gantry_seconds: options.gantry_seconds,
        flame_seconds: options.flame_seconds,
        camera_override: options.camera,
        fov_override: options.fov_override,
        track_sections: visibility.as_ref().and_then(|v| v.pvs().cloned()),
    };
    sky_map.finish(&mut sky_model);
    let mut loaded = Box::new(Loaded {
        started: None,
        title,
        circuit: track.clone(),
        platform: archives.layout.platform,
        serial: archives.layout.serial.clone(),
        setup,
        view,
        modules,
        demo_overlay,
        hud,
        track_panel,
        track_stats,
        track_model,
        behind_glass,
        billboards: crate::adverts::Billboards {
            gantry,
            adverts,
            screens,
            zone_equaliser,
            zone_equaliser_bars: title.adverts.is_some_and(|spec| spec.zone_equaliser_bars),
            quality: options.advert_cards,
        },
        collision_model,
        sky_model,
        pad_model,
        weapon_pad_model,
        fog_volumes,
        clouds,
        light,
        circuit_lighting: options.circuit_lighting,
        probes,
        authored_fog,
        hd_bloom,
        early_pipelines: Default::default(),
        omega_tonemap,
        wo_composite,
        zone_grade,
        liveries,
        rocket_model,
        cannon_model,
        mine_model,
        bomb_model,
        plasma_blast_models,
        bomb_blast_models,
        leach_ball_model,
        shield_cockpit: roster::own_cockpit(shield_cockpit, options, craft_title),
        start_art,
        medal_models,
        visibility,
        flare,
        leach_beam_texture,
        ribbon_textures: magstrip_wake.textures,
        noise,
        trail_blend,
        trail_shape,
        cannon_quad_textures,
        ghost_static,
        shadows: crate::shadow::Assets {
            ship_axis: ship_shadow_axis.or(shadows.ship_axis),
            ..shadows
        },
        // Overwritten by `load_event` on the one path that has an event
        // name to carry - see `Loaded::campaign_2048_event`'s own doc.
        campaign_2048_event: None,
        watched_event: None,
        ripples: ripple::Ripples::default(),
        report,
    });
    let track_shine = {
        let platform = archives.layout.platform;
        let track_shine =
            own_surfaces && options.track_shine && title.looks.track_shine.applies(platform);
        if !track_shine {
            loaded.track_model.shine_draws.clear();
        } else if !title.looks.track_shine_weighted.applies(platform) {
            oag_mesh::mesh::shine_pass::unweight(&mut loaded.track_model);
        }
        track_shine
    };
    if own_surfaces {
        water::attach_reflection(&mut loaded, options, &track);
    }
    caustic::attach(
        &mut loaded,
        &mut archives,
        title,
        vex_geometry && options.water != oag_display::display::Water::Off,
    );
    // The circuit's lights colour the hull's extra pass where the craft's title does so.
    let shine_lit = craft_title.looks.hull_shine_lit.applies(craft_platform);
    pulse_psp::finish(
        &mut loaded,
        (circuit_fx, circuit_weather, road_ripple, hull_lights),
        shine_lit,
        psp_glow_mask,
        track_shine,
        &track_blob,
        (&mut archives, &track, title),
    );
    {
        loaded.view.scenery_fx.bloom_under_hud = psp_glow_mask
            && title
                .looks
                .bloom_under_hud
                .applies(archives.layout.platform);
    }
    if vex_geometry && title.looks.lens_flare.applies(archives.layout.platform) {
        loaded.view.scenery_fx.lens_flare =
            lens_flare::read(&track_blob, &mut loaded.report).map(Box::new);
    }
    if let Some(flare) = title.sun_flare.filter(|_| !own_stage_sky) {
        loaded.view.scenery_fx.sun_flare =
            sun_flare::read(&mut archives, &track, flare, &mut loaded.report).map(Box::new);
    }
    if track_module && loaded.view.scenery_fx.weather.is_none() {
        pulse_psp::place_driven_weather(&mut loaded, title, &mut archives);
    }
    loaded.view.scenery_fx.big_screen = foreign_art.big_screen.map(Box::new);
    if foreign_art.lens_flare.is_some() {
        loaded.view.scenery_fx.lens_flare = foreign_art.lens_flare.map(Box::new);
    }
    {
        loaded.view.scenery_fx.sun = foreign_art.sun_shadow;
        (
            loaded.view.scenery_fx.sun_turn,
            loaded.view.scenery_fx.flare_turns,
        ) = (foreign_art.sun_turn, foreign_art.flare_turns);
        if let Some(hull) = foreign_art.hull
            && title.looks.hull_lights.applies(archives.layout.platform)
        {
            // A track file's own light through the host title's hull law
            // (ADR-0076 decision 12); HD-family hosts are not wired.
            loaded.light.hull = hull;
            loaded
                .report
                .push("hull lights: the track file's ambient and sun, the host's GE rig".into());
        }
    }
    lod_bias::finish_effects(&mut loaded, title.looks.every_texture_lod_levels());
    // After `finish_effects`, which sets the LOD bias the sprites take from the texture. They
    // draw in the sun flare's pass (their visibility query reads this frame's depth there), so
    // a circuit with no sun flare still gets the pipeline.
    if loaded.view.flare_sprite.has_query() {
        sun_flare::attach_sprites(
            &mut loaded.view.scenery_fx.sun_flare,
            loaded.flare.as_ref(),
            &mut loaded.report,
        );
    }
    pulse_ps2::finish(
        &mut loaded,
        own_surfaces && pulse_ps2::is_pulse_ps2(title, &archives),
    );
    loaded.early_pipelines = crate::scene::early::finish(craft_pipelines);
    loaded.report = super::seams::weave(sim_report, &sim_seams, loaded.report, &seams);
    closing_report::finish(&mut loaded.report, &mut archives, craft.as_mut());
    Ok(loaded)
}
