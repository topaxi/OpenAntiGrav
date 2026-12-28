//! A track file's shaded surfaces drawn, with no disc: the surface's pixels are the shader's,
//! and a surface whose shader cannot be drawn leaves the frame as it was.

use oag_display::display::{Fov, MotionBlur, Msaa, Shadows};
use oag_gameplay::PlayerInputs;
use oag_mesh::mesh::GpuVertex;

use super::extensions::grid;
use super::extensions::on::prepared;
use super::scene_build::{livery, scene_over_post, test_gpu, triangle};
use super::split_blur::{AREA, pixels, target};
use super::*;
use crate::foreign::art::surfaces::Surface;
use crate::{Scene, WindowEffects};

type Gpu = (wgpu::Device, wgpu::Queue);

const MAGENTA: &str =
    "fn mod_fragment(input: ModInput) -> vec4<f32> { return vec4<f32>(1.0, 0.0, 1.0, 1.0); }\n";

/// A square in front of the player's camera.
fn surface(race: &Race) -> Surface {
    let camera = race.view.view(&race.core).inverse();
    let at = camera.w_axis.truncate() - camera.z_axis.truncate() * 30.0;
    let right = camera.x_axis.truncate() * 10.0;
    let up = camera.y_axis.truncate() * 10.0;
    let corner = |x: f32, y: f32| GpuVertex {
        position: (at + right * x + up * y).to_array(),
        colour: [1.0; 4],
        texcoord: [(x + 1.0) / 2.0, (1.0 - y) / 2.0],
        ..bytemuck::Zeroable::zeroed()
    };
    let (a, b, c, d) = (
        corner(-1.0, -1.0),
        corner(1.0, -1.0),
        corner(1.0, 1.0),
        corner(-1.0, 1.0),
    );
    Surface {
        mesh: "square".to_string(),
        shader: "window".to_string(),
        vertices: vec![a, b, c, a, c, d],
        culled: false,
        cutout: None,
        texture: None,
    }
}

/// A mod holding `shader` as `window`, and a track file in it.
fn mod_with(label: &str, shader: &str) -> oag_testdata::scratch::TempDir {
    let dir = oag_testdata::scratch::dir(label);
    std::fs::write(
        dir.join("oag-mod.toml"),
        "toml-schema = { location = \"https://openantigrav.pages.dev/mods/schemas/v1/mod.tosd\", version = \"1.0.0\" }\n\
         [mod]\nid = \"test.surface\"\nname = \"Surface\"\nversion = \"1.0.0\"\n\
         authors = [\"test\"]\nlicense = \"MIT\"\ndescription = \"A surface.\"\n\
         [shaders]\nwindow = \"window.wgsl\"\n",
    )
    .expect("written");
    std::fs::write(dir.join("window.wgsl"), shader).expect("written");
    dir
}

/// A race whose view carries the surface of a track file in `dir`'s mod, and the frame it draws.
fn frame(gpu: &Gpu, label: &str, shader: Option<&str>) -> Vec<u8> {
    frame_of(gpu, label, shader, |_| {}, None, true)
}

/// [`frame`] with the surface changed by `edit`, and the scene under `fog`.
fn frame_of(
    gpu: &Gpu,
    label: &str,
    shader: Option<&str>,
    edit: impl Fn(&mut Surface),
    fog: Option<mesh_render::Fog>,
    mod_shaders: bool,
) -> Vec<u8> {
    let mut race = grid(prepared(&[]));
    for _ in 0..90 {
        race.tick(&PlayerInputs::none());
    }
    if let Some(shader) = shader {
        let dir = mod_with(label, shader);
        let mut shaders = crate::extension_shaders::ModShaders::default();
        let mut surface = surface(&race);
        edit(&mut surface);
        shaders.add_track(
            vec![surface],
            Some(&dir.join("t.track.toml")),
            &Default::default(),
            &mut Vec::new(),
        );
        race.view.handles = std::mem::take(&mut race.view.handles).with_shaders(shaders);
    }
    let mut track = triangle();
    track.radius = 500.0;
    let liveries: Vec<_> = (0..race.core.sim.ship_count()).map(|_| livery()).collect();
    let mut scene: Scene = scene_over_post(
        &gpu.0,
        &gpu.1,
        track,
        &liveries,
        Msaa::Off,
        None,
        None,
        None,
    );
    if let Some(fog) = fog {
        scene.set_authored_fog(fog);
    }
    race.set_mod_shaders(mod_shaders);
    scene.attach_mod_shaders(&gpu.0, &gpu.1, race.mod_shaders(), race.track_surfaces());
    let texture = target(&gpu.0);
    let view = texture.create_view(&Default::default());
    let mut encoder = gpu.0.create_command_encoder(&Default::default());
    scene.render(
        Encoding {
            gpu: crate::Gpu {
                device: &gpu.0,
                queue: &gpu.1,
                view: &view,
            },
            encoder: &mut encoder,
        },
        &race,
        AREA,
        ViewSettings {
            fov: Fov::AUTHORED,
            cull: true,
            pvs_cull: true,
            anim_seconds: None,
            shadows: Shadows::Off,
            camera_jitter: None,
            zone_spectrum: &[],
            portal: None,
        },
        WindowEffects {
            motion_blur: MotionBlur::Off,
            ..Default::default()
        },
    );
    gpu.1.submit(Some(encoder.finish()));
    pixels(&gpu.0, &gpu.1, &texture)
}

fn magenta(pixels: &[u8]) -> usize {
    pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[0] > 200 && p[1] < 60 && p[2] > 200)
        .count()
}

#[test]
fn a_track_surface_is_drawn_through_its_mods_shader_and_left_alone_without_one() {
    let Some(gpu) = test_gpu() else {
        return;
    };
    let plain = frame(&gpu, "surface-plain", None);
    let shaded = frame(&gpu, "surface-shaded", Some(MAGENTA));
    let broken = frame(&gpu, "surface-broken", Some("not a shader"));
    assert!(
        magenta(&shaded) > 500,
        "{} magenta texels",
        magenta(&shaded)
    );
    assert_eq!(magenta(&plain), 0);
    assert!(broken == plain, "a refused shader moves no pixel");
    let row_off = frame_of(&gpu, "surface-row-off", Some(MAGENTA), |_| {}, None, false);
    assert!(
        row_off == plain,
        "MOD SHADERS off draws the materials alone"
    );
}

/// Seen from behind: the winding turned round.
fn turned(surface: &mut Surface) {
    for triangle in surface.vertices.as_chunks_mut::<3>().0 {
        triangle.swap(1, 2);
    }
}

#[test]
fn a_single_sided_material_is_single_sided_under_its_shader() {
    let Some(gpu) = test_gpu() else {
        return;
    };
    let both = frame_of(&gpu, "surface-both", Some(MAGENTA), turned, None, true);
    let one = frame_of(
        &gpu,
        "surface-one",
        Some(MAGENTA),
        |s| {
            turned(s);
            s.culled = true;
        },
        None,
        true,
    );
    assert!(magenta(&both) > 500, "{} magenta texels", magenta(&both));
    assert_eq!(magenta(&one), 0);
}

#[test]
fn a_track_surface_takes_the_scenes_fog() {
    let Some(gpu) = test_gpu() else {
        return;
    };
    let mut fog = mesh_render::Fog::off();
    fog.colour = [0.0, 1.0, 0.0];
    fog.far = 1.0;
    fog.enabled = 1.0;
    let clear = frame(&gpu, "surface-clear", Some(MAGENTA));
    let fogged = frame_of(
        &gpu,
        "surface-fogged",
        Some(MAGENTA),
        |_| {},
        Some(fog),
        true,
    );
    let surface: Vec<&[u8; 4]> = clear
        .as_chunks::<4>()
        .0
        .iter()
        .zip(fogged.as_chunks::<4>().0)
        .filter(|(c, _)| magenta(*c) == 1)
        .map(|(_, f)| f)
        .collect();
    assert!(surface.len() > 500);
    assert!(
        surface.iter().all(|p| p[0] < 30 && p[1] > 225 && p[2] < 30),
        "{:?}",
        surface.first()
    );
}

#[test]
fn a_cut_out_materials_holes_are_the_shaders_too() {
    let Some(gpu) = test_gpu() else {
        return;
    };
    let whole = frame(&gpu, "surface-whole", Some(MAGENTA));
    let cut = frame_of(
        &gpu,
        "surface-cut",
        Some(MAGENTA),
        |s| {
            // The left half of the material is a hole.
            s.texture = Some((2, 1, vec![255, 255, 255, 0, 255, 255, 255, 255]));
            s.cutout = Some(0.5);
        },
        None,
        true,
    );
    let (whole, cut) = (magenta(&whole), magenta(&cut));
    assert!(
        cut > whole / 4 && cut < whole * 3 / 4,
        "{cut} of {whole} magenta texels"
    );
}

#[test]
fn only_an_opaque_or_cut_out_material_takes_a_shader() {
    use oag_trackfile::art::{Art, ArtMaterial, ArtMesh, Blend, ShadowRole};
    let mesh = |name: &str, blend| ArtMesh {
        name: name.to_string(),
        positions: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        normals: vec![[0.0, 0.0, 1.0]; 3],
        texcoords: vec![[0.0; 2]; 3],
        colours: vec![[1.0; 4]; 3],
        indices: vec![0, 1, 2],
        material: ArtMaterial {
            texture: None,
            blend,
            culled: false,
            lit: false,
            alpha_ref: Some(127),
        },
        shadow: ShadowRole::None,
        layer: 0,
        transform: None,
        pad: None,
        pad_index: None,
        shader: Some("window".to_string()),
    };
    let art = Art {
        meshes: [
            ("opaque", Blend::Opaque),
            ("cutout", Blend::Cutout),
            ("alpha", Blend::Alpha),
            ("additive", Blend::Additive),
            ("unblended", Blend::Unblended),
        ]
        .map(|(name, blend)| mesh(name, blend))
        .to_vec(),
        textures: Vec::new(),
        sky: None,
        skybox: None,
        sun: None,
        ambient: None,
        lights: Vec::new(),
        lens_flare: None,
        animations: Vec::new(),
        draw_collision: false,
        sun_rotation: None,
    };
    let mut report = Vec::new();
    let surfaces = crate::foreign::art::surfaces::surfaces(&art, &Vec::new(), &mut report);
    let taken: Vec<_> = surfaces
        .iter()
        .map(|s| (s.mesh.as_str(), s.cutout))
        .collect();
    assert_eq!(taken, [("opaque", None), ("cutout", Some(127.0 / 255.0))]);
    assert_eq!(report.len(), 3, "{report:?}");
    assert!(report.iter().all(|line| line.contains("see-through")));
}
