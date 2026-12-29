//! The art section (ADR-0076): a round trip that is exact, a file with no art
//! that is what 1.0 wrote, and every way an art section is refused by name.

use oag_trackfile::art::HostName;
use oag_trackfile::art::visibility;
use oag_trackfile::art::{
    Art, ArtMaterial, ArtMesh, Blend, LensFlare, Light, ShadowRole, Sun, TextureSource,
};
use oag_trackfile::{Error, Track, fixture, from_parts, to_parts};

/// Two triangles of a unit quad: project-authored, never disc content.
fn quad(name: &str, texture: Option<usize>) -> ArtMesh {
    ArtMesh {
        name: name.to_string(),
        positions: vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 0.0, 1.0],
            [0.0, 0.0, 1.0],
        ],
        normals: vec![[0.0, 1.0, 0.0]; 4],
        texcoords: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
        colours: vec![[0.25, 0.5, 0.75, 1.0]; 4],
        indices: vec![0, 1, 2, 0, 2, 3],
        material: ArtMaterial {
            texture,
            blend: Blend::Cutout,
            culled: false,
            lit: false,
            alpha_ref: None,
            glow: None,
            shine: None,
            water: None,
        },
        shadow: ShadowRole::Cast,
        layer: 0,
        scroll: None,
        transform: None,
        pad: None,
        pad_index: None,
        section: None,
        shader: None,
    }
}

pub(crate) fn art() -> Art {
    let mut kerb = quad("kerb", Some(0));
    kerb.material.alpha_ref = Some(0);
    kerb.layer = 0x4a00_0000;
    kerb.shader = Some("hologram".to_string());
    Art {
        meshes: vec![kerb, quad("bare", None)],
        textures: vec![
            TextureSource::Image("checker.png".into()),
            TextureSource::Host {
                entry: r"Data\Tracks\01_Track.vex".into(),
                name: "LensflareComponents.tga".into(),
                also: vec![HostName {
                    entry: r"Data\Tracks\02_Track.vex".into(),
                    name: "Flare.tga".into(),
                }],
            },
        ],
        sky: Some(r"Data\Tracks\01_Track.vex".into()),
        skybox: None,
        sun: Some(Sun {
            direction: [0.0, 1.0, 0.0],
            colour: [1.0, 0.9, 0.7],
            intensity: 2.5,
            angular_diameter: 0.53,
            shadows: true,
        }),
        ambient: Some([0.1, 0.1, 0.15]),
        lights: vec![Light::Directional {
            direction: [1.0, 0.0, 0.0],
            colour: [0.2, 0.3, 0.4],
            intensity: 1.0,
        }],
        lens_flare: Some(LensFlare {
            direction: None,
            colour: None,
            atlas: Some(1),
        }),
        animations: Vec::new(),
        draw_collision: false,
        sun_rotation: None,
        cameras: vec![oag_trackfile::art::broadcast::Camera {
            eye: [4.0, 9.0, 2.0],
            aim: [0.5, 1.0, 3.0],
        }],
        screen: None,
        start_board: None,
        sections: Vec::new(),
        effects: vec![oag_trackfile::art::effect::Effect {
            name: "WO_BLUE_WELDER".into(),
            position: [1.0, 20.0, 3.0],
            up: [0.0, -1.0, 0.0],
            bursts: Some(oag_trackfile::art::effect::Bursts {
                every: 6.0,
                at: vec![[0.5, 0.25], [3.0, 0.5]],
            }),
            light: Some(oag_trackfile::art::effect::Glow {
                colour: [0.5, 0.75, 1.0],
                inner: 10.0,
                outer: 80.0,
            }),
        }],
    }
}

pub(crate) fn with_art(art: Art) -> Track {
    Track {
        // The art borrows host textures, so the track names their disc.
        host: art
            .borrows_from_a_disc()
            .then(|| "wipeout-pulse".to_string()),
        art: Some(art),
        ..fixture::oval()
    }
}

fn round(track: &Track) -> Track {
    let p = to_parts(track, "t.glb").expect("writable");
    let loaded = from_parts(&p.manifest, &p.glb).expect("reads");
    assert!(loaded.unread.is_empty(), "{:?}", loaded.unread);
    loaded.track
}

#[test]
fn art_reads_back_identical_and_stays_byte_stable() {
    let track = with_art(art());
    let back = round(&track);
    assert_eq!(back, track);
    assert_eq!(
        to_parts(&track, "t.glb").unwrap(),
        to_parts(&back, "t.glb").unwrap()
    );
}

#[test]
fn a_track_without_art_writes_no_art_keys() {
    let p = to_parts(&fixture::oval(), "t.glb").unwrap();
    assert!(!p.manifest.contains("art"), "{}", p.manifest);
    assert_eq!(round(&fixture::oval()).art, None);
}

#[test]
fn an_empty_art_section_survives() {
    let track = with_art(Art::default());
    assert_eq!(round(&track).art, Some(Art::default()));
}

#[test]
fn a_texture_that_names_nothing_is_refused_by_name() {
    let mut a = art();
    a.meshes[0].material.texture = Some(9);
    let err = to_parts(&with_art(a), "t.glb").unwrap_err();
    assert!(matches!(err, Error::Range { .. }), "{err}");
    assert!(err.to_string().contains("texture 9"), "{err}");
}

#[test]
fn a_flare_with_no_sun_is_refused() {
    let mut a = art();
    a.sun = None;
    let err = to_parts(&with_art(a), "t.glb").unwrap_err();
    assert!(err.to_string().contains("lensflare"), "{err}");
}

#[test]
fn a_sun_direction_that_is_not_a_unit_vector_is_refused() {
    let mut a = art();
    a.sun.as_mut().unwrap().direction = [0.0, 2.0, 0.0];
    let err = to_parts(&with_art(a), "t.glb").unwrap_err();
    assert!(err.to_string().contains("not 1"), "{err}");
}

#[test]
fn a_mesh_whose_arrays_disagree_is_refused() {
    let mut a = art();
    a.meshes[0].colours.pop();
    let err = to_parts(&with_art(a), "t.glb").unwrap_err();
    assert!(matches!(err, Error::Accessor { .. }), "{err}");
}

#[test]
fn an_unknown_art_manifest_key_is_reported_as_unread() {
    let p = to_parts(&with_art(art()), "t.glb").unwrap();
    let manifest = p.manifest.replacen("[art]\n", "[art]\nfuture = 1\n", 1);
    let loaded = from_parts(&manifest, &p.glb).unwrap();
    assert!(
        loaded.unread.iter().any(|u| u.contains("art.future")),
        "{:?}",
        loaded.unread
    );
}

#[test]
fn a_manifest_that_counts_art_the_glb_lacks_is_refused() {
    let p = to_parts(&with_art(art()), "t.glb").unwrap();
    let none = to_parts(&fixture::oval(), "t.glb").unwrap();
    let err = from_parts(&p.manifest, &none.glb).unwrap_err();
    assert!(matches!(err, Error::CountMismatch { .. }), "{err}");
}

#[test]
fn a_sun_that_does_not_say_casts() {
    let p = to_parts(&with_art(art()), "t.glb").unwrap();
    assert!(p.manifest.contains("shadows = true"), "{}", p.manifest);
    let manifest = p.manifest.replacen("shadows = true\n", "", 1);
    let loaded = from_parts(&manifest, &p.glb).unwrap();
    assert!(loaded.track.art.unwrap().sun.unwrap().shadows);
}

#[test]
fn a_light_row_that_is_not_a_unit_vector_is_refused() {
    let mut a = art();
    a.lights[0] = Light::Directional {
        direction: [0.0, 0.5, 0.0],
        colour: [1.0; 3],
        intensity: 1.0,
    };
    let err = to_parts(&with_art(a), "t.glb").unwrap_err();
    assert!(err.to_string().contains("art light 0"), "{err}");
}

#[test]
fn absent_layer_and_alpha_ref_read_as_zero_and_none() {
    let back = round(&with_art(art()));
    let meshes = &back.art.unwrap().meshes;
    assert_eq!(
        (meshes[0].layer, meshes[0].material.alpha_ref),
        (0x4a00_0000, Some(0))
    );
    assert_eq!((meshes[1].layer, meshes[1].material.alpha_ref), (0, None));
}

/// The own sky (ADR-0076 decision 14) round-trips, and every way it can be
/// wrong is refused by name: beside a host sky, half a gradient, a face with
/// neither a texture nor the gradient, a face row past the textures.
#[test]
fn an_own_skybox_round_trips_and_is_refused_where_it_cannot_draw() {
    use oag_trackfile::art::Skybox;
    let mut a = art();
    a.sky = None;
    a.skybox = Some(Skybox {
        faces: [None, None, Some(0), None, None, None],
        zenith: Some([0.1, 0.2, 0.6]),
        horizon: Some([0.7, 0.8, 0.9]),
    });
    let track = with_art(a.clone());
    assert_eq!(round(&track), track);
    let gradient_only = Skybox {
        faces: [None; 6],
        ..a.skybox.unwrap()
    };
    let mut g = a.clone();
    g.skybox = Some(gradient_only);
    assert_eq!(round(&with_art(g.clone())), with_art(g));

    let refused = |edit: &dyn Fn(&mut Art)| {
        let mut bad = a.clone();
        edit(&mut bad);
        assert!(
            matches!(to_parts(&with_art(bad), "t.glb"), Err(Error::Range { .. })),
            "accepted"
        );
    };
    refused(&|b| b.sky = Some(r"Data\Tracks\01_Track.vex".into()));
    refused(&|b| b.skybox.as_mut().unwrap().zenith = None);
    refused(&|b| {
        let s = b.skybox.as_mut().unwrap();
        (s.zenith, s.horizon) = (None, None);
    });
    refused(&|b| b.skybox.as_mut().unwrap().faces[0] = Some(9));
}
/// A pad plate (`oag_pad`) reads back as tagged; an unknown tag and a plate an
/// animation moves are refused by name.
#[test]
fn a_pad_plate_round_trips_and_is_refused_when_wrong() {
    use oag_trackfile::art::PadPlate;
    let mut a = art();
    a.meshes[1].pad = Some(PadPlate::Weapon);
    let track = with_art(a);
    let back = round(&track);
    assert_eq!(
        back.art.as_ref().unwrap().meshes[1].pad,
        Some(PadPlate::Weapon)
    );
    assert_eq!(back, track);

    let p = to_parts(&track, "t.glb").unwrap();
    let mut glb = p.glb.clone();
    let from = b"\"oag_pad\":\"weapon\"";
    let at = glb
        .windows(from.len())
        .position(|w| w == from)
        .expect("tagged");
    glb[at..at + from.len()].copy_from_slice(b"\"oag_pad\":\"wobble\"");
    let err = from_parts(&p.manifest, &glb).unwrap_err();
    assert!(err.to_string().contains("oag_pad"), "{err}");

    let mut moving = crate::motion::moving();
    moving.art.as_mut().unwrap().meshes[1].pad = Some(PadPlate::Speedup);
    let err = to_parts(&moving, "t.glb").unwrap_err();
    assert!(err.to_string().contains("pads never move"), "{err}");
}

/// `[art] draw_collision`: absent reads as false and writes no key; true round
/// trips and is schema-valid.
#[test]
fn draw_collision_is_a_switch_absent_meaning_off() {
    let off = to_parts(&with_art(art()), "t.glb").unwrap();
    assert!(!off.manifest.contains("draw_collision"), "{}", off.manifest);
    let mut a = art();
    a.draw_collision = true;
    let track = with_art(a);
    let on = to_parts(&track, "t.glb").unwrap();
    assert!(
        on.manifest.contains("draw_collision = true"),
        "{}",
        on.manifest
    );
    oag_schema::validate::accepts("track", 1, &on.manifest).expect("schema-valid");
    assert_eq!(round(&track), track);
}

#[test]
fn the_schema_takes_the_screen_the_start_board_and_the_visibility_table() {
    let mut a = art();
    a.screen = Some(oag_trackfile::art::broadcast::Screen {
        mesh: "kerb".into(),
    });
    a.start_board = Some(oag_trackfile::art::broadcast::StartBoard {
        mesh: "bare".into(),
    });
    a.sections = vec![section(0, &[1]), section(1, &[])];
    let track = with_art(a);
    let parts = to_parts(&track, "t.glb").unwrap();
    oag_schema::validate::accepts("track", 1, &parts.manifest).expect("schema-valid");
    assert_eq!(round(&track), track);
}

#[test]
fn a_water_surface_keeps_the_size_of_its_waves() {
    for waves in [ArtMaterial::WAVES, 80.0] {
        let mut a = art();
        a.meshes[0].material.water = Some(waves);
        let track = with_art(a);
        assert_eq!(round(&track), track);
    }
}

fn section(id: u8, sees: &[u8]) -> visibility::Section {
    visibility::Section {
        id,
        min: [-1.0, -2.0, -3.0],
        max: [4.0, 5.0, 6.5],
        sees: sees.to_vec(),
    }
}

#[test]
fn a_visibility_table_reads_back_and_a_file_without_one_names_none() {
    let mut a = art();
    a.sections = vec![section(3, &[63]), section(63, &[])];
    a.meshes[0].section = Some(3);
    let track = with_art(a);
    assert_eq!(round(&track), track);
    let plain = to_parts(&with_art(art()), "t.glb").unwrap();
    assert!(!plain.manifest.contains("section"), "{}", plain.manifest);
}

#[test]
fn a_visibility_table_that_does_not_add_up_is_refused() {
    let refused = |change: &dyn Fn(&mut Art)| {
        let mut a = art();
        a.sections = vec![section(0, &[1]), section(1, &[])];
        change(&mut a);
        to_parts(&with_art(a), "t.glb").unwrap_err().to_string()
    };
    assert!(refused(&|a| a.sections[1].id = 64).contains("below 64"));
    assert!(refused(&|a| a.sections[1].id = 0).contains("twice"));
    assert!(refused(&|a| a.sections[0].sees = vec![2]).contains("sees 2"));
    assert!(refused(&|a| a.sections[0].min[1] = 9.0).contains("inside out"));
    assert!(refused(&|a| a.meshes[0].section = Some(7)).contains("7 is no section"));
    let moving = refused(&|a| {
        a.meshes[0].section = Some(1);
        a.meshes[0].transform = Some(oag_trackfile::art::motion::Trs::IDENTITY);
    });
    assert!(moving.contains("a mesh that moves"), "{moving}");
}

fn named<'a>(art: &'a mut Art, name: &str) -> &'a mut ArtMesh {
    let mesh = art.meshes.iter_mut().find(|m| m.name == name);
    mesh.expect("the art has it")
}

/// Why a file whose art `change` spoilt is refused.
fn refusal(change: &dyn Fn(&mut Art)) -> String {
    let mut a = art();
    change(&mut a);
    to_parts(&with_art(a), "t.glb").unwrap_err().to_string()
}

#[test]
fn a_glowing_shining_sliding_surface_reads_back() {
    let mut a = art();
    a.meshes[0].material.glow = Some(255);
    a.meshes[0].material.shine = Some(1);
    a.meshes[0].scroll = Some([-2.25, 0.5]);
    let track = with_art(a);
    assert_eq!(round(&track), track);
}

#[test]
fn a_surface_that_shines_with_no_texture_or_slides_without_end_is_refused() {
    assert!(refusal(&|a| a.meshes[0].material.shine = Some(7)).contains("texture 7"));
    assert!(refusal(&|a| a.meshes[0].scroll = Some([f32::INFINITY, 0.0])).contains("scroll"));
}

/// A value of the wrong kind in a node's extras is refused with its key's name.
#[test]
fn a_node_extra_of_the_wrong_kind_is_refused_by_name() {
    let mut a = art();
    let m = &mut a.meshes[0];
    m.material.glow = Some(111);
    m.material.water = Some(77.0);
    m.scroll = Some([0.5, 0.25]);
    let p = to_parts(&with_art(a), "t.glb").unwrap();
    for (key, good, bad) in [
        ("oag_glow", "\"oag_glow\":111", "\"oag_glow\":256"),
        ("oag_glow", "\"oag_glow\":111", "\"oag_glow\":-11"),
        ("oag_water", "\"oag_water\":77.0", "\"oag_water\":-7.0"),
        ("oag_water", "\"oag_water\":77.0", "\"oag_water\":\"77\""),
        (
            "oag_scroll",
            "\"oag_scroll\":[0.5,0.25]",
            "\"oag_scroll\":[0.5,null]",
        ),
    ] {
        let err = from_parts(&p.manifest, &patched(&p.glb, good, bad)).unwrap_err();
        assert!(err.to_string().contains(key), "{bad}: {err}");
    }
}

/// `glb` with `good` in its JSON chunk replaced by `bad`, which is no longer.
fn patched(glb: &[u8], good: &str, bad: &str) -> Vec<u8> {
    let mut out = glb.to_vec();
    let at = out
        .windows(good.len())
        .position(|w| w == good.as_bytes())
        .unwrap_or_else(|| panic!("the file writes {good}"));
    let bad = format!("{bad:<width$}", width = good.len());
    assert_eq!(bad.len(), good.len());
    out[at..at + good.len()].copy_from_slice(bad.as_bytes());
    out
}

#[test]
fn a_trackside_camera_nowhere_is_refused() {
    assert!(refusal(&|a| a.cameras[0].eye[1] = f32::NAN).contains("art camera 0"));
    assert!(refusal(&|a| a.cameras[0].aim[2] = f32::INFINITY).contains("art camera 0"));
}

#[test]
fn a_screen_names_one_still_textured_mesh_or_is_refused() {
    let screen = |mesh: &str| Some(oag_trackfile::art::broadcast::Screen { mesh: mesh.into() });
    assert!(refusal(&|a| a.screen = screen("nowhere")).contains("is no art mesh"));
    assert!(refusal(&|a| a.screen = screen("bare")).contains("has no texture"));
    let twice = refusal(&|a| {
        a.screen = screen("kerb");
        a.meshes[1].name = "kerb".into();
    });
    assert!(twice.contains("more than one"), "{twice}");
    let moving = refusal(&|a| {
        a.screen = screen("kerb");
        named(a, "kerb").transform = Some(oag_trackfile::art::motion::Trs::IDENTITY);
    });
    assert!(moving.contains("moves"), "{moving}");
}

#[test]
fn a_start_board_names_one_still_mesh_of_its_own_or_is_refused() {
    use oag_trackfile::art::broadcast::{Screen, StartBoard};
    let board = |mesh: &str| Some(StartBoard { mesh: mesh.into() });
    assert!(refusal(&|a| a.start_board = board("nowhere")).contains("is no art mesh"));
    let twice = refusal(&|a| {
        a.start_board = board("kerb");
        a.meshes[1].name = "kerb".into();
    });
    assert!(twice.contains("more than one"), "{twice}");
    let moving = refusal(&|a| {
        a.start_board = board("kerb");
        named(a, "kerb").transform = Some(oag_trackfile::art::motion::Trs::IDENTITY);
    });
    assert!(
        moving.contains("start_board") && moving.contains("moves"),
        "{moving}"
    );
    let shared = refusal(&|a| {
        a.start_board = board("kerb");
        a.screen = Some(Screen {
            mesh: "kerb".into(),
        });
    });
    assert!(shared.contains("is the screen"), "{shared}");
}

#[test]
fn an_effect_without_a_name_a_direction_or_a_reach_is_refused() {
    assert!(refusal(&|a| a.effects[0].name.clear()).contains("has no name"));
    assert!(refusal(&|a| a.effects[0].up = [0.0, -2.0, 0.0]).contains("not 1"));
    assert!(refusal(&|a| a.effects[0].position[0] = f32::NAN).contains("art effect 0"));
    let dark = refusal(&|a| a.effects[0].light.as_mut().unwrap().outer = 10.0);
    assert!(dark.contains("reaches no further"), "{dark}");
}

#[test]
fn a_file_without_the_later_keys_writes_none_of_them() {
    let mut a = art();
    a.cameras.clear();
    a.effects.clear();
    let p = to_parts(&with_art(a), "t.glb").unwrap();
    for key in ["camera", "screen", "effect", "section"] {
        assert!(!p.manifest.contains(key), "{key}: {}", p.manifest);
    }
    let json = String::from_utf8_lossy(&p.glb);
    for key in [
        "oag_glow",
        "oag_shine",
        "oag_water",
        "oag_scroll",
        "oag_section",
    ] {
        assert!(!json.contains(key), "{key}");
    }
}
