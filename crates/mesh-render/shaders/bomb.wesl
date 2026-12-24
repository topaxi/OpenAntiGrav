// The arithmetic of HD's Detonator bomb programs, without their texture taps: the body, the
// equalisers and the glow edges' constants (the rays and the lamps are one product each). Read off
// the materials' microcode; the law and its register notes are in `oag_mesh::mesh::rcs::bomb_tint`.

import package::shade::vivid_light;

// The glow edges' `Distortion` and `Speed`, which the bomb's draw writes as one constant each.
const RING_DISTORTION: f32 = 0.1;
const RING_SPEED: f32 = 0.1;

// A bomb's brightness at rest and what a hit's flash adds: `rest + 2 flash`.
const BODY_REST: f32 = 0.2;
const EQUALISER_REST: f32 = 0.8;
const FLASH_GAIN: f32 = 2.0;

// `0.92 sat(N.V)` in the frame the vertex program hands over: the eye on the object matrix's own
// scaled tangent and normal and on their cross product, which carries the scale twice, normalised
// there and dotted with the map as stored.
fn bomb_facing(texel: vec4<f32>, normal: vec3<f32>, tangent: vec4<f32>, eye: vec3<f32>) -> f32 {
    let bitangent = cross(normal, tangent.xyz) * (tangent.w * 2.0 - 1.0);
    let turned = vec3<f32>(dot(eye, tangent.xyz), dot(eye, bitangent), dot(eye, normal));
    let unit = turned * inverseSqrt(max(dot(turned, turned), 1.0e-12));
    return 0.919922 * clamp(dot(unit, texel.xyz * 2.0 - 1.0), 0.0, 1.0);
}

// The flash a part's brightness stands for, which is also its `Envmap`.
fn bomb_flash(brightness: f32, equaliser: bool) -> f32 {
    return max((brightness - select(BODY_REST, EQUALISER_REST, equaliser)) / FLASH_GAIN, 0.0);
}

fn bomb_overlay(x: vec3<f32>, y: vec3<f32>) -> vec3<f32> {
    return select(1.0 - 2.0 * (1.0 - x) * (1.0 - y), 2.0 * x * y, x < vec3<f32>(0.5));
}

// The body and the equalisers at `facing`; `environment` is the spectrum tap already weighted.
fn bomb_shell(colour: vec3<f32>, brightness: f32, facing: f32, environment: vec3<f32>, equaliser: bool) -> vec3<f32> {
    let power = 4.0 * clamp(1.0 - brightness, 0.0, 1.0) + 1.0;
    let under = 0.199951 * colour;
    let base = select(
        vivid_light(vec3<f32>(facing), under),
        1.0 - abs(under - vec3<f32>(facing)),
        equaliser,
    );
    let lit = bomb_overlay(
        pow(max(base, vec3<f32>(1.0e-6)), vec3<f32>(power)),
        0.899902 * colour + environment,
    );
    return lit * select(brightness, 1.0, equaliser);
}
