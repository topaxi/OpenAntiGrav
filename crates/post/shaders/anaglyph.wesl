// A red/cyan anaglyph by Dubois' least-squares projection: both eyes' pictures, texel for
// texel, mixed in linear light into one (`oag_post::anaglyph`; `docs/rendering/stereo.md`,
// "Outputs"). Each output channel is a dot product with a row of the left eye and one of the
// right; the two rows sum to 1, so a grey in both eyes stays that grey.

import oag_shaders::colour::{srgb_decode, srgb_encode};
import oag_shaders::fullscreen::fullscreen_clip;

@group(0) @binding(0) var left_eye: texture_2d<f32>;
@group(0) @binding(1) var right_eye: texture_2d<f32>;

const LEFT_RED = vec3<f32>(0.4561, 0.500484, 0.176381);
const LEFT_GREEN = vec3<f32>(-0.0400822, -0.0378246, -0.0157589);
const LEFT_BLUE = vec3<f32>(-0.0152161, -0.0205971, -0.00546856);
const RIGHT_RED = vec3<f32>(-0.0434706, -0.0879388, -0.00155529);
const RIGHT_GREEN = vec3<f32>(0.378476, 0.73364, -0.0184503);
const RIGHT_BLUE = vec3<f32>(-0.0721527, -0.112961, 1.2264);

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    return fullscreen_clip(index);
}

@fragment
fn fs_main(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let at = vec2<i32>(position.xy);
    let left = textureLoad(left_eye, at, 0);
    let l = srgb_decode(left.rgb);
    let r = srgb_decode(textureLoad(right_eye, at, 0).rgb);
    let mixed = vec3<f32>(
        dot(LEFT_RED, l) + dot(RIGHT_RED, r),
        dot(LEFT_GREEN, l) + dot(RIGHT_GREEN, r),
        dot(LEFT_BLUE, l) + dot(RIGHT_BLUE, r),
    );
    return vec4<f32>(srgb_encode(clamp(mixed, vec3<f32>(0.0), vec3<f32>(1.0))), left.a);
}
