//! The passes of a view ahead of its scene pass, recorded by one loop over the plan's
//! ([`Scene::record_prepare`]), and the uniform writes two of them need first.

use oag_render::pvs::VisibleSet;

use super::super::frame_plan::{PreparePass, note_recorded};
use super::super::motion::Snapshot;
use super::*;
use crate::drawable::{TrackCull, ViewBlock};

/// What the view's uniform writes and its passes read of the camera.
#[derive(Clone, Copy)]
pub(super) struct ViewCamera<'a> {
    pub(super) race: &'a Race,
    pub(super) settings: &'a ViewSettings<'a>,
    pub(super) block: ViewBlock,
    pub(super) seconds: f32,
    pub(super) projection: Mat4,
    /// The jittered, and in a portal obliquely clipped, matrix the view draws with.
    pub(super) view_projection: Mat4,
    pub(super) prev_vp: Mat4,
    /// The unjittered one.
    pub(super) section_view: Mat4,
    pub(super) prev: &'a Snapshot,
    pub(super) frustum: Option<&'a Frustum>,
    pub(super) visible_set: Option<&'a VisibleSet>,
    pub(super) chunk_set: Option<&'a ChunkSet>,
}

/// The scene uniforms a view composes: the circuit's, the craft's and the weapons'.
pub(super) struct ViewScenes {
    pub(super) scene: mesh_render::Scene,
    pub(super) ship_scene: mesh_render::Scene,
    pub(super) weapon_scene: mesh_render::Scene,
}

/// What [`Scene::record_prepare`] leaves for the rest of the view.
pub(super) struct Prepared {
    pub(super) scenes: ViewScenes,
    /// What the glass or reflection view drew.
    pub(super) behind_glass: SceneStats,
}

impl Scene {
    /// The plan's passes ahead of the view's scene pass, in the plan's order, each into a
    /// target of its own.
    ///
    /// Two of them need the view's uniform writes: the glass draws with the composed scene
    /// uniforms, and the probe blend takes its jobs from the hulls' uniforms. Both are written
    /// when the first pass that needs them is reached, or after the loop. The scene uniform
    /// reports a shadow strength only once the map has casters, so it is composed after the
    /// shadow entry: composed before it, a first frame (the only one a `--screenshot` draws)
    /// reads an empty map at zero strength.
    pub(super) fn record_prepare(
        &self,
        uploads: &Uploads<'_>,
        encoder: &mut wgpu::CommandEncoder,
        steps: &Steps,
        view: &ViewCamera<'_>,
    ) -> Prepared {
        let mut composed: Option<ViewScenes> = None;
        let mut hulls_written = false;
        let mut behind_glass = SceneStats::default();
        oag_gpu::perfprobe::mark("camera");
        while let Some(pass) = steps.next_prepare() {
            match pass {
                PreparePass::ShadowMaps => {
                    self.render_shadow_passes(
                        uploads,
                        encoder,
                        view.race,
                        view.settings.shadows,
                        view.frustum,
                    );
                    oag_gpu::perfprobe::mark("shadow-maps");
                    note_recorded(PassKind::ShadowMaps);
                }
                PreparePass::AdvertCards => {
                    self.draw_advert_cards(uploads, encoder, view);
                    oag_gpu::perfprobe::mark("scenery-anims");
                    note_recorded(PassKind::AdvertCards);
                }
                PreparePass::Glass(glass) => {
                    let scenes =
                        composed.get_or_insert_with(|| self.compose_view_scenes(uploads, view));
                    behind_glass = self.render_behind_glass(
                        uploads,
                        encoder,
                        view.block,
                        &scenes.scene,
                        (
                            view.section_view,
                            view.race.view.camera_position(&view.race.core),
                            view.seconds,
                            glass.role != ViewRole::Reflection { drawn: false },
                        ),
                        TrackCull {
                            sections: self.visibility.as_ref().map(|v| &v.sections),
                            set: view.visible_set,
                            chunks: view.chunk_set,
                            frustum: view.frustum,
                        },
                    );
                    oag_gpu::perfprobe::mark("glass");
                    note_recorded(PassKind::Glass);
                }
                PreparePass::ProbeBlend => {
                    let scenes =
                        composed.get_or_insert_with(|| self.compose_view_scenes(uploads, view));
                    if !std::mem::replace(&mut hulls_written, true) {
                        self.write_view_hulls(uploads, view, scenes);
                    }
                    // The blend of the hulls' environment probes those uniforms name.
                    if let Some(probes) = &self.env_probes {
                        probes.flush(uploads, encoder);
                    }
                    note_recorded(PassKind::ProbeBlend);
                }
            }
        }
        let scenes = composed.unwrap_or_else(|| self.compose_view_scenes(uploads, view));
        if !hulls_written {
            self.write_view_hulls(uploads, view, &scenes);
        }
        Prepared {
            scenes,
            behind_glass,
        }
    }

    /// The advert cards, which draw into textures of their own with passes of their own.
    fn draw_advert_cards(
        &self,
        uploads: &Uploads<'_>,
        encoder: &mut wgpu::CommandEncoder,
        view: &ViewCamera<'_>,
    ) {
        let ViewCamera {
            race,
            seconds,
            frustum,
            ..
        } = *view;
        let anim_seconds = view.settings.anim_seconds;
        let (set, chunks) = (view.visible_set, view.chunk_set);
        // The cards draw into textures of their own with passes of their own, on the
        // queue itself: frame work, which the first view of a split does, and the first
        // view's writes are never kept for later (`Scene::render_slots`).
        // Only a whole picture knows every view that samples the cards this frame: a split's
        // later views and a later window read what the first left. A portal view reads last
        // frame's cards and may show a card stale or blank, which is accepted
        // (`docs/rendering/frame-thread-cpu.md`, "Advert cards: drawn only when shown").
        let seen = (self.layer.get() == Layer::Whole).then(|| crate::adverts::Seen {
            track: &self.track,
            sections: self.visibility.as_ref().map(|v| &v.sections),
            set,
            chunks,
            frustum,
        });
        let rest = self.is_second_eye();
        crate::adverts::render(
            &self.adverts,
            uploads.queue(),
            encoder,
            seconds,
            (race, anim_seconds),
            seen,
            rest,
        );
        if !rest {
            if let Some(screens) = &self.video_screens {
                // The second eye's own visible set is not known yet, so its frustum
                // alone culls.
                let other = self.second_eye_frustum.get();
                let second =
                    seen.filter(|_| self.is_first_eye())
                        .map(|seen| crate::adverts::Seen {
                            set: None,
                            chunks: None,
                            frustum: other.as_ref(),
                            ..seen
                        });
                screens.upload(uploads.queue(), seconds, seen, second);
            }
            self.frame_work.update(|w| super::super::FrameWork {
                advert_cards: w.advert_cards + 1,
                ..w
            });
        }
    }

    /// The view's scene uniforms, and the writes of the frame's and the view's scenery that
    /// follow the camera or the race clock.
    fn compose_view_scenes(&self, queue: &Uploads<'_>, view: &ViewCamera<'_>) -> ViewScenes {
        let ViewCamera {
            race,
            seconds,
            projection,
            view_projection,
            prev_vp,
            section_view,
            ..
        } = *view;
        let ViewSettings {
            shadows,
            anim_seconds,
            zone_spectrum,
            portal,
            ..
        } = *view.settings;
        // Fog, sampled where the eye is. `oag_vex::fog::sample` reimplements
        // `FogCube_Sample`: the camera is transformed into the volume's space,
        // rejected if outside, and all six parameters interpolated across the
        // box's local Z. Outside every volume - or on a track with none - this
        // is `None` and the drawables keep `Fog::off`.
        //
        // The sky is deliberately left unfogged. It rides on the camera at a
        // radius of 18 to 62 units while fog starts at 30 to 250, so fogging it
        // would drown it in fog colour; the original's sky geometry is authored
        // `_nolight` and stands in for infinity, which is behind the fog rather than inside it.
        let eye = race.view.camera_position(&race.core);
        // Outside every volume, Wipeout HD's authored distance fog binds
        // instead - static for the race, since its curve reads view depth
        // rather than anything sampled at the camera. `Fog::off` remains for
        // every title that authors neither.
        //
        // **The Zone stage grade lays over both of these, where a race has
        // one**: `.effectSettings` authors a full palette per speed class, and
        // the stage showing recolours the circuit's own fog and rig rather
        // than replacing them - see `crate::zone_grade`. Applied per
        // frame rather than folded in at load because the stage is a *runtime*
        // selection in the original, cross-faded against the stage before it
        // over the hundred frames after a step (`ZoneGrade::follow`).
        let authored_fog = self
            .zone_grade
            .as_ref()
            .map_or(self.authored_fog, |grade| grade.fog(self.authored_fog));
        let light = self
            .zone_grade
            .as_ref()
            .map_or(self.light, |grade| grade.light(self.light));
        let mut eye_fog = authored_fog.unwrap_or_else(mesh_render::Fog::off);
        // The specular term reads the eye out of the fog block - it is the one
        // slot in bind group 2 that carries a position - so it is kept current
        // even when the fog itself is static or off.
        eye_fog.camera = eye.to_array();
        let fog = oag_vex::fog::sample(&self.fog_volumes, eye.to_array())
            .map_or(eye_fog, |p| mesh_render::Fog::new(&p, eye.to_array()));
        // The circuit's own light rig where it authors one - Wipeout HD does,
        // in `track.envsettings` - and `mesh.wgsl`'s stand-in where it does
        // not, which is every title whose rig has not been recovered.
        let spu_lights = self.with_detonator_lights(race.hd_spu_lights(), race);
        if let Some(select) = &self.light_select {
            let order = race.engine_light_cap_order();
            select.write(queue, &spu_lights, &order, race.engine_light_draw_cap());
        }
        let scene = mesh_render::Scene {
            fog: fog
                .with_texture_detail(race.texture_detail())
                .with_texlod_camera(projection.y_axis.y)
                .with_wet(race.wet_road()),
            // Pulse's hull lights reach the craft (see `ship_scene`) and, in this scene,
            // the track vertices a loader marked as lit by the circuit's rig alone.
            light: light.for_track(),
            // The flame surface's scroll clock - `time`, engine parameter slot
            // 0 on the original. The same `seconds` the texture and node
            // animation ride, so `--anim-seconds` pins all three at once and a
            // race runs all three off the tick.
            time: [seconds; 4],
            // The Zone stage's own shader parameters, or all-zero (and so the
            // identity on every albedo) outside a Zone race. Per frame for the
            // same reason the fog and rig above are: the stage is a runtime
            // selection in the original - and the transition sphere inside
            // it moves with the craft every frame.
            zone: self
                .zone_grade
                .as_ref()
                .map_or_else(Default::default, |grade| {
                    let mut zone = match self.zone_composite() {
                        Some(c) if c.scene_holds_display_values() => {
                            grade.zone_uniform().with_display_values()
                        }
                        _ => grade.zone_uniform(),
                    };
                    if let Some(eq) = grade.equaliser_uniform(zone_spectrum) {
                        zone.eq = eq;
                    }
                    zone
                }),
            // The shadow map's own projection and strength, or `off` where
            // nothing casts - see `Scene::shadow_uniform`.
            shadow: self.shadow_uniform(shadows),
            spu_lights: mesh_render::SpuLights::from_slice(&spu_lights),
            sun_occlusion: self.sun_occlusion_matrices(),
            craft_shadow: self.shadow_map.borrow().receiver_shadows(),
            refraction: self.target_projection(section_view).to_cols_array_2d(),
            quake: race.quake_wave(),
            sea_reflection: self.sea_reflection(),
            track_fog: self
                .zone_grade
                .as_ref()
                .map_or(self.underwater_fog, |grade| grade.track_fog()),
        };
        // The visualiser's own tints - the stage's `EQ colour tint` for the bars and its
        // `EQ analogue colour tint` for the smooth slots, or `None` where the file authors
        // none (every 2048 table). Not substituted with white: a missing input draws
        // nothing, the same rule `zone_uniform` above already keeps for its own inputs.
        let zone_tint = self.zone_grade.as_ref().and_then(|grade| grade.eq_tints());
        // Cleared, not rebuilt: see `Scene::scratch`. The rest of the view's uploads fill
        // it after the passes.
        let mut scratch = self.scratch.borrow_mut();
        scratch.clear();

        // HD's Zone sky dome takes the stage's cross-faded `Sky horizon colour`
        // and `Sky zenith colour`, as the original packs them for its draw every
        // frame (`docs/ghidra/functions/ps3-hdfury-eu/zone-sky.md`, "The dome's
        // colours"). Written only when the pair changes.
        if let (Some(dome), Some(sky), Some(grade)) = (&self.sky_dome, &self.sky, &self.zone_grade)
        {
            let palette = grade.palette();
            if let (Some(horizon), Some(zenith)) =
                (palette.sky_horizon_colour, palette.sky_zenith_colour)
                && dome.written.get() != Some((horizon, zenith))
            {
                sky.recolour_with(queue, &mut scratch.recoloured, |vertices, out| {
                    mesh::sky_cube::shade_zone_dome(vertices, horizon, zenith, dome.store, out);
                });
                dome.written.set(Some((horizon, zenith)));
            }
        }

        let mut written = self.zone_vis_written.borrow_mut();
        for (drawable, last) in [
            Some(&self.track),
            self.collision.as_ref(),
            self.pads.as_ref(),
            self.weapon_pads.as_ref(),
        ]
        .into_iter()
        .zip(written.iter_mut())
        .filter_map(|(drawable, last)| Some((drawable?, last)))
        {
            // Called for every drawable on this list regardless of whether a
            // Zone race is running: it blanks the lookup with no spectrum or
            // no tint, and `scene.zone.enabled` already gates the glow off
            // outside a Zone race. It writes only texels that changed, so a
            // race with no Zone writes the blank lookup once.
            drawable.write_zone_vis(queue, zone_spectrum, zone_tint, last);
        }
        drop(written);
        // The equaliser target is the stage pass's, drawn once a frame whatever the views:
        // not again for a split's later view, a later window or the portal's view.
        if let (Some(equaliser), Some(grade), true) = (
            &self.zone_equaliser,
            &self.zone_grade,
            self.does_frame_work() && portal.is_none(),
        ) {
            equaliser.borrow_mut().step(
                queue,
                zone_spectrum,
                grade.equaliser_tint(),
                grade.equaliser_style(),
            );
        }
        // **The craft get the same scene with the Zone half switched off**,
        // because the disc says they are not in it. The twelve
        // `data/materials/ships/*.rcsmaterial` in `DATA03.PSARC` carry no Zone
        // variant at all, and neither do the 39 under
        // `data/weapons/materials/` - so the original leaves hulls and rockets
        // ordinarily shaded while the circuit around them goes monochrome.
        //
        // This matters now in a way it did not before: the Zone term used to
        // *add* to the albedo and was a no-op on any surface with no pure-black
        // texels, so binding it to a ship cost nothing. It now **replaces** the
        // albedo, so binding it to a ship would blank the ship. Fog and the
        // light rig still reach them unchanged - only `zone` is dropped.
        oag_gpu::perfprobe::mark("fog+zonevis");
        // The SPU lights stay - at ride height the hull is the only receiver
        // in range, and the original selects `SVC1` for the hull (read live);
        // see `race::engine_light`, "Who receives it".
        // The circuit's `Enable spu vertex lights` gates the track's lights and not the
        // hull's (`race::engine_light`, "The circuit's switch").
        let ship_scene = mesh_render::Scene {
            zone: mesh_render::Zone::default(),
            light: crate::sh_probes::hull_light(light),
            spu_lights: crate::sh_probes::hull_spu_lights(mesh_render::SpuLights::from_slice(
                &self.with_detonator_lights(race.hd_craft_spu_lights(), race),
            )),
            ..scene
        };
        let weapon_scene = Self::weapon_scene(&scene);
        // The scenery's clocks and the advert cards are functions of the race
        // clock and nothing the camera decides: a split screen runs them with its
        // first view, and the later views draw with what they left in the
        // buffers and the card textures; so does a later window of a multi-window
        // race. See `Scene::render_viewports` and `Scene::does_frame_work`.
        let first_view = self.does_frame_work();
        if first_view {
            self.write_scenery_anims(queue, seconds, race);
            self.frame_work.update(|w| super::super::FrameWork {
                scenery_clocks: w.scenery_clocks + 1,
                ..w
            });
        }
        // The gantry's own clock: started so the title's `GO` edge lands on the
        // release and held on `GO` (`race::gantry::Clock`); it clamps itself.
        if let Some(gantry) = &self.gantry {
            let clock = anim_seconds
                .or(race.gantry_seconds())
                .unwrap_or_else(|| gantry.clock_seconds(race));
            gantry.write(queue, view_projection, prev_vp, clock);
        }
        ViewScenes {
            scene,
            ship_scene,
            weapon_scene,
        }
    }

    /// The craft's clocks, the scene blocks, and the sky, track and hull uniforms.
    fn write_view_hulls(&self, queue: &Uploads<'_>, view: &ViewCamera<'_>, scenes: &ViewScenes) {
        let ViewCamera {
            race,
            seconds,
            block,
            view_projection,
            prev_vp,
            section_view,
            prev,
            frustum,
            ..
        } = *view;
        let portal = view.settings.portal;
        let ViewScenes {
            scene, ship_scene, ..
        } = scenes;
        let eye = race.view.camera_position(&race.core);
        let first_view = self.does_frame_work();
        // The craft always animate. Their blink lights are the one animation
        // on the disc confirmed against a frame-accurate capture of the
        // original, so there is nothing about them for that switch to test.
        // **A function of the race clock alone, so the first view of a frame writes it**: a
        // later view of a split reads the tables that view left (`Scene::does_frame_work`).
        if first_view {
            self.frame_work.update(|w| super::super::FrameWork {
                craft_anims: w.craft_anims + 1,
                ..w
            });
        }
        for drawable in self.ships.iter().filter(|_| first_view) {
            drawable.write_anims(queue, seconds);
            // A hull whose hinges are `Anim Transform` nodes (HD's, 2048's
            // `Airbrake_L`/`Airbrake_R`) bakes the flap's vertices in the
            // hinge's own space and carries its slot. The table starts as
            // all-identity, so without this the flap draws at the model's
            // origin - the middle of the hull - instead of on its hinge,
            // stowed or deflected. A no-op on a hull with none (every PSP
            // and PS2 one).
            drawable.write_node_anims(queue, seconds);
        }
        // `self.boost` is deliberately left out of both lists, at `Fog::off`
        // from `mesh_render::build`. Whether the original fogs the plume is
        // unrecovered - it is scene geometry like the ship, but additive like
        // the flare, and the flare's own post-projection draw is not answered
        // by fog either way. Left unfogged rather than guessed. Its animation
        // tables are written below instead, off its own reveal timer rather
        // than the race clock these lists ride.
        // The flame surfaces' block: see `flame_scene`.
        oag_gpu::perfprobe::mark("ship-anims");
        let flame_scene = super::super::scene_blocks::flame_scene(
            scene,
            eye.to_array(),
            super::super::scene_blocks::flame_seconds(race.flame_seconds(), seconds),
        );
        self.write_scene_blocks(queue, block, scene, ship_scene, &flame_scene);

        // The sky rides with the eye. Translating it to the camera is what makes
        // an authored cube tens of units across stand in for a horizon: the
        // camera sits permanently at its centre, so the faces never approach and
        // never need to enclose the track. `race.view()` is the full view
        // matrix, roll included, so the horizon rolls with the ship through a
        // barrel roll exactly as `camera::chase` describes the original's
        // external view doing.
        oag_gpu::perfprobe::mark("flame-scene");
        if let Some(sky) = &self.sky {
            sky.write_hull(
                queue,
                // The sky rides on the eye, behind the portal's near plane.
                if portal.is_some() {
                    section_view
                } else {
                    view_projection
                },
                Mat4::from_translation(race.view.camera_position(&race.core)),
                // The previous camera's *translation* cancels against the
                // previous view-projection exactly as this frame's does
                // against this one, leaving the sky with rotation-only
                // velocity - a horizon pans, it does not approach.
                prev_vp * prev.camera_translation,
                crate::drawable::HullLayers {
                    // `grade-sky`: `0.0` unless a track module sent it.
                    sky_grey: race.core.sim.extension_sky().grey,
                    ..Default::default()
                },
            );
        }
        // The circuit's own materials that read the engine's reflection map (scenery glass) take their
        // own tint, see `ProbeTint::SCENERY`.
        self.track.write_hull(
            queue,
            view_projection,
            Mat4::IDENTITY,
            prev_vp,
            crate::drawable::HullLayers {
                env_tint: crate::env_probes::ProbeTint::SCENERY,
                ..Default::default()
            },
        );
        oag_gpu::perfprobe::mark("sky+track-write");
        self.write_hull_uniforms(queue, race, view_projection, prev_vp, prev, frustum);
    }
}
