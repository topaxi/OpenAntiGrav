//! Draws one triangle for 2048's lightmapped Phong law (program 40) and asserts `shade.wesl`
//! reads the row and the fourth binding, on a fixture needing no game content.
//!
//! `vita_lit_laws.rs` checks the real circuits build the rows; this one checks the shader reads
//! them (`oag_mesh::mesh::rcs::psp2::nova_phong`):
//!
//! ```text
//! rgb = light D^2 + E + sun_specular T G sat(R.L)^p
//! ```
//!
//! Skips when there is no adapter. Runs in `just test`.

use std::sync::Arc;

use crate::vita_emistint_lit_path::{drawer, model};
use oag_mesh::mesh::material::{AddKind, Material, PhongPicture, Surface};
use oag_mesh::mesh::{Model, ModelTexture, Texels, slots};
use oag_mesh_render::mesh_render::Scene;

const RED: [u8; 4] = [255, 0, 0, 255];
const BLACK: [u8; 4] = [0, 0, 0, 255];
const CLEAR_BLACK: [u8; 4] = [0, 0, 0, 0];

fn texture(label: &str, texel: [u8; 4]) -> Option<Arc<ModelTexture>> {
    Some(Arc::new(ModelTexture {
        label: label.into(),
        width: 1,
        height: 1,
        texels: Texels::Rgba8(texel.to_vec()),
        mip_count: None,
        lod_code: 0.0,
    }))
}

fn scene(specular: f32) -> Scene {
    let mut scene = Scene::off();
    scene.light.enabled = 1.0;
    scene.light.direction = [0.0, 0.0, 1.0];
    scene.light.sun = [0.3; 3];
    scene.light.sun_specular = [specular, specular, specular, 1.0];
    scene.fog.camera = [0.0, 0.0, 100.5];
    scene
}

/// A lit triangle of `picture` under `surface`, `fourth` on the fourth binding.
fn lit(surface: Surface, picture: [u8; 4], fourth: [u8; 4]) -> Model {
    let mut lit = model([1.0; 3]);
    for v in &mut lit.vertices {
        v.slots &= !(slots::NO_AMBIENT | slots::NO_SUN);
        v.specular_exponent = 1.0;
    }
    lit.materials = vec![Material::of(surface)];
    lit.textures = vec![texture("picture", picture)];
    lit.wave_maps = vec![texture("fourth", fourth)];
    lit
}

fn phong(tint: [f32; 3], picture: PhongPicture) -> Surface {
    Surface::VitaPhongSpecPow {
        tint,
        picture,
        shadow_lobe: true,
    }
}

#[test]
fn the_specular_takes_the_tint_and_the_gloss_the_row_names() {
    let Some(draw) = drawer() else {
        return;
    };
    let at = |surface, picture, fourth| draw(&lit(surface, picture, fourth), scene(0.3));
    let plain = at(phong([1.0; 3], PhongPicture::None), BLACK, RED);
    assert!(plain[0] > 24 && plain[0] == plain[2], "{plain:?}");
    let tinted = at(phong([1.0, 0.0, 1.0], PhongPicture::None), BLACK, RED);
    assert_eq!(tinted[0], plain[0]);
    assert!(tinted[1] < 8, "the tint cuts green: {tinted:?}");
    // At 60 degrees the lobe is half, and an eighth cubed.
    let lobe = |exponent| {
        let mut wall = lit(phong([1.0; 3], PhongPicture::None), BLACK, RED);
        for v in &mut wall.vertices {
            v.specular_exponent = exponent;
        }
        let mut scene = scene(0.3);
        scene.light.direction = [0.75_f32.sqrt(), 0.0, 0.5];
        draw(&wall, scene)[0]
    };
    assert!(
        lobe(3.0) + 40 < lobe(1.0),
        "the vertex's exponent narrows the lobe"
    );
    let mapped = at(phong([1.0; 3], PhongPicture::Specular), BLACK, RED);
    assert_eq!(mapped[0], plain[0], "the map replaces the alpha");
    assert!(mapped[1] < 8 && mapped[2] < 8, "{mapped:?}");
}

#[test]
fn the_emissive_is_added_after_the_light() {
    let Some(draw) = drawer() else {
        return;
    };
    let at = |surface, picture, fourth| draw(&lit(surface, picture, fourth), scene(0.0));
    let none = at(phong([1.0; 3], PhongPicture::None), BLACK, RED);
    assert!(none[0] < 8, "{none:?}");
    let emissive = at(phong([1.0; 3], PhongPicture::Glow), BLACK, RED);
    assert!(emissive[0] > 200 && emissive[1] < 8, "{emissive:?}");
    let dark = at(phong([1.0; 3], PhongPicture::None), RED, BLACK);
    let glow = at(phong([1.0; 3], PhongPicture::SpecularAlphaGlow), RED, BLACK);
    assert!(glow[0] > dark[0] + 40, "{glow:?} against {dark:?}");
}

#[test]
fn a_lambert_wall_adds_its_picture_by_its_alpha_or_its_alpha_by_the_tint() {
    let Some(draw) = drawer() else {
        return;
    };
    let at = |kind, picture| {
        let surface = Surface::EmissiveAdd {
            kind,
            tint: [1.0; 3],
            scroll: 0.0,
        };
        let mut wall = lit(surface, picture, BLACK);
        if kind.reads_vertex_tint() {
            for v in &mut wall.vertices {
                v.texcoord2 = [0.0, 1.0];
                v.specular_exponent = 0.0;
            }
        }
        draw(&wall, scene(0.0))
    };
    let green = |a| [0, 255, 0, a];
    let own = at(AddKind::PictureByAlpha, green(255));
    let dark = at(AddKind::PictureByAlpha, green(0));
    assert!(own[1] > dark[1] + 40, "{own:?} against {dark:?}");
    let mask = at(AddKind::PictureAlpha, BLACK);
    let clear = at(AddKind::PictureAlpha, CLEAR_BLACK);
    assert!(mask[1] > 200 && mask[0] < 8, "{mask:?}");
    assert!(clear[1] < 8, "{clear:?}");
}

/// `tech_de_ra_emissive`: the picture's square is added after the light and colours the specular.
#[test]
fn a_self_glowing_wall_adds_its_picture_and_tints_its_specular_by_it() {
    let Some(draw) = drawer() else {
        return;
    };
    let at = |picture, light: f32, specular| {
        let mut scene = scene(specular);
        scene.light.sun = [light; 3];
        draw(
            &lit(phong([1.0; 3], picture), [128, 0, 0, 255], BLACK),
            scene,
        )
    };
    let glow = at(PhongPicture::SelfGlow, 0.0, 0.0);
    assert!(at(PhongPicture::None, 0.0, 0.0)[0] < 8);
    assert!(glow[0] > 60 && glow[1] < 8, "{glow:?}");
    let shiny = at(PhongPicture::SelfGlow, 0.0, 1.0);
    assert!(
        shiny[0] > glow[0] + 20 && shiny[1] < 8,
        "{shiny:?} against {glow:?}"
    );
}

/// `lambert_spec_mult_scroll`: the fourth picture is read at `(stretch u + rate time, v)`.
#[test]
fn a_scrolled_glow_moves_along_u_with_the_clock() {
    let Some(draw) = drawer() else {
        return;
    };
    let at = |stretch, rate| {
        let picture = PhongPicture::ScrolledGlow { stretch, rate };
        let mut wall = lit(phong([1.0; 3], picture), BLACK, BLACK);
        wall.wave_maps = vec![Some(Arc::new(ModelTexture {
            label: "halves".into(),
            width: 2,
            height: 1,
            texels: Texels::Rgba8([RED, BLACK].concat()),
            mip_count: None,
            lod_code: 0.0,
        }))];
        for v in &mut wall.vertices {
            v.texcoord = [0.25, 0.5];
        }
        let mut scene = scene(0.0);
        scene.time[1] = 1.0;
        draw(&wall, scene)[0]
    };
    assert!(at(1.0, 0.0) > 200, "the red half");
    assert!(at(1.0, 0.5) < 8, "half a picture on");
    assert!(at(3.0, 0.0) < 8, "three times as fine");
}

/// A program without the `s.w` terms keeps the whole sun where the shadow light would cut it.
#[test]
fn a_wall_without_the_shadow_lobe_keeps_its_sun() {
    let Some(draw) = drawer() else {
        return;
    };
    let at = |shadow_lobe| {
        let surface = Surface::VitaPhongSpecPow {
            tint: [1.0; 3],
            picture: PhongPicture::None,
            shadow_lobe,
        };
        let mut wall = lit(surface, [255; 4], BLACK);
        wall.lightmaps = vec![texture("lightmap", BLACK)];
        for v in &mut wall.vertices {
            v.slots |= slots::SECOND_IS_LIGHTMAP;
        }
        let mut scene = scene(0.0);
        scene.light.shadow_light_specular[3] = 1.0;
        draw(&wall, scene)[0]
    };
    let (cut, whole) = (at(true), at(false));
    assert!(whole > cut + 60, "{whole} against {cut}");
}

/// The run-off strip covers by its normal map's alpha: its own picture's is the gloss.
#[test]
fn the_run_off_strip_covers_by_its_normal_map() {
    let Some(draw) = drawer() else {
        return;
    };
    let at = |picture, normal_alpha| {
        let mut strip = lit(phong([1.0; 3], picture), [255, 255, 255, 0], BLACK);
        strip.pad_masks = vec![texture("normal", [128, 128, 255, normal_alpha])];
        draw(&strip, scene(0.0))
    };
    let (solid, clear) = (
        at(PhongPicture::NormalAlphaCovers, 255),
        at(PhongPicture::NormalAlphaCovers, 0),
    );
    assert_ne!(solid, clear, "the normal map's alpha is the coverage");
    let plain = |alpha| at(PhongPicture::None, alpha);
    assert_eq!(plain(255), plain(0), "no other program reads it");
}

/// The balloon's picture is read at the mirrored view's x and y, by the diffuse alpha.
#[test]
fn the_balloon_mirrors_its_own_picture() {
    let Some(draw) = drawer() else {
        return;
    };
    let at = |normal: [f32; 3], alpha| {
        let mut balloon = lit(
            phong([1.0; 3], PhongPicture::Mirror),
            [0, 0, 0, alpha],
            BLACK,
        );
        balloon.wave_maps = vec![Some(Arc::new(ModelTexture {
            label: "halves".into(),
            width: 2,
            height: 1,
            texels: Texels::Rgba8([BLACK, RED].concat()),
            mip_count: None,
            lod_code: 0.0,
        }))];
        for v in &mut balloon.vertices {
            v.normal = normal;
        }
        draw(&balloon, scene(0.0))[0]
    };
    // The eye looks along -z: a normal leaning 15 degrees to +x mirrors it to
    // x = 0.5, the middle of the picture's right half.
    let (right, left) = ([0.2588, 0.0, 0.9659], [-0.2588, 0.0, 0.9659]);
    assert!(at(right, 255) > 200, "the red half");
    assert!(at(left, 255) < 8, "the black half");
    assert!(at(right, 0) < 8, "the diffuse alpha gates it");
}
