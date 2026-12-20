//! The light rig a circuit's `.envsettings` authors. Split out of
//! `environment.rs` for its length; no behaviour moved.

use super::*;

/// The light rig a circuit authors, or [`mesh_render::Light::stand_in`].
///
/// **Every way this can fail leaves the stand-in and says so in the report.**
/// A track that authors no settings file - every Pulse, Pure and PS2 circuit -
/// is silent, because an absence that is true of a whole title is not news; a
/// file that is there and does not yield a rig is reported, because that is a
/// gap in this reading rather than in the data.
///
/// **`psp2` picks the key spelling, not the file.** Wipeout 2048 ships the
/// same `"Key.Subkey"=float [float...]` syntax beside its own `track.vex`, but
/// its registrar spells the ambient and sun-diffuse terms differently from
/// HD's - see `oag_tables::envsettings`'s "Wipeout 2048 authors the same
/// shape under different key names". Reading HD's keys against a 2048 file
/// resolves nothing and falls back to the stand-in rig silently wrong about
/// why; this is what tells the two schemas apart.
///
/// **Does not read through [`staged_envsettings`].** Checked for the same
/// partial-key gap `envsettings_bloom` had (`lane-envsettings-carry`): every
/// circuit that ships a `.envsettings` at all authors a complete sun
/// direction, colour and ambient itself, so there is nothing here for the
/// front end's file to carry. See [`staged_envsettings`]'s own doc for why the
/// remaining case, `zone_2`/`zone_3`/`zone_4` (which ship no file at all), is
/// left with the pre-existing stand-in rig rather than wired to the front
/// end's.
pub(in crate::load) fn envsettings_light(
    archives: &mut oag_assets::Archives,
    track: &str,
    psp2: bool,
    ps4: bool,
    report: &mut Vec<String>,
) -> mesh_render::Light {
    envsettings_name(track)
        .and_then(|name| authored_light(archives, &name, psp2, ps4, report))
        .unwrap_or_else(mesh_render::Light::stand_in)
}

/// The rig the `.envsettings` file `name` authors, or `None`: silently for a file the source
/// does not hold, with a report line for one that is there and yields no rig. What
/// [`envsettings_light`] reads for a circuit and what a front end reads for its own models
/// (`oag_game::preview::model_light`); `psp2` and `ps4` pick the key spelling as they do there.
pub fn authored_light(
    archives: &mut oag_assets::Archives,
    name: &str,
    psp2: bool,
    ps4: bool,
    report: &mut Vec<String>,
) -> Option<mesh_render::Light> {
    let (_, blob) = read_circuit_envsettings(archives, name)?;
    let text = match String::from_utf8(blob) {
        Ok(text) => text,
        Err(_) => {
            report.push(format!("{name}: not text; lighting with the stand-in rig"));
            return None;
        }
    };
    let env = match EnvSettings::parse(&text) {
        Ok(env) => env,
        Err(e) => {
            report.push(format!("{name}: {e}; lighting with the stand-in rig"));
            return None;
        }
    };
    use oag_tables::envsettings::{
        AMBIENT_COLOUR, NOVA_PRELIT, NOVA_PRELIT_DEFAULT, OMEGA_SUN_DIFFUSE_INTENSITY,
        OMEGA_SUN_SPECULAR_COLOUR, OMEGA_SUN_SPECULAR_INTENSITY, PRELIT_POWER, PRELIT_SCALE,
        PSP2_AMBIENT_COLOUR, PSP2_SUN_DIFFUSE_COLOUR, SUN_COLOUR, SUN_DIRECTION,
        SUN_SPECULAR_SCALE,
    };
    let ambient_key = if psp2 {
        PSP2_AMBIENT_COLOUR
    } else {
        AMBIENT_COLOUR
    };
    let colour_key = if psp2 {
        PSP2_SUN_DIFFUSE_COLOUR
    } else {
        SUN_COLOUR
    };
    let (Some(direction), Some(colour), Some(ambient)) = (
        env.direction(SUN_DIRECTION),
        env.vec3(colour_key),
        env.vec3(ambient_key),
    ) else {
        report.push(format!(
            "{name}: no usable sun direction, colour and ambient; lighting with the \
             stand-in rig"
        ));
        return None;
    };
    // The prelit curve and the specular weight feed terms whose *combination*
    // is read out of the circuit's own fragment microcode on HD - see
    // `mesh_render::Light`. 2048 authors no equivalent keys at all (a genuine
    // RGB `Sun specular colour` rather than a scalar - see the module docs for
    // why that is left unwired rather than reduced to a scalar), so both
    // terms take the identity there, same as a file missing one of them: the
    // sun and ambient above are still the circuit's.
    // Omega's diffuse sun is its colour times an authored scalar (default 1.0,
    // read off the executable: see `OMEGA_SUN_DIFFUSE_INTENSITY`). Absent from
    // 2048's files, so only the PS4 path reads it.
    let intensity = if ps4 {
        env.scalar(OMEGA_SUN_DIFFUSE_INTENSITY).unwrap_or(1.0)
    } else {
        1.0
    };
    let colour = colour.map(|c| c * intensity);
    let prelit_scale = env.vec3(PRELIT_SCALE).unwrap_or([1.0; 3]);
    let prelit_power = env.vec3(PRELIT_POWER).unwrap_or([1.0; 3]);
    let specular_scale = env.scalar(SUN_SPECULAR_SCALE).unwrap_or(0.0);
    let light = mesh_render::Light::authored(
        direction,
        colour,
        ambient,
        prelit_scale,
        prelit_power,
        specular_scale,
    );
    // **Omega's lightmap combination**, read out of its pixel shaders
    // (`docs/ghidra/functions/ps4-omega-eu/lightmap-prelit.md`): the authored
    // `Lighting.Nova prelit scale bias power` triple, or the executable's own
    // static default `(1.4, 0.2, 1.5)` for a file that omits it - 9 of the
    // title's 97 files do, none of them a circuit's.
    // **2048's combination is the same law without the power**, read out of its own USSE
    // fragment programs (Vita3K's translation of the `fc06_lambert_simple` family,
    // docs/formats/2048-material-params.md "Vertex-lit and lightmapped combines"): `scale *
    // lightmap + bias + sun * max(N.L, 0) * lightmap.a` multiplies the squared texel, with no
    // constant ambient; the `power` lane of `novaScaleBiasPower` is never read, so it is held at 1.
    // A file with no key takes the identity (2048 has no executable default read).
    let nova = if ps4 {
        Some(env.vec3(NOVA_PRELIT).unwrap_or(NOVA_PRELIT_DEFAULT))
    } else if psp2 {
        let [scale, bias] = psp2_nova_scale_bias(&env);
        Some([scale, bias, 1.0])
    } else {
        None
    };
    let light = match nova {
        Some([scale, bias, power]) => light.with_nova_prelit(scale, bias, power),
        None => light,
    };
    // **Omega's sun lobe colour** is the authored specular colour times its intensity
    // (default 1.0), the product the executable builds beside the diffuse pair. A file that
    // authors no colour leaves the lobe off (zero). 2048 authors the same colour key without
    // an intensity scalar.
    let light = match env.vec3(OMEGA_SUN_SPECULAR_COLOUR) {
        Some(colour) if ps4 => {
            let intensity = env.scalar(OMEGA_SUN_SPECULAR_INTENSITY).unwrap_or(1.0);
            light.with_sun_specular(colour.map(|c| c * intensity))
        }
        Some(colour) if psp2 => light.with_sun_specular(colour),
        _ => light,
    };
    // 2048's `Lighting.ShadowLight diffuse nova scale` (`shadowLightSpecularDiffuse.w`).
    let light = match env.scalar(oag_tables::envsettings::PSP2_SHADOW_LIGHT_DIFFUSE_NOVA_SCALE) {
        Some(scale) if psp2 => light.with_shadow_light_diffuse_scale(scale),
        _ => light,
    };
    // **Omega's shadow light**, the factor on the lightmapped programs' prelit term. A file that
    // authors no direction leaves it off.
    let light = match env.direction(oag_tables::envsettings::OMEGA_SHADOW_LIGHT_DIRECTION) {
        Some(direction) if ps4 => {
            let [power, scale] = env
                .vec2(oag_tables::envsettings::OMEGA_SHADOW_LIGHT_SPECULAR)
                .unwrap_or([1.0, 0.0]);
            light.with_shadow_light(direction, power, scale)
        }
        _ => light,
    };
    let prelit = match nova {
        Some([scale, bias, power]) => format!("{scale:.1}*lightmap^{power:.1} + {bias:.2}"),
        None => format!("{:.1}*lightmap^{:.1}", prelit_scale[0], prelit_power[0]),
    };
    let combination = if ps4 {
        "Omega's own: pow(lightmap, power) * scale + bias on the raw atlas, no constant \
         ambient on a lightmapped draw"
    } else if psp2 {
        "2048's own: scale * lightmap + bias on the raw atlas (its programs never read the \
         power), no constant ambient on a lightmapped or vertex-lit draw, no specular key"
    } else {
        "the combination is the microcode's own, ahead of the tone stage"
    };
    report.push(format!(
        "{name}: sun [{:.2}, {:.2}, {:.2}] colour [{:.2}, {:.2}, {:.2}] over ambient \
         [{:.2}, {:.2}, {:.2}], prelit {prelit}, specular x{:.2} - {combination}",
        direction[0],
        direction[1],
        direction[2],
        light.sun[0],
        light.sun[1],
        light.sun[2],
        light.ambient[0],
        light.ambient[1],
        light.ambient[2],
        specular_scale,
    ));
    Some(light)
}

/// Omega's `Tonemap` block, read into [`oag_post::omega_tonemap::Params`].
///
/// Its consumer is `ToneMap_ApplyEnvSettings` (`0x01620980`), which reads the
/// `Tonemap.*` keys, or `TonemapHDR.*` under HDR video out; this port draws
/// SDR, so it reads `Tonemap`. A circuit's own file only - every Omega circuit
/// file authors the block; a file without one draws without the curve, and
/// says so.
pub(in crate::load) fn envsettings_tonemap(
    archives: &mut oag_assets::Archives,
    track: &str,
    report: &mut Vec<String>,
) -> Option<oag_post::omega_tonemap::Params> {
    let name = envsettings_name(track)?;
    let blob = archives.read_name(&name).ok()?;
    let env = EnvSettings::parse(&String::from_utf8(blob).ok()?).ok()?;
    let Some(t) = env.tonemap("Tonemap") else {
        report.push(format!(
            "{name}: no complete Tonemap block; the race draws without Omega's curve"
        ));
        return None;
    };
    let params = oag_post::omega_tonemap::Params {
        luminance_a: t.luminance_a,
        luminance_b: t.luminance_b,
        exposure_minimum: t.exposure_minimum,
        exposure_maximum: t.exposure_maximum,
        exposure_response: t.exposure_response,
        exposure_time: t.exposure_time,
        source_end_a: t.source_colour_end_a,
        source_end_b: t.source_colour_end_b,
        start_angle: t.start_angle,
        end_angle: t.end_angle,
        composite: omega_composite(&env, &name, report),
        store: oag_display::scene_store::SceneStore::Computed,
    };
    report.push(format!(
        "{name}: Tonemap applied - exposure ({:.3} + {:.3} LAvg) / LAvg in {:.2}..{:.2}, \
         LAvg the mean luma of the last {} frames stepped {:.4} a frame, cubic from 0 to \
         t1 = {:.3} + {:.3} LAvg with angles {:.1}/{:.1} deg - the executable's own law \
         (ToneMap_ApplyEnvSettings and its coefficient shader)",
        params.luminance_a,
        params.luminance_b,
        params.exposure_minimum,
        params.exposure_maximum,
        params.history_frames(),
        params.step(),
        params.source_end_a,
        params.source_end_b,
        params.start_angle,
        params.end_angle,
    ));
    Some(params)
}

/// The composite's disc-authored terms: the `Vignette.*` and `Bloom.*` keys.
/// `ColorScale` and `ScreenTint` rest at `(1, 1, 1)` and zero (`colorscale.md`).
/// A file with neither draws neither, and says so. The bright pass's mask is not
/// drawn: no draw writes the scene's `m_Alpha` (`tonemap.md`, "The bloom chain").
fn omega_composite(
    env: &EnvSettings,
    name: &str,
    report: &mut Vec<String>,
) -> oag_post::omega_tonemap::Composite {
    use oag_tables::envsettings::{VIGNETTE_INNER_RADIUS, VIGNETTE_OUTER_INTENSITY};
    let (Some(inner), Some(outer)) = (
        env.scalar(VIGNETTE_INNER_RADIUS),
        env.scalar(VIGNETTE_OUTER_INTENSITY),
    ) else {
        report.push(format!(
            "{name}: no Vignette block; the composite draws no vignette"
        ));
        return oag_post::omega_tonemap::Composite::NONE;
    };
    let bloom = env
        .bright_pass("Bloom")
        .map(|b| oag_post::omega_tonemap::Bloom {
            threshold: b.threshold,
            offset: b.offset,
            scale: b.scale,
            power: b.power,
            alpha_scale: b.alpha_scale,
            blend_factors: b.blend_factors,
        });
    report.push(match bloom {
        Some(b) => format!(
            "{name}: composite vignette inner radius {inner:.3}, edge intensity {outer:.3}; \
             bloom threshold {:.3} scale {:.3} over four levels from 960x540, factors {:?}; \
             its mask term (alpha scale {:.3} on the scene's m_Alpha) and the low-resolution \
             additive layer not drawn",
            b.threshold, b.scale, b.blend_factors, b.alpha_scale,
        ),
        None => format!(
            "{name}: composite vignette inner radius {inner:.3}, edge intensity {outer:.3}; \
             no complete Bloom block, so no bloom; the low-resolution additive layer not drawn"
        ),
    });
    oag_post::omega_tonemap::Composite {
        bloom,
        ..oag_post::omega_tonemap::Composite::at_rest(inner, outer)
    }
}

/// 2048's `Lighting.Ship shadow direction`, normalised: the axis its ship-shadow map is cast
/// along, which on six of the ten base circuits is not the sun
/// (`docs/ghidra/functions/vita-2048-eu-v104/ship-shadows.md`).
///
/// `None` for a file that does not author it or does not parse; the caller keeps the circuit's
/// sun then. Only 2048's files author the key: HD's and Omega's circuits (the latter's
/// re-shipped 2048 files included) carry none.
pub(in crate::load) fn envsettings_ship_shadow_axis(
    archives: &mut oag_assets::Archives,
    track: &str,
) -> Option<[f32; 3]> {
    let name = envsettings_name(track)?;
    let (_, blob) = read_circuit_envsettings(archives, &name)?;
    let env = EnvSettings::parse(&String::from_utf8(blob).ok()?).ok()?;
    env.direction(oag_tables::envsettings::PSP2_SHIP_SHADOW_DIRECTION)
}

/// 2048's `Lighting.Nova prelit scale bias power` as `[scale, bias]`, the identity for a file
/// that omits it.
///
/// **2048 authors the key as four numbers** (every `track.EnvSettings` of the base, patch and
/// both DLC archives: `1.0 0.2 1.0 0.0` on Moa Therma, `0.8 -0.2 1.0 0.0` on Amphiseum), and the
/// executable registers it as a four-float field whose first three the lightmapped programs read
/// as `novaScaleBiasPower` (`docs/ghidra/functions/vita-2048-eu-v104/lighting-schema.md`,
/// "`Lighting.Nova prelit scale bias power` is four floats"). A three-number line is read the same.
fn psp2_nova_scale_bias(env: &EnvSettings) -> [f32; 2] {
    env.vec4(oag_tables::envsettings::NOVA_PRELIT)
        .map(|[scale, bias, _, _]| [scale, bias])
        .or_else(|| {
            env.vec3(oag_tables::envsettings::NOVA_PRELIT)
                .map(|[scale, bias, _]| [scale, bias])
        })
        .unwrap_or([1.0, 0.0])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_2048_nova_line_of_four_numbers_keeps_its_scale_and_bias() {
        let env = EnvSettings::parse(
            "\"Lighting.Nova prelit scale bias power\"=0.800000 -0.200000 1.000000 0.000000\n",
        )
        .expect("parses");
        assert_eq!(psp2_nova_scale_bias(&env), [0.8, -0.2]);
    }

    #[test]
    fn a_2048_nova_line_of_three_numbers_or_none_is_read_too() {
        let three = EnvSettings::parse("\"Lighting.Nova prelit scale bias power\"=1.0 0.2 1.0\n")
            .expect("parses");
        assert_eq!(psp2_nova_scale_bias(&three), [1.0, 0.2]);
        let none = EnvSettings::parse("\"Lighting.BloomFactor\"=0.3\n").expect("parses");
        assert_eq!(psp2_nova_scale_bias(&none), [1.0, 0.0]);
    }
}
