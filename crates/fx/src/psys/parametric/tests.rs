use oag_core::Rng;

use super::*;
use crate::psys::System;

const HEADER: &str = "toml-schema = { location = \"https://openantigrav.pages.dev/mods/schemas/v1/effect.tosd\", version = \"1.0.0\" }\n";

const GOOD: &str = r##"
axis = "rear"
[[emitter]]
name = "arc"
duration = 6
per-emission = [2, 4]
lifetime = [12, 4]
speed = [0.8, 0.3]
spread = 25
drag = 0.95
size = [[0.0, 0.05], [1.0, 0.01]]
alpha = [[0.0, 1.0], [1.0, 0.0]]
colour = [[0.0, "#ffffff"], [0.3, "#ff3010"], [1.0, "#400000"]]
"##;

fn none(_: &TextureRef<'_>) -> Result<Sprite, String> {
    Err("no such picture".to_string())
}

fn no_shader(_: &str) -> Result<u16, String> {
    Err("no such shader".to_string())
}

fn file(body: &str) -> String {
    format!("{HEADER}{body}")
}

#[test]
fn an_effect_file_plays_through_the_same_system_as_a_disc_effect() {
    let parsed = parse(&file(GOOD), &mut none, &mut no_shader).expect("a good file parses");
    assert_eq!(parsed.axis, Axis::Rear);
    assert_eq!(parsed.effect.emitters.len(), 1);
    assert_eq!(parsed.effect.roots(), &[0]);

    let mut rng = Rng::new(7);
    let mut system = System::new();
    system.ignite(&parsed.effect, Vec3::ZERO, 1.0);
    let mut most = 0;
    for _ in 0..30 {
        system.advance(&parsed.effect, 1.0 / 60.0, Vec3::ZERO, Vec3::Y, &mut rng);
        most = most.max(system.alive_count());
    }
    assert!(most > 0, "the emitter never put a particle in the air");
    for _ in 0..60 {
        system.advance(&parsed.effect, 1.0 / 60.0, Vec3::ZERO, Vec3::Y, &mut rng);
    }
    assert_eq!(system.alive_count(), 0, "a 6-tick emitter died out");
}

#[test]
fn the_gradient_is_baked_over_a_particles_life() {
    let parsed = parse(&file(GOOD), &mut none, &mut no_shader).unwrap();
    let palette = &parsed.effect.emitters[0].palette;
    assert_eq!(palette[0][..3], [1.0, 1.0, 1.0]);
    let mid = palette[(0.3_f32 * 255.0).round() as usize];
    assert!((mid[0] - 1.0).abs() < 0.01 && mid[1] < 0.3, "{mid:?}");
    assert!(palette[255][0] < 0.3 && palette[255][1] == 0.0);
}

#[test]
fn a_broken_file_is_refused_by_name() {
    let cases = [
        ("not toml", "[[emitter".to_string(), "TOML"),
        ("no header", GOOD.to_string(), "toml-schema"),
        ("no emitter", file("axis = \"up\"\n"), "no [[emitter]]"),
        ("unknown key", file(&GOOD.replace("drag", "dragg")), "dragg"),
        (
            "zero interval",
            file(&GOOD.replace("duration = 6", "duration = 6\ninterval = [0, 1]")),
            "interval",
        ),
        (
            "keys out of order",
            file(&GOOD.replace("[1.0, 0.01]", "[0.0, 0.01]")),
            "ascend",
        ),
        (
            "bad colour",
            file(&GOOD.replace("#400000", "red")),
            "colour",
        ),
        (
            "nan",
            file(&GOOD.replace("speed = [0.8, 0.3]", "speed = [nan, 0.3]")),
            "finite",
        ),
        (
            "a texture the mod lacks",
            file(&GOOD.replace("drag = 0.95", "drag = 0.95\ntexture = \"fx/none.png\"")),
            "fx/none.png",
        ),
    ];
    for (what, text, names) in cases {
        let error = parse(&text, &mut none, &mut no_shader).expect_err(what);
        assert!(
            error.to_string().contains(names),
            "{what}: {error} should name {names}"
        );
    }
}

#[test]
fn a_texture_of_the_mod_reaches_the_emitter() {
    let sprite = Sprite {
        width: 1,
        height: 1,
        rgba: vec![255; 4].into(),
        chain: None,
    };
    let text = file(&GOOD.replace("drag = 0.95", "drag = 0.95\ntexture = \"fx/glow.png\""));
    let parsed = parse(
        &text,
        &mut |wanted| match wanted {
            TextureRef::Mod("fx/glow.png") => Ok(sprite.clone()),
            _ => Err("no".to_string()),
        },
        &mut no_shader,
    )
    .unwrap();
    assert_eq!(parsed.effect.emitters[0].sprite.as_ref(), Some(&sprite));

    let host = file(&GOOD.replace(
        "drag = 0.95",
        "drag = 0.95\ntexture = { entry = \"Data\\\\x.vex\", name = \"spark.tga\" }",
    ));
    let mut asked = None;
    let parsed = parse(
        &host,
        &mut |wanted| {
            asked = Some(format!("{wanted:?}"));
            Ok(sprite.clone())
        },
        &mut no_shader,
    )
    .unwrap();
    assert!(asked.unwrap().contains("spark.tga"));
    assert!(parsed.effect.emitters[0].sprite.is_some());
}

/// A `shader` key names a place through the caller, draws that emitter out of both blend
/// classes and onto its shader's list, and leaves the quad's uv `0..1`.
#[test]
fn an_emitter_with_a_shader_draws_through_it_alone() {
    let text = file(GOOD).replacen("[[emitter]]", "[[emitter]]\nshader = \"portal\"", 1);
    let parsed = parse(&text, &mut none, &mut |name| {
        assert_eq!(name, "portal");
        Ok(7)
    })
    .unwrap();
    assert_eq!(parsed.effect.emitters[0].shader, Some(7));
    let mut system = System::new();
    system.ignite(&parsed.effect, Vec3::ZERO, 1.0);
    let mut rng = Rng::new(1);
    for _ in 0..4 {
        system.advance(&parsed.effect, 1.0 / 60.0, Vec3::ZERO, Vec3::Y, &mut rng);
    }
    let (additive, alpha) = system.vertices(&parsed.effect, Vec3::X, Vec3::Y);
    assert!(additive.is_empty() && alpha.is_empty());
    let mut shaded = Vec::new();
    system.extend_shaded(
        &mut shaded,
        &parsed.effect,
        Vec3::X,
        Vec3::Y,
        crate::psys::Cull::NONE,
    );
    assert_eq!(shaded.len(), 1, "every particle on its one list");
    assert_eq!(shaded[0].0, 7);
    assert!(!shaded[0].1.is_empty());
    assert_eq!(shaded[0].1[0].texcoord, [0.0, 1.0]);
}

#[test]
fn a_shader_is_refused_beside_a_texture_and_when_the_mod_has_none_of_that_name() {
    let named = file(GOOD).replacen("[[emitter]]", "[[emitter]]\nshader = \"gone\"", 1);
    let why = parse(&named, &mut none, &mut no_shader)
        .unwrap_err()
        .to_string();
    assert!(why.contains("shader gone: no such shader"), "{why}");
    let both = named.replacen(
        "shader = \"gone\"",
        "shader = \"a\"\ntexture = \"a.png\"",
        1,
    );
    let why = parse(&both, &mut none, &mut |_| Ok(1))
        .unwrap_err()
        .to_string();
    assert!(why.contains("its own texture"), "{why}");
}

#[test]
fn tint_trail_marks_its_emitter_and_no_other_value_is_accepted() {
    let plain = parse(&file(GOOD), &mut none, &mut no_shader).unwrap();
    assert_eq!(plain.trail_tinted, [false]);
    let tinted = format!("{GOOD}tint = \"trail\"\n");
    let tinted = parse(&file(&tinted), &mut none, &mut no_shader).unwrap();
    assert_eq!(tinted.trail_tinted, [true]);
    let other = format!("{GOOD}tint = \"ship\"\n");
    assert!(parse(&file(&other), &mut none, &mut no_shader).is_err());
}

#[test]
fn streak_and_inherit_velocity_parse_and_refuse_out_of_range() {
    let body = format!("{GOOD}streak = 0.6\ninherit-velocity = 0.5\n");
    let parsed = parse(&file(&body), &mut none, &mut no_shader).unwrap();
    let emitter = &parsed.effect.emitters[0];
    assert_eq!(emitter.velocity_inherit, 0.5);
    assert!(matches!(emitter.render, crate::psys::Render::Streak { .. }));
    for bad in ["streak = 8.5", "streak = -1.0", "inherit-velocity = 1.5"] {
        let body = format!("{GOOD}{bad}\n");
        assert!(
            parse(&file(&body), &mut none, &mut no_shader).is_err(),
            "{bad}"
        );
    }
}
