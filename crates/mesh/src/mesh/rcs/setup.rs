//! [`MaterialSetup`]: one `.rcsmodel`'s whole material table, read once before
//! any geometry is emitted.
//!
//! Split out of `mesh/rcs.rs` under the 1,000-line rule in
//! `scripts/check-file-size.py`; a move, with no behaviour change.

use oag_display::display::Water;
use oag_display::scene_store::SceneStore;
use oag_rcs::rcsmodel;

use super::skin::{self, flips, picks, roles, skin, variants};
use super::{Report, TextureSlots, Textures, curve_track, cutout, emissive};

/// One `.rcsmodel`'s whole material setup: every texture, lightmap, slot
/// role, specular exponent, additive-glow table and alpha-test reference a
/// caller's [`crate::mesh::Model`] needs before it emits a single vertex.
///
/// Shared by [`super::build_with_options`] and [`super::pads::build_pad_class`] -
/// both read the same per-material tables off the same file, keyed the same
/// way, and a caller that re-derived them by hand would drift from this one
/// the moment either grew a term. It has grown five already
/// (`material_specular_exponent`, `emissive`, `alpha_test_ref`,
/// `material_flip_v`, `material_anim`) since the reading this was still one inline block.
pub(super) struct MaterialSetup {
    pub(super) textures: TextureSlots,
    pub(super) lightmaps: TextureSlots,
    pub(super) material_slots: Vec<u32>,
    pub(super) material_specular_exponent: Vec<f32>,
    /// Per material slot: its look (`crate::mesh::Model::looks`).
    pub(super) looks: Vec<crate::mesh::material::Material>,
    /// Per material slot: whether the vertex program flips `v` - see
    /// [`crate::mesh::Model::material_flip_v`].
    pub(super) material_flip_v: Vec<bool>,
    pub(super) material_variants: Vec<Option<oag_rcs::rcsmaterial::Variant>>,
    /// Per material slot: whether the material ships a `StaticQuake` vertex
    /// program, so the Quake's displacement reaches it - see
    /// [`crate::mesh::GpuVertex::quake`].
    pub(super) material_quake: Vec<bool>,
    /// Per material slot: whether the hull's chunks carry their tangent - see
    /// [`super::hull_normal`].
    pub(super) material_tangent: Vec<crate::mesh::TangentFrame>,
    pub(super) emissive: Vec<crate::mesh::material::Material>,
    pub(super) alpha_test_ref: Option<f32>,
    /// The magstrip emissive pictures and waves - see [`super::mag_wave`].
    pub(super) mag_emissive: TextureSlots,
    pub(super) wave_maps: TextureSlots,
    /// The fifth and sixth pictures of a program that samples more than four
    /// units - see [`crate::mesh::Model::fifth_maps`].
    pub(super) fifth_maps: TextureSlots,
    pub(super) sixth_maps: TextureSlots,
    /// Which of [`crate::mesh::Model::anim_tracks`] each material slot
    /// drives - see [`curve_track::material_anim_tracks`].
    pub(super) material_anim: Vec<u32>,
    /// The tracks themselves, for a caller to append to
    /// [`crate::mesh::Model::anim_tracks`].
    pub(super) anim_tracks: Vec<crate::mesh::AnimTrack>,
}

impl MaterialSetup {
    /// The setup a model was already built with, read back off it: what a
    /// second build of the same file reuses instead of decoding every texture
    /// again (`super::scene::build_scene_views`). Every slot table is cloned,
    /// and a texture slot is a shared pointer, so this copies no pixels.
    pub(super) fn of(model: &crate::mesh::Model) -> Self {
        Self {
            textures: model.textures.clone(),
            lightmaps: model.lightmaps.clone(),
            material_slots: model.material_slots.clone(),
            material_specular_exponent: model.material_specular_exponent.clone(),
            looks: model.looks.clone(),
            material_flip_v: model.material_flip_v.clone(),
            material_variants: model.material_variants.clone(),
            material_quake: model.material_quake.clone(),
            material_tangent: model.material_tangent.clone(),
            emissive: model.materials.clone(),
            alpha_test_ref: model.alpha_test_ref,
            mag_emissive: model.pad_masks.clone(),
            wave_maps: model.wave_maps.clone(),
            fifth_maps: model.fifth_maps.clone(),
            sixth_maps: model.sixth_maps.clone(),
            material_anim: model.material_anim.clone(),
            anim_tracks: model.anim_tracks.clone(),
        }
    }
}

pub(super) fn material_setup(
    model: &rcsmodel::Model,
    model_blob: &[u8],
    textures: Textures<'_>,
    store: SceneStore,
    water_law: Water,
    // Whether the lightmapped families bind their emissive: `false` for a model that draws
    // none of them and needs the glow table's room for its own entries.
    lit_emissive: bool,
    report: &mut Report,
) -> MaterialSetup {
    // **The variant first**, because which sampler entry each of this
    // renderer's two bindings comes from is a property of the shader the
    // lit-race key resolves to, not of the entry's position - see
    // `skin::picks`.
    let (material_variants, material_quake) = variants(model, textures, report);
    let picks = picks(model, &material_variants, textures);
    let (mut skins, mut seconds) = skin(model, &picks, textures, store, report);
    // After the variants, because the roles are read off the resolved one.
    let skin::Roles {
        packed: mut material_slots,
        specular_exponent: material_specular_exponent,
        mut looks,
    } = roles(
        model,
        &material_variants,
        &picks,
        &seconds,
        textures,
        report,
    );
    // The coordinate's orientation, off the resolved *vertex* block rather
    // than the fragment one the roles come from. See `skin::flips`.
    let material_flip_v = flips(model, &material_variants, textures);
    // The additive glow, read off the same resolved variant the roles are.
    // See `mesh::slots::ADD_SECOND`.
    let emissive = emissive::emissive(
        model,
        &material_variants,
        &picks,
        &seconds,
        (&mut material_slots, &looks),
        textures,
        report,
    );
    // After the glow table, because it clears a slot's `ADD_SECOND` and
    // writes its own entry into the same table.
    let mut emissive = emissive;
    // The emissive-in-alpha families take their slot before any other program
    // reading looks at the table: none of those reads the same sampler.
    let specular_maps = super::alpha_emissive::alpha_emissive(
        model,
        &material_variants,
        &picks,
        textures,
        &mut material_slots,
        &mut emissive,
        report,
    );
    // The billboard and the stand glass keep `ADD_SECOND` and swap the shared
    // additive entry for their program's own.
    super::billboard_glass::billboard_glass(
        model,
        &material_variants,
        textures,
        &mut material_slots,
        &seconds,
        &mut emissive,
        report,
    );
    let (mut mag_emissive, mut wave_maps) = super::mag_wave::mag_wave(
        model,
        &material_variants,
        textures,
        (&mut material_slots, &mut looks),
        (&mut skins, &mut seconds),
        &mut emissive,
        report,
    );
    // The Zone hull's light cells ride the magstrips' two bindings and a glow entry.
    let (cell_blues, cell_masks) = super::damage_lights::damage_lights(
        model,
        &material_variants,
        textures,
        (&mut material_slots, &mut looks),
        &mut emissive,
        report,
    );
    super::mag_wave::merge(&mut mag_emissive, specular_maps);
    super::mag_wave::merge(&mut mag_emissive, cell_blues);
    // The `_alpha` pad material of an object model (the Detonator pad) binds its `_ne` mask
    // before a hull's normal-map reading can take the third binding.
    let alpha_pads: Vec<bool> = model
        .materials
        .iter()
        .map(|m| super::pads::is_light_bar_alpha_material(&m.name))
        .collect();
    super::mag_wave::merge(
        &mut mag_emissive,
        if alpha_pads.contains(&true) {
            super::pad_ne::pad_ne(
                model,
                &material_variants,
                textures,
                (&mut material_slots, &mut looks),
                &mut emissive,
                Some(&alpha_pads),
                report,
            )
        } else {
            vec![None; model.materials.len()]
        },
    );
    super::mag_wave::merge(&mut wave_maps, cell_masks);
    // The light cone's own combine claims its slots after the glow table is
    // final, for the same reason: it writes an entry into it.
    super::light_cone::light_cone(
        model,
        &material_variants,
        textures,
        (&mut material_slots, &mut looks),
        (&mut skins, &mut seconds),
        &mut emissive,
        report,
    );
    // The holographic billboard writes an entry too, and binds its second
    // layer third, beside the magstrips' and the pads' masks.
    let holo_layers = super::holo_billboard::holo_billboard(
        model,
        &material_variants,
        textures,
        (&mut material_slots, &mut looks),
        (&mut skins, &mut seconds),
        &mut emissive,
        report,
    );
    super::mag_wave::merge(&mut mag_emissive, holo_layers);
    let gantry = super::gantry_hologram::gantry_hologram(
        model,
        &material_variants,
        textures,
        (&mut material_slots, &mut looks),
        (&mut skins, &mut seconds),
        &mut emissive,
        report,
    );
    super::mag_wave::merge(&mut mag_emissive, gantry);
    // A screen-grab refraction claims its slots last, for the same reason:
    // it writes an entry into the table.
    super::refraction::refraction(
        model,
        &material_variants,
        textures,
        (&mut material_slots, &mut looks),
        (&mut skins, &mut seconds),
        &mut emissive,
        report,
    );
    // The glass sheen's `c` and reflection weight ride in the table too.
    super::glass_sheen::bias(
        model,
        &material_variants,
        textures,
        (&mut material_slots, &looks),
        &mut emissive,
        report,
    );
    // Its lightmapped variant binds the grid third, the atlas holding `lightmap`.
    let glass_grids =
        super::glass_sheen::lightmapped_grids(model, &material_variants, textures, report);
    super::mag_wave::merge(&mut mag_emissive, glass_grids);
    // The Sebenco ice pool writes three entries into the table and binds its
    // pond mask third, beside what the magstrips and pads bind there.
    let ice_masks = super::ice::ice(
        model,
        &material_variants,
        textures,
        (&mut material_slots, &mut looks),
        &mut skins,
        &mut emissive,
        report,
    );
    super::mag_wave::merge(&mut mag_emissive, ice_masks);
    // Sebenco's snow-capped rock binds six pictures: its mask third, the snow's normal
    // fourth, the rock and its normal fifth and sixth, and three entries.
    let mut snow = super::snow_rock::snow_rock(
        model,
        &material_variants,
        textures,
        &mut material_slots,
        &mut skins,
        &mut emissive,
        report,
    );
    // Its ice tunnel takes the same bindings but the rock, on slots of its own.
    super::ice_tunnel::ice_tunnel(
        model,
        &material_variants,
        textures,
        &mut material_slots,
        (&mut skins, &mut snow),
        &mut emissive,
        report,
    );
    super::mag_wave::merge(&mut mag_emissive, snow.mask);
    super::mag_wave::merge(&mut wave_maps, snow.snow_normal);
    // Tech de Ra's rock binds its normal map third and its rock fifth, with its own entries.
    let rocks = super::rock_blend::rock_blend(
        model,
        &material_variants,
        textures,
        &mut material_slots,
        &mut skins,
        &mut emissive,
        report,
    );
    super::mag_wave::merge(&mut mag_emissive, rocks.normal);
    // `nr_twinblend` binds its wipe third and its bars fourth, and writes one entry.
    let twin = super::twin_blend::twin_blend(
        model,
        &material_variants,
        textures,
        &mut material_slots,
        (&mut skins, &mut seconds),
        &mut emissive,
        report,
    );
    super::mag_wave::merge(&mut mag_emissive, twin.wipe);
    super::mag_wave::merge(&mut wave_maps, twin.bars);
    // `dc_hologramwithstatic` binds its static third and writes one entry.
    let statics = super::static_hologram::static_hologram(
        model,
        &material_variants,
        textures,
        &mut material_slots,
        (&mut skins, &mut seconds),
        &mut emissive,
        report,
    );
    super::mag_wave::merge(&mut mag_emissive, statics);
    // The curved banners' art and pattern take the albedo and second bindings.
    super::banner_art::banner_art(
        model,
        &material_variants,
        textures,
        &mut material_slots,
        (&mut skins, &mut seconds),
        &mut emissive,
        report,
    );
    // The UV-distortion banner binds its logo third and writes two consecutive entries.
    let overlays = super::uv_overlay::uv_overlay(
        model,
        &material_variants,
        textures,
        &mut material_slots,
        (&mut skins, &mut seconds),
        &mut emissive,
        report,
    );
    super::mag_wave::merge(&mut mag_emissive, overlays);
    // A hull's normal map rides the same third binding, and its materials are
    // none of the families above.
    let (hull_maps, mut material_tangent) =
        super::hull_normal::hull_normal(model, &material_variants, textures, &mag_emissive, report);
    for (tangent, (snow, rock)) in material_tangent
        .iter_mut()
        .zip(snow.tangent.iter().zip(&rocks.tangent))
    {
        if (*snow || *rock) && !tangent.carried() {
            *tangent = crate::mesh::TangentFrame::Raw;
        }
    }
    super::mag_wave::merge(&mut mag_emissive, hull_maps);
    // The Detonator mine's rim glow takes its slot and an entry of its own, and binds its normal
    // map third like a hull's.
    let mine_maps = super::mine_rim::mine_rim(
        model,
        &material_variants,
        textures,
        (&mut material_slots, &mut skins),
        (&mut emissive, &mut material_tangent),
        report,
    );
    super::mag_wave::merge(&mut mag_emissive, mine_maps);
    // The Detonator mine's visualiser ring binds its three pictures and writes two entries.
    let electric = super::electricity::electricity(
        model,
        &material_variants,
        textures,
        &mut material_slots,
        (&mut skins, &mut seconds),
        &mut emissive,
        report,
    );
    super::mag_wave::merge(&mut mag_emissive, electric);
    // The Detonator bomb's parts bind their own pictures, a normal map third where one reads it.
    let bomb_maps = super::bomb_tint::bomb_tint(
        model,
        &material_variants,
        textures,
        super::bomb_tint::Bindings {
            packed: &mut material_slots,
            skins: &mut skins,
            seconds: &mut seconds,
            table: &mut emissive,
            tangent: &mut material_tangent,
        },
        report,
    );
    super::mag_wave::merge(&mut mag_emissive, bomb_maps);
    super::bullet_gauge::bullet_gauge(
        model,
        &material_variants,
        textures,
        &mut material_slots,
        &mut emissive,
        report,
    );
    super::cannon_bolt::cannon_bolt(
        model,
        &material_variants,
        textures,
        &mut material_slots,
        (&mut skins, &mut seconds),
        &mut emissive,
        report,
    );
    super::hud_glow::hud_glow(
        model,
        &material_variants,
        textures,
        &mut material_slots,
        (&mut skins, &mut seconds),
        &mut emissive,
        report,
    );
    super::hull_charge::hull_charge(
        model,
        &material_variants,
        textures,
        &mut material_slots,
        &mut emissive,
        report,
    );
    // Water reads its picture as a normal map and has none to paint.
    // Its taps bind the normal map third and `water_noref`'s second map fourth.
    let water = super::water::water(
        model,
        &material_variants,
        textures,
        &mut skins,
        (&mut material_slots, &mut looks),
        &mut emissive,
        &mut material_tangent,
        water_law,
        report,
    );
    super::mag_wave::merge(&mut mag_emissive, water.normal_maps);
    super::mag_wave::merge(&mut wave_maps, water.second_maps);
    // The hulls that read the reflection probe claim a slot's glow index last: ice ORs its
    // index into whatever the slot holds, so a tag laid earlier would be corrupted, and every
    // other family above keeps the slot it took (a tagged slot is counted, not overwritten).
    super::probe_lit::probe_lit(
        model,
        &material_variants,
        textures,
        &mut material_slots,
        &mut emissive,
        report,
    );
    // The Detonator hull's iridescent overlay claims a slot the families above left alone.
    super::hull_overlay::hull_overlay(
        model,
        &picks,
        &seconds,
        &mut material_slots,
        &mut emissive,
        report,
    );
    // Scenery glass that reads the sky reflection claims its slot after the same families.
    // Its glow masks ride the third binding, read at the second coordinate set.
    let window_masks = super::window_glass::window_glass(
        model,
        &material_variants,
        textures,
        &mut material_slots,
        &mut emissive,
        report,
    );
    super::mag_wave::merge(&mut mag_emissive, window_masks);
    // The disc's own alpha-test reference, for a caller's cutout draws - see
    // `cutout`, which reports a comparison this shader cannot reproduce
    // rather than drawing one wrongly.
    let alpha_test_ref = cutout::reference(model, report);
    // Every material's own animated curve, if it carries one - generic across
    // every `.rcsmodel` this crate builds, not gantry-specific. See
    // `curve_track`'s own module doc for why this is not fitted to one file.
    let (mut material_anim, mut anim_tracks) = curve_track::material_anim_tracks(model, model_blob);
    // After the curves: a material that authors one keeps it, and the vertex
    // scroll takes only the slots nothing else animates.
    super::vertex_scroll::vertex_scroll(
        model,
        &material_variants,
        textures,
        &mut material_anim,
        &mut anim_tracks,
        report,
    );
    // After the curves, because it appends a track of its own (the outline's offset is its
    // material's curve driving a parameter), and after every glow-index family, because it
    // only takes a slot none of them did.
    let (chevron_emasks, chevron_waves) = super::chevron_pulse::chevron_pulse(
        model,
        model_blob,
        &material_variants,
        textures,
        &mut material_slots,
        &mut emissive,
        &mut anim_tracks,
        report,
    );
    super::shield_scroll::shield_scroll(
        model,
        &material_variants,
        textures,
        &mut material_slots,
        &mut emissive,
        report,
    );
    super::plasma_ribbon::plasma_ribbon(
        model,
        &material_variants,
        textures,
        &mut material_slots,
        &mut emissive,
        report,
    );
    // The laser-rail caps' glow rides the third binding, read at the second coordinate set.
    let cap_maps = super::cap_scroll::cap_scroll(
        model,
        &material_variants,
        textures,
        &mag_emissive,
        (&mut material_slots, &mut skins),
        &mut emissive,
        report,
    );
    super::mag_wave::merge(&mut mag_emissive, cap_maps);
    // Two scrolled pictures, the second on the third binding.
    let scrolled_maps = super::two_scroll::two_scroll(
        model,
        &material_variants,
        textures,
        &mag_emissive,
        (&mut material_slots, &mut skins),
        &mut emissive,
        report,
    );
    super::mag_wave::merge(&mut mag_emissive, scrolled_maps);
    // The cloud plate, the cloud overlay, the grass and the traffic under the glass floors.
    let (under_thirds, under_fourths) = super::layered_ground::layered_ground(
        model,
        &material_variants,
        textures,
        &mag_emissive,
        (&mut material_slots, &mut skins, &mut seconds),
        &mut emissive,
        report,
    );
    super::mag_wave::merge(&mut mag_emissive, under_thirds);
    super::mag_wave::merge(&mut wave_maps, under_fourths);
    // The specular colour, sky reflection and emissive of `lambert_spec_mult` and its siblings.
    let spec_emissives = super::spec_mult::spec_mult(
        model,
        &material_variants,
        textures,
        &mag_emissive,
        (&mut material_slots, &mut skins),
        &mut emissive,
        report,
    );
    super::mag_wave::merge(&mut mag_emissive, spec_emissives);
    // The two lit waterfalls: a third and fourth binding, and a scroll track for one.
    let falls = super::falls::falls(
        model,
        &material_variants,
        textures,
        super::falls::Slots {
            thirds: &mag_emissive,
            fourths: &wave_maps,
            packed: &mut material_slots,
            skins: &mut skins,
            table: &mut emissive,
            material_anim: &mut material_anim,
            tracks: &mut anim_tracks,
        },
        report,
    );
    super::mag_wave::merge(&mut mag_emissive, falls.third);
    super::mag_wave::merge(&mut wave_maps, falls.fourth);
    // The crowd's noise rides the third binding.
    let crowd_noise = super::crowd_bustle::crowd_bustle(
        model,
        &material_variants,
        textures,
        &mut material_slots,
        &mut emissive,
        report,
    );
    super::mag_wave::merge(&mut mag_emissive, crowd_noise);
    // Appends a track of its own (the opacity is the curve's third channel), after every
    // glow-index family, so it only takes a slot none of them did.
    super::layer_opacity::layer_opacity(
        model,
        model_blob,
        &mut material_slots,
        &mut emissive,
        &mut anim_tracks,
        report,
    );
    // The emissive of a lightmapped slot rides the third binding (the track's, the fourth). Last of
    // the glow-table readers: a full table leaves these dark, never a family that already drew.
    if lit_emissive {
        let lit = super::lightmapped_emissive::lightmapped_emissive(
            model,
            model_blob,
            &material_variants,
            textures,
            &mag_emissive,
            &wave_maps,
            &mut material_slots,
            &mut emissive,
            &mut anim_tracks,
            report,
        );
        super::mag_wave::merge(&mut mag_emissive, lit.third);
        super::mag_wave::merge(&mut wave_maps, lit.fourth);
    }
    // `d_s_n_r`'s specular map, on the slots no program above holds.
    let (reflection_maps, reflection_fourths) = super::alpha_emissive::specular_reflection(
        model,
        &material_variants,
        textures,
        (&mag_emissive, &wave_maps, &material_tangent),
        &mut material_slots,
        &mut emissive,
        report,
    );
    super::mag_wave::merge(&mut mag_emissive, reflection_maps);
    super::mag_wave::merge(&mut wave_maps, reflection_fourths);
    // A Detonator medal takes its slot and two entries, its probe as its picture and its normal
    // map third. Last: the water family would otherwise claim its slot and drop its picture.
    let medal_maps = super::medal::medal(
        model,
        &material_variants,
        textures,
        (&mut material_slots, &mut skins),
        (&mut emissive, &mut material_tangent),
        report,
    );
    super::mag_wave::merge(&mut mag_emissive, medal_maps);
    let (mut fifth_maps, mut sixth_maps) = (snow.rock, snow.rock_normal);
    super::mag_wave::merge(&mut fifth_maps, rocks.rock);
    super::mag_wave::merge(&mut fifth_maps, chevron_emasks);
    super::mag_wave::merge(&mut sixth_maps, chevron_waves);
    MaterialSetup {
        textures: skins,
        lightmaps: seconds,
        material_slots,
        material_specular_exponent,
        looks,
        material_flip_v,
        material_variants,
        material_quake,
        material_tangent,
        emissive,
        alpha_test_ref,
        mag_emissive,
        wave_maps,
        fifth_maps,
        sixth_maps,
        material_anim,
        anim_tracks,
    }
}
