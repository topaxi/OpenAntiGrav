// The right eye's picture, texel for texel, drawn over the left eye's through a write mask
// of green and blue: a colour anaglyph, red from the left eye, cyan from the right
// (`oag_post::anaglyph`).

import oag_shaders::fullscreen::fullscreen_clip;

@group(0) @binding(0) var right_eye: texture_2d<f32>;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    return fullscreen_clip(index);
}

@fragment
fn fs_main(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    return textureLoad(right_eye, vec2<i32>(position.xy), 0);
}
