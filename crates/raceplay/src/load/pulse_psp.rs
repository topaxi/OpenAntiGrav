//! What Pulse on the PSP draws differently from every other source, measured
//! live on PPSSPP. The bloom's stencil-stamped glow mask is its own rule
//! (`Looks::psp_glow_mask`: Pulse and Pure on the PSP, unmeasured on the PS2 port or any
//! later title); the rest stays behind [`is_pulse_psp`]. The hull's
//! GE lights and the Quake's road ripple are read off the PSP executable and
//! carried to the PS2 by the `hull_lights` and `road_ripple` rules. The hull rig
//! is built for the PS2 too but draws nothing there: a PS2 hull vertex carries a
//! colour, which `mesh.wesl` reads as already lit
//! (`docs/ghidra/functions/ps2-pulse-eu/hull-lights.md`).
//!
//! See `docs/ghidra/functions/psp-pulse-usa/scene-light.md` and
//! `docs/rendering/glow-mask.md`.

#[cfg(feature = "view")]
use oag_mesh::mesh_render;

#[cfg(feature = "view")]
use super::Loaded;

/// Whether this race is Pulse off a PSP disc.
pub(super) fn is_pulse_psp(title: &oag_title::Title, archives: &oag_assets::Archives) -> bool {
    title.looks.measured_draws.applies(archives.layout.platform)
}

#[cfg(feature = "view")]
/// Marks every `.vex` model the race draws as stamping the glow mask when
/// `psp_glow_mask` says so. The circuit's own placed effects, weather, road
/// ripple and hull lights follow their own rules, which the PS2 shares.
pub(super) fn finish(
    loaded: &mut Loaded,
    (circuit_fx, circuit_weather, road_ripple, hull_lights): (bool, bool, bool, bool),
    psp_glow_mask: bool,
    track_shine: bool,
    track_blob: &[u8],
    (archives, track, title): (&mut oag_assets::Archives, &str, &oag_title::Title),
) {
    let nodes = oag_vex::vex::nodes(track_blob).unwrap_or_default();
    if circuit_fx {
        place_scenery_fx(loaded, track_blob, &nodes);
    }
    if circuit_weather {
        place_weather(loaded, track_blob, &nodes, (archives, track), title);
    }
    // MODERN QUAKE (`QuakeHit::modernised`) swaps the title's own road ripple for
    // HD's lift of the same authored road spans.
    let modern_quake = loaded.setup.quake_hit.rides_wave() && !title.weapons.quake_hit.rides_wave();
    if modern_quake && !track_blob.is_empty() {
        super::ripple::mark_lifted(
            track_blob,
            [
                Some(&mut loaded.track_model),
                loaded.pad_model.as_mut(),
                loaded.weapon_pad_model.as_mut(),
            ],
            &mut loaded.report,
        );
    } else if road_ripple {
        loaded.ripples = super::ripple::build(
            track_blob,
            &loaded.setup.ai,
            loaded.setup.course.as_ref(),
            [
                Some(&loaded.track_model),
                loaded.pad_model.as_ref(),
                loaded.weapon_pad_model.as_ref(),
            ],
            &mut loaded.report,
        );
    }
    // A foreign track has no blob; its file's own light is `foreign::art`'s.
    if hull_lights && !track_blob.is_empty() {
        let shine_lit = title.looks.hull_shine_lit.applies(archives.layout.platform);
        light_hulls(loaded, track_blob, &nodes, shine_lit);
    }
    if track_shine {
        loaded
            .report
            .push(match oag_render::shine::build_track(&loaded.track_model) {
                Some(pass) => format!(
                    "track shine: {} chrome-map batches drawn, {} left undrawn (animated nodes or \
                 outside the opaque list)",
                    pass.model.draws.len(),
                    pass.skipped
                ),
                None if loaded.track_model.shine_draws.is_empty() => {
                    "track shine: off, or the circuit authors none".into()
                }
                None => format!(
                    "track shine: none drawn, {} batches left undrawn (animated nodes or outside \
                 the opaque list)",
                    loaded.track_model.shine_draws.len()
                ),
            });
    }
    if psp_glow_mask {
        super::glow_mask::stamp_models(loaded, false);
        loaded.report.push(
            "glow mask: the track, sky, pads, hulls, plumes, shields and weapon bodies stamp it as \
             the original's stencil does, a blended batch with the glow bits through a second draw"
                .into(),
        );
    }
}

/// Textures of animated flash sprites. Giving them the rig moved the two circuits that draw
/// them (`de-konstruct-black`, `outpost-7-black`) the wrong way and nothing else, and no GE
/// dump of the original has one in frame, so they keep the stand-in until measured
/// (`docs/ghidra/functions/psp-pulse-usa/scene-light.md`, "Which models take the rig").
#[cfg(feature = "view")]
const RIG_HELD_BACK: &[&str] = &["camflash", "cameraflash"];

#[cfg(feature = "view")]
/// Lights the hulls with the circuit's own light nodes, built at the bare
/// colour bytes: the craft's own scale is applied in the shader. See
/// `oag_mesh::mesh_render::HullLights`. With `shine_lit` the same nodes also
/// colour the hull's extra pass (`oag_mesh::mesh_render::HullPassColour`).
fn light_hulls(
    loaded: &mut Loaded,
    track_blob: &[u8],
    nodes: &[oag_vex::vex::Node],
    shine_lit: bool,
) {
    match mesh_render::HullLights::from_track(track_blob, nodes, 256) {
        Some(hull) => {
            loaded.report.push(format!(
                "hull lights: the circuit's own, ambient {:?}, diffuse {:?}",
                hull.ambient, hull.diffuse
            ));
            let directionals = hull.direction.iter().filter(|d| d[3] > 0.5).count();
            loaded.view.hull_points =
                mesh_render::HullPointLights::from_track(track_blob, nodes, directionals);
            loaded.report.push(format!(
                "hull point lights: {} wopoint/wospot nodes, {} free slot(s) after {directionals} directional(s)",
                loaded.view.hull_points.len(),
                4 - directionals.min(4),
            ));
            loaded.light.hull = hull;
            let marked = mesh_render::mark_rig_vertices(&mut loaded.track_model, RIG_HELD_BACK);
            loaded.report.push(format!(
                "track rig: {marked} colourless vertices with normals lit by the circuit's own light list, as the original's lit batches are"
            ));
            if shine_lit {
                loaded.view.hull_points.pass =
                    mesh_render::HullPassColour::from_track(track_blob, nodes);
                loaded.report.push(
                    "hull shine: drawn in the circuit's accumulated light colour, per craft".into(),
                );
            }
        }
        None => loaded
            .report
            .push("hull lights: the circuit authors none; hulls keep the stand-in rig".into()),
    }
}

#[cfg(feature = "view")]
/// The circuit's own `ParticleSystem` nodes, each played from load on its node,
/// as `race::scenery_fx` describes. Pulse PSP only: `PsysNode_Init` was read
/// and confirmed live there and nowhere else.
fn place_scenery_fx(loaded: &mut Loaded, track_blob: &[u8], nodes: &[oag_vex::vex::Node]) {
    let placed = oag_vex::placed_psys::placed(track_blob, nodes);
    let mut names: Vec<&str> = placed.iter().map(|p| p.name.as_str()).collect();
    names.sort_unstable();
    names.dedup();
    for name in names {
        let count = placed.iter().filter(|p| p.name == name).count();
        let state = if loaded.view.effects.get(name).is_some() {
            "played from load on its node"
        } else {
            "not loaded, so not drawn"
        };
        loaded
            .report
            .push(format!("placed effect: {count} x {name}, {state}"));
    }
    loaded.view.scenery_fx.placed = placed;
}

#[cfg(feature = "view")]
/// The circuit's `<Weather>` element and the `weatherPos` anchors it is
/// played against, as `race::scenery_fx::weather` describes. Where the title's
/// `circuit_weather` rule applies: `Weather_Update` was read on Pulse's PSP and the
/// law is inherited by Pulse's PS2 pressing and by Pure's PSP disc
/// (`docs/rendering/pure-weather.md`).
///
/// Nothing in Zone: `TrackStartup_Parse` does not build the weather there.
///
/// Outpost 7's `WO_SNOW` plays too. The
/// emitter sets the immortal flag `0x800`, which `oag_fx::psys` honours, so the original's 64 flakes persist; its faint speckle matches the original's A/B at
/// the same spot. See `docs/ghidra/functions/psp-pulse-usa/weather.md`.
fn place_weather(
    loaded: &mut Loaded,
    track_blob: &[u8],
    nodes: &[oag_vex::vex::Node],
    (archives, track): (&mut oag_assets::Archives, &str),
    title: &oag_title::Title,
) {
    let Some(config) =
        oag_sound::sfx::circuit_manifest(archives, track).and_then(|manifest| manifest.weather)
    else {
        return;
    };
    if loaded.setup.zone.is_some() {
        loaded
            .report
            .push("weather: authored, and not built in Zone, as the original skips it".into());
        return;
    }
    let anchors = oag_vex::weather::anchors(track_blob, nodes);
    loaded.report.push(format!(
        "weather: {} on {} covered section(s), the effect ridden on the camera in the open and \
         held at the section's anchor under cover",
        config.env_psys.as_deref().unwrap_or("no EnvPsys"),
        anchors.len()
    ));
    let dried = oag_vex::pvs::governing_sections(track_blob, nodes).map_or(0, |governing| {
        crate::scenery_fx::weather::dry_covered_road(&mut loaded.track_model, &governing, &anchors)
    });
    loaded.report.push(format!(
        "weather: {dried} road vertices under cover kept dry for the enhanced wet road (ours)"
    ));
    let mist_texture = mist_texture(archives, config.tex.as_deref(), &mut loaded.report);
    let splash_cell = splash_art(loaded, archives);
    loaded.view.scenery_fx.weather = Some(crate::scenery_fx::weather::Setup {
        config,
        anchors,
        mist_texture,
        splash_cell,
        driven: false,
        offered: title.weather.is_played(),
    });
}

#[cfg(feature = "view")]
/// The host title's own rain for a track module's `set-weather`: its rain circuit's
/// `<Weather>` element (Pulse: Fort Gale's), with **no cover anchors**, so the whole
/// track is open and a covered bend rains too. Nothing is invented: a title with no
/// rain circuit, a circuit whose `trackstartup.xml` will not read, or one that authors
/// no `<Weather>` says so in the report and the module's rain draws nothing.
pub(super) fn place_driven_weather(
    loaded: &mut Loaded,
    title: &oag_title::Title,
    archives: &mut oag_assets::Archives,
) {
    let Some(circuit) = title.weather.rain_circuit() else {
        loaded.report.push(
            "weather: a track module asked for rain and this title ships none, nothing draws"
                .into(),
        );
        return;
    };
    let Some(config) =
        oag_sound::sfx::circuit_manifest(archives, circuit).and_then(|manifest| manifest.weather)
    else {
        loaded.report.push(format!(
            "weather: a track module asked for rain and {circuit}'s trackstartup.xml authors no \
             <Weather>, nothing draws"
        ));
        return;
    };
    loaded.report.push(format!(
        "weather: {} from {circuit} for the track module's rain, no cover anchors (the whole \
         track is open), drawn with the enhanced effects whatever the setting (ours)",
        config.env_psys.as_deref().unwrap_or("no EnvPsys"),
    ));
    let mist_texture = mist_texture(archives, config.tex.as_deref(), &mut loaded.report);
    let splash_cell = splash_art(loaded, archives);
    loaded.view.scenery_fx.weather = Some(crate::scenery_fx::weather::Setup {
        config,
        anchors: Vec::new(),
        mist_texture,
        splash_cell,
        driven: true,
        offered: title.weather.is_played(),
    });
}

#[cfg(feature = "view")]
/// This project's own splash art for the enhanced weather, placed on the
/// particle sheet after every effect's sprite. `None`, with the reason in
/// the report, draws no splash rather than a stand-in. Chosen, not measured:
/// the disc has no splash sprite.
fn splash_art(loaded: &mut Loaded, archives: &mut oag_assets::Archives) -> Option<[f32; 4]> {
    let name = crate::scenery_fx::splash::ART;
    let sprite = archives
        .read_name(name)
        .ok()
        .and_then(|blob| oag_fx::psys::sprite::Sprite::from_mask(&blob));
    let cell = sprite.and_then(|sprite| loaded.view.effects.place_sprite(&sprite));
    loaded.report.push(match cell {
        Some(_) => format!("weather: splash art {name} (ours), for the enhanced setting only"),
        None => format!("weather: splash art {name} did not load, the enhanced setting draws none"),
    });
    cell
}

#[cfg(feature = "view")]
/// The mist overlay's `Tex`, decoded, or `None` with the reason in the report:
/// an absent or undecodable texture draws no mist rather than a stand-in.
fn mist_texture(
    archives: &mut oag_assets::Archives,
    tex: Option<&str>,
    report: &mut Vec<String>,
) -> Option<oag_fx::exhaust::FlareTexture> {
    let name = tex?;
    let blob = match archives.read_name(name) {
        Ok(blob) => blob,
        Err(error) => {
            report.push(format!(
                "mist: {name}: not in the archive set ({error}), not drawn"
            ));
            return None;
        }
    };
    let decoded = if let Some(image) = oag_texture::replacer::mip(&blob) {
        Ok((image.width, image.height, image.rgba.clone()))
    } else {
        match oag_texture::texture::Texture::parse(&blob) {
            Ok(texture) => Ok((
                u32::from(texture.width),
                u32::from(texture.height),
                texture.to_rgba(),
            )),
            Err(error) => oag_texture::ps2_texture::parse(&blob)
                .map(|texture| {
                    (
                        u32::from(texture.width),
                        u32::from(texture.height),
                        texture.to_rgba(),
                    )
                })
                .map_err(|_| error),
        }
    };
    match decoded {
        Ok((width, height, rgba)) => {
            report.push(format!(
                "mist: {name}, {width}x{height}, two additive screen layers under the HUD"
            ));
            Some(oag_fx::exhaust::FlareTexture {
                width,
                height,
                rgba,
                mips: Vec::new(),
                lod_bias: 0.0,
            })
        }
        Err(error) => {
            report.push(format!("mist: {name}: {error:#}, not drawn"));
            None
        }
    }
}
