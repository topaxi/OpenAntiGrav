// A camera's picture as a wall of lamps shows it, and that picture halved for the next mip
// level. See `post::led_wall`.

import oag_shaders::fullscreen::{VertexOutput, fullscreen_triangle};

// Lamps across and down: coarse enough to read as a wall from the grid, fine enough to leave
// a craft recognisable.
const LAMPS: vec2<f32> = vec2<f32>(320.0, 180.0);

@group(0) @binding(0) var source_tex: texture_2d<f32>;
@group(0) @binding(1) var source_sampler: sampler;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> VertexOutput {
    return fullscreen_triangle(index);
}

// For a wall whose mesh runs `v` upwards, the way the originals' own pictures lie.
@vertex
fn vs_flipped(@builtin(vertex_index) index: u32) -> VertexOutput {
    var out = fullscreen_triangle(index);
    out.uv.y = 1.0 - out.uv.y;
    return out;
}

fn picture(uv: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(source_tex, source_sampler, uv, 0.0).rgb;
}

// How bright a lamp is at `at`, 0..1 across its own cell: dark at the seams, more so between
// the rows.
fn lamp(at: vec2<f32>) -> f32 {
    let from_seam = min(at, 1.0 - at) * 2.0;
    let across = mix(0.80, 1.0, smoothstep(0.0, 0.55, from_seam.x));
    let down = mix(0.58, 1.0, smoothstep(0.0, 0.7, from_seam.y));
    return across * down;
}

fn wall(uv: vec2<f32>, colour: vec3<f32>) -> vec4<f32> {
    let edge = min(uv, 1.0 - uv) * vec2<f32>(16.0, 9.0);
    let falloff = mix(0.72, 1.0, smoothstep(0.0, 1.1, min(edge.x, edge.y)));
    // The lamps burn brighter than the scene they show, with a shoulder so that lights keep
    // their shape.
    let burnt = 1.0 - exp(-3.2 * pow(colour, vec3<f32>(1.15)));
    return vec4<f32>(burnt * 1.2 * lamp(fract(uv * LAMPS)) * falloff, 1.0);
}

fn encode(colour: vec3<f32>) -> vec3<f32> {
    let low = colour * 12.92;
    let high = 1.055 * pow(max(colour, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.4)) - 0.055;
    return select(high, low, colour <= vec3<f32>(0.0031308));
}

// Half the sharp picture, half each lamp's own colour.
fn lamps(uv: vec2<f32>) -> vec3<f32> {
    let centre = (floor(uv * LAMPS) + 0.5) / LAMPS;
    return mix(picture(uv), picture(centre), 0.5);
}

@fragment
fn fs_wall(in: VertexOutput) -> @location(0) vec4<f32> {
    return wall(in.uv, lamps(in.uv));
}

// A source whose view decodes sRGB on read.
@fragment
fn fs_wall_linear(in: VertexOutput) -> @location(0) vec4<f32> {
    return wall(in.uv, encode(lamps(in.uv)));
}

@fragment
fn fs_halve(in: VertexOutput) -> @location(0) vec4<f32> {
    return vec4<f32>(picture(in.uv), 1.0);
}
