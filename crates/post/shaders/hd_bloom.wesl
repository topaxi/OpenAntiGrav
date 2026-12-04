// Wipeout HD's FunkLayerBloom passes, read out of the EBOOT's own fragment
// microcode and the PPU function that feeds it (FUN_003b4690) -
// docs/ghidra/functions/ps3-hdfury-eu/renderer.md, "The bloom chain, read
// pass by pass". The patched parameters arrive from the circuit's own
// .envsettings "HDR and Bloom" block; the inline constants are the
// executable's verbatim.

import oag_shaders::colour::{srgb_decode, srgb_encode};
import oag_shaders::fullscreen::{VertexOutput, fullscreen_triangle};

struct Constants {
    // One blur step: the authored tap spacing already divided by the buffer
    // size - the executable's own arithmetic, whose hard-coded divisors
    // 1/480 and 1/270 are exactly its quarter-res buffer of a 1080p frame.
    // Zero for the passes that do not step.
    step: vec2<f32>,
    // "Bloom from alpha contribution": the glow-mask term's weight.
    alpha_contribution: f32,
    // "Bloom from frame contribution": the luminance term's weight.
    frame_contribution: f32,
    // "Bloom from frame exponent": the luminance term's power.
    frame_exponent: f32,
    // "Bloom adaption rate": the per-frame lerp rate of the adapted
    // average luminance.
    adaption_rate: f32,
    // "Bloom adaption boost": scales the adapted luminance in the gate fade.
    adaption_boost: f32,
    // The "Tone" family, consumed by the resolve's exposure - see fs_encode.
    tone_adaption_boost: f32,
    tone_darkening_clamp: f32,
    tone_maximum_brightness: f32,
    // The resolve's read offset, in the drawn rectangle's own 0..1: half a
    // source texel on each axis, or zero where the title's final composite
    // reads on the texel centres. Only `fs_encode` reads it.
    read_shift: vec2<f32>,
    // Which sub-rectangle of every source in this chain was drawn, as a UV
    // scale and a clamp half a texel inside its edge. One pair for the whole
    // ladder: each level's viewport is its own size times the same fraction,
    // so the mapping from a level's 0..1 onto its drawn rectangle is that
    // fraction everywhere. Both are exactly 1.0 until a resolution controller
    // moves the render extent - see `post::sub_rectangle`.
    uv_scale: vec2<f32>,
    uv_max: vec2<f32>,
    // The same rectangle as it sits in the SCENE target, for the two taps that read it
    // (`drawn_scene`): a split view's rectangle starts away from the corner. Zero and
    // `uv_max` everywhere else, and for every whole picture.
    uv_offset: vec2<f32>,
    scene_max: vec2<f32>,
    // A stated adapted luma, written by `fs_adapt` instead of the lerp; negative for none.
    pinned_luma: f32,
    // The resolve's `scaleFeedback`: "Bloom feedback" (no circuit authors it; a Zone
    // race writes its own). Only `fs_encode` reads it.
    feedback: f32,
}

@group(0) @binding(0) var source_tex: texture_2d<f32>;
@group(0) @binding(1) var source_sampler: sampler;
@group(0) @binding(2) var<uniform> constants: Constants;
// Second input: the 1x1 adapted-luminance state for the gate, the adapt
// pass and the resolve. Bound to a dummy view on the passes that read only
// `source_tex`.
@group(0) @binding(3) var state_tex: texture_2d<f32>;
// Third input: the blurred bloom, for the resolve. Dummy elsewhere.
@group(0) @binding(4) var bloom_tex: texture_2d<f32>;
// Fourth input: the resolve's feedback buffer, the quarter-res scene. Dummy elsewhere.
@group(0) @binding(5) var feedback_tex: texture_2d<f32>;

// A source coordinate inside the drawn rectangle.
//
// Every level of this chain draws into the same fraction of its own target, so
// one scale maps a level's 0..1 onto what the level before it actually wrote.
// The clamp keeps a bilinear tap off the texels past that rectangle, which
// hold the clear rather than picture - the ladder's own downsampling is what
// would otherwise pull that inward, level by level, as a darkening edge.
fn drawn(uv: vec2<f32>) -> vec2<f32> {
    return min(uv * constants.uv_scale, constants.uv_max);
}

// The same, for a tap of the scene target itself: the rectangle may start away from the
// corner there (a view of a split). Every other level is a scratch texture whose
// rectangle starts at its own corner, so they read `drawn`. `x + 0.0` is `x`, so a
// rectangle at the corner reads the bits it always did.
fn drawn_scene(uv: vec2<f32>) -> vec2<f32> {
    return min(uv * constants.uv_scale + constants.uv_offset, constants.scene_max);
}

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> VertexOutput {
    return fullscreen_triangle(index);
}

// FunkLayerBloomGate_fp (0x92d580): the bright pass, over the quarter-res
// scene, exactly as the original runs it. Both terms and both engine-fed
// parameters are read:
//
//   gate = frame.rgb * frame.a * <alpha contribution>
//        + frame.rgb * pow(dot(frame.rgb, (0.9, 1.77, 0.33)), <exponent>)
//          * <frame contribution> * fade
//
// The microcode's `(1 - contribution.w * frame.a)` factor is dropped because
// FUN_003b4690 hard-codes contribution.w = 0, and its `+ additiveColour`
// because the engine writes {0,0,0,0} there outside an event flash (a grey
// whiteout driven by state this renderer does not model). `fade` is the
// engine's luminance adaptation:
//
//   fade = 1 - min(adapted * <Bloom adaption boost> * 0.25, 1)
//
// with 0.25 an inline constant of the executable and `adapted` the 1x1
// state fs_adapt below maintains.

// `luminance ^ frame_exponent`, with `x ^ 0` defined as 1 for every x. A bare `pow` is
// unspecified at an exponent of 0 in WGSL's own terms (`exp2(0 * log2(x))`), and an NVIDIA
// adapter returned 0 for it where an AMD one returns 1; the front end's model block authors an
// exponent of 0 and means the flat term.
fn luminance_term(luminance: f32) -> f32 {
    return select(pow(luminance, constants.frame_exponent), 1.0, constants.frame_exponent == 0.0);
}

fn gate_fade() -> f32 {
    let adapted = textureSample(state_tex, source_sampler, vec2<f32>(0.5, 0.5)).x;
    return 1.0 - min(adapted * constants.adaption_boost * 0.25, 1.0);
}

fn gated(frame: vec4<f32>, fade: f32) -> vec3<f32> {
    let luminance = max(dot(frame.rgb, vec3<f32>(0.9, 1.77, 0.33)), 0.0);
    return frame.rgb * frame.a * constants.alpha_contribution
        + frame.rgb
            * luminance_term(luminance)
            * (constants.frame_contribution * fade);
}

@fragment
fn fs_gate(in: VertexOutput) -> @location(0) vec4<f32> {
    let frame = surface(textureSample(source_tex, source_sampler, drawn(in.uv)));
    return vec4<f32>(gated(frame, gate_fade()), 1.0);
}

// The gate of a reduced glow, `Glow::Reduced`: an eighth-size target over the scene
// itself. One texel covers four quarter-size texels, each of which the original reads as
// the mean of four half-size ones, each a bilinear tap of the scene. So the sixteen taps
// below are taken and averaged four to a quarter texel, each quarter value is gated as
// `fs_gate` gates it, and the four results are averaged: the original's gate, boxed down.
// The offsets are in scene texels from the eighth texel's centre.
@fragment
fn fs_gate_reduced(in: VertexOutput) -> @location(0) vec4<f32> {
    let texel = 1.0 / vec2<f32>(textureDimensions(source_tex));
    let centre = in.uv * constants.uv_scale + constants.uv_offset;
    let fade = gate_fade();
    var sum = vec3<f32>(0.0);
    for (var quarter = 0; quarter < 4; quarter = quarter + 1) {
        let middle = vec2<f32>(f32(quarter % 2), f32(quarter / 2)) * 4.0 - 2.0;
        var frame = vec4<f32>(0.0);
        for (var tap = 0; tap < 4; tap = tap + 1) {
            let offset = middle + vec2<f32>(f32(tap % 2), f32(tap / 2)) * 2.0 - 1.0;
            let at = min(centre + offset * texel, constants.scene_max);
            frame = frame + scene_tap(textureSampleLevel(source_tex, source_sampler, at, 0.0));
        }
        sum = sum + gated(frame * 0.25, fade);
    }
    return vec4<f32>(sum * 0.25, 1.0);
}

// FunkLayerBloomDownsample_fp (0x92d780): a single tap - the filtering is the
// sampler's, exactly as the microcode leaves it. Serves the half and quarter
// copies (where a bilinear tap over an exact 2x halving is the 2x2 box mean)
// and the composite's colour half; the composite's
// additive "frame +=" is the pipeline's blend state, ONE/ONE as the
// engine's own glEnable-shaped state words select.
//
// **Alpha is carried through**, not stamped 1.0: it is the glow mask, the
// microcode's own alpha scale-and-bias runs at the engine's {scale 1,
// bias 0}, and a downsample that saturated it would hand the gate's
// alpha term the whole frame - measured as exactly the wall of white it
// sounds like.
@fragment
fn fs_copy(in: VertexOutput) -> @location(0) vec4<f32> {
    // The offset is zero on every pass but the first downsample's, the only one that
    // reads the scene target.
    return scene_tap(textureSample(source_tex, source_sampler, drawn_scene(in.uv)));
}

// **What an 8-bit render target does to a value, done where this chain reads
// one.** Every buffer the original's chain touches is
// `CELL_GCM_SURFACE_A8R8G8B8`: the scene target created at `0x003e17a0` and
// all seven ladder buffers `FUN_003af980` allocates - `li r6, 8` at seven
// separate call sites, read off `EBOOT.elf` together with the
// surface-format word builder (`FUN_005c9a50`) and the render-target factory
// (`FUN_005a6ce0`), whose `+0x24` field is confirmed as the raw RSX enum by
// its own `32`/`64` depth branch. Only one `F_W16Z16Y16X16` surface exists in
// the whole executable and it is neither the scene nor in the ladder.
//
// So **a value above 1.0 never reaches the original's gate**: the ROP clamps
// when the frame is written and again at the half-res downsample. The gate's
// `dot` weights being `(0.3, 0.59, 0.11) * 3` put its knee at luma ~1/3,
// which is an LDR bright pass and not the HDR one this module's header used
// to claim.
//
// HD's scene goes into the original's 8-bit target by default, which clamps on
// write; the opt-in float target (`SCENE_FORMAT`, `Rgba16Float`) and a scene of
// linear light (8 bits of which band in the darks) do not, so the hardware's
// clamp is applied here too, wherever the chain samples the scene. Measured on the Talon's Junction
// grid: clipped-white share 16.5 % -> 14.3 %, and the gate's peak argument
// falls from ~1.6e5 to 2.43.
fn surface(texel: vec4<f32>) -> vec4<f32> {
    return clamp(texel, vec4<f32>(0.0), vec4<f32>(1.0));
}

// 1.0, when the scene stores encoded values, on the three pipelines that read the
// scene target itself (the first downsample, the ladder's first level and the resolve).
override scene_encoded: f32 = 0.0;

// 1.0 on the resolve when it reads the 8-bit scene through its sRGB view: the
// texture unit has decoded every texel before it filtered, so a bilinear tap is
// already light, and the resolve takes one hardware tap.
override scene_srgb_view: f32 = 0.0;

// A tap of the scene target, in linear light.
fn scene_tap(texel: vec4<f32>) -> vec4<f32> {
    let c = surface(texel);
    return vec4<f32>(mix(c.rgb, srgb_decode(c.rgb), scene_encoded), c.a);
}

// 1.0 on the ladder's first level where a scene of linear light is encoded with the
// sRGB curve, which is what the frame it ends in decodes with (the Fury front end's
// backdrop); 0.0 for the 2.2 power its draws decode with.
override adapt_srgb: f32 = 0.0;

// The byte the original's 8-bit scene holds for a texel of ours: the stored value
// itself where the scene stores encoded values, else the encode of the linear one.
fn stored_byte(texel: vec3<f32>) -> vec3<f32> {
    let c = clamp(texel, vec3<f32>(0.0), vec3<f32>(1.0));
    let encoded = mix(pow(c, vec3<f32>(1.0 / 2.2)), srgb_encode(c), adapt_srgb);
    return floor(mix(encoded, c, scene_encoded) * 255.0 + 0.5) / 255.0;
}

// The texels of `source_tex` this run drew. The half goes up, as `level_viewport` rounds
// it; WGSL's own `round` goes to even.
fn drawn_texels(dims: vec2<f32>) -> vec2<f32> {
    return max(floor(dims * constants.uv_scale + 0.5), vec2<f32>(1.0));
}

// The luminance ladder (`hd_bloom/ladder.rs`): **one bilinear tap per texel**, into 8
// bits, averaging the bytes the scene stores, as RPCS3 runs the original's
// (`docs/rendering/hd-track-tone.md`, "The adaptation averages the stored bytes"). The
// tap sits at the destination texel's centre, so over an odd size it drops rows and
// columns, which the original's does too.
//
// The first level taps the scene target. The four texels are weighted here, not by the
// sampler, so a scene of linear light is encoded **before** it is averaged.
@fragment
fn fs_ladder_first(in: VertexOutput) -> @location(0) vec4<f32> {
    let dims = vec2<f32>(textureDimensions(source_tex));
    let drawn_size = drawn_texels(dims);
    // The rectangle's corner: a split view's need not start at the target's.
    let origin = floor(dims * constants.uv_offset + 0.5);
    let at = clamp(in.uv * drawn_size, vec2<f32>(0.5), drawn_size - 0.5) - 0.5 + origin;
    let low = floor(at);
    let weight = at - low;
    let high = min(low + 1.0, origin + drawn_size - 1.0);
    let first = vec2<i32>(low);
    let last = vec2<i32>(high);
    let a = stored_byte(textureLoad(source_tex, first, 0).rgb);
    let b = stored_byte(textureLoad(source_tex, vec2<i32>(last.x, first.y), 0).rgb);
    let c = stored_byte(textureLoad(source_tex, vec2<i32>(first.x, last.y), 0).rgb);
    let d = stored_byte(textureLoad(source_tex, last, 0).rgb);
    return vec4<f32>(mix(mix(a, b, weight.x), mix(c, d, weight.x), weight.y), 1.0);
}

// Every later level: the sampler's own tap of the level before.
@fragment
fn fs_ladder(in: VertexOutput) -> @location(0) vec4<f32> {
    let dims = vec2<f32>(textureDimensions(source_tex));
    let drawn_size = drawn_texels(dims);
    let at = clamp(in.uv * drawn_size, vec2<f32>(0.5), drawn_size - 0.5);
    return textureSample(source_tex, source_sampler, at / dims);
}

// The adaptation update FUN_003b4690 runs on the CPU after reading back the
// fully-downsampled frame:
//
//   adapted += <Bloom adaption rate> * (dot(mean, (0.3, 0.59, 0.11)) - adapted)
//
// the weights being the executable's own (plain luma - the gate's 3x set is
// the shader's alone). Run on the GPU here, into a 1x1 ping-pong, which
// spares the readback and keeps the arithmetic identical.
// 1.0 on the chain's first frame only: the ping-pong state starts at zero,
// and a single captured frame would otherwise show the never-adapted
// picture. See the module header of `hd_bloom.rs`.
override rate_override: f32 = 0.0;

@fragment
fn fs_adapt(in: VertexOutput) -> @location(0) vec4<f32> {
    // The CPU half of FUN_003b4690's readback: every texel the ladder left
    // (it stops when either side reaches 1), summed and divided by the count.
    // No decode anywhere between those bytes and the luma.
    let count = vec2<i32>(drawn_texels(vec2<f32>(textureDimensions(source_tex))));
    var rgb = vec3<f32>(0.0);
    for (var y = 0; y < count.y; y = y + 1) {
        for (var x = 0; x < count.x; x = x + 1) {
            rgb = rgb + textureLoad(source_tex, vec2<i32>(x, y), 0).rgb;
        }
    }
    let mean = rgb / f32(count.x * count.y);
    let previous = textureSample(state_tex, source_sampler, vec2<f32>(0.5, 0.5)).x;
    let luminance = dot(mean, vec3<f32>(0.3, 0.59, 0.11));
    let rate = max(constants.adaption_rate, rate_override);
    let lerped = previous + rate * (luminance - previous);
    let adapted = select(lerped, constants.pinned_luma, constants.pinned_luma >= 0.0);
    return vec4<f32>(adapted, 0.0, 0.0, 1.0);
}

// FunkLayerBloomBlurVertical_fp (0x92d880) / Horizontal (0x92dc80): nine taps,
// weights 1, 0.8, 0.5, 0.2, 0.1 mirrored, divided by exactly 4.2 - the
// microcode ends on a MUL by 0.238095 = 1/4.2. The tap spacing is the
// authored "Bloom vertical/horizontal size" over the buffer size, baked
// into `step`.
const BLUR_WEIGHTS = array<f32, 9>(0.1, 0.2, 0.5, 0.8, 1.0, 0.8, 0.5, 0.2, 0.1);

@fragment
fn fs_blur(in: VertexOutput) -> @location(0) vec4<f32> {
    var sum = vec3<f32>(0.0);
    for (var i = 0; i < 9; i = i + 1) {
        let offset = f32(i - 4) * constants.step;
        // The clamp has to constrain the *sampled* coordinate, not just the
        // tap's centre: `drawn(in.uv) + offset` (the previous form) added the
        // tap after `drawn()`'s own `min(..., uv_max)`, so a tap could still
        // land past the drawn sub-rectangle into another level's clear -
        // inert at native, where `uv_scale`/`uv_max` are `(1, 1)` and the
        // sampler's own edge clamp already absorbs the difference, but wrong
        // once dynamic resolution or FSR shrinks the drawn rectangle inside
        // its buffer (renderer.md, "Two defects filed and deliberately not
        // fixed"). Folding the offset into the same `min` `drawn()` uses
        // fixes that without changing anything at native.
        let coord = min(in.uv * constants.uv_scale + offset, constants.uv_max);
        sum = sum + textureSample(source_tex, source_sampler, coord).rgb * BLUR_WEIGHTS[i];
    }
    return vec4<f32>(sum / 4.2, 1.0);
}

// The resolve's tap of the scene, in linear light.
//
// With no `read_shift` it is the plain bilinear tap. With one it is the same
// bilinear filter taken by hand, texel by texel: the target holds an encoded
// value on a title whose scene stores encoded (`scene_encoded`), and the
// hardware filter would average those and decode after, where the original's
// units decode on fetch and filter light. Each texel is clamped and decoded
// first (`scene_tap`), then weighted, and the four stay inside the drawn
// rectangle.
fn resolve_scene_tap(uv: vec2<f32>) -> vec3<f32> {
    // Through the sRGB view the hardware filter averages light, which is what the
    // taps below compute by hand. `drawn_scene` keeps the tap's footprint inside the
    // drawn rectangle as the clamped texels below do.
    if scene_srgb_view == 1.0
        || (constants.read_shift.x == 0.0 && constants.read_shift.y == 0.0) {
        return scene_tap(textureSample(source_tex, source_sampler, drawn_scene(uv))).rgb;
    }
    let size = vec2<f32>(textureDimensions(source_tex));
    let at = drawn_scene(uv) * size - 0.5;
    let first = floor(at);
    let weight = at - first;
    // The drawn rectangle's last texel. A whole picture's clamp is the target's far edge
    // itself (`sub_rectangle_at`), one texel past the last, and a load from there reads
    // nothing: the bottom row and the right column came out at half their light.
    let last = min(floor(constants.scene_max * size), size - 1.0);
    let low = vec2<i32>(max(first, vec2<f32>(0.0)));
    let high = vec2<i32>(min(first + 1.0, last));
    let a = scene_tap(textureLoad(source_tex, vec2<i32>(low.x, low.y), 0)).rgb;
    let b = scene_tap(textureLoad(source_tex, vec2<i32>(high.x, low.y), 0)).rgb;
    let c = scene_tap(textureLoad(source_tex, vec2<i32>(low.x, high.y), 0)).rgb;
    let d = scene_tap(textureLoad(source_tex, vec2<i32>(high.x, high.y), 0)).rgb;
    return mix(mix(a, b, weight.x), mix(c, d, weight.x), weight.y);
}

// The read resolve, `downsamplescaleaddfeedback_fp` (0x92a500) plus the PPU
// arithmetic that fills its `scale` parameter (FUN_003e3268/FUN_003df7c0,
// all four parameter names settled by crc32 preimage):
//
//   scale    = <Tone maximum brightness>
//            - min(adapted * <Tone adaption boost>, <Tone darkening clamp>)
//   feedback = lerp(scene, 2 * feedbackBuffer, feedbackBuffer.a * scaleFeedback)
//   out      = saturate(feedback * scale + bloom * scaleAdd + tint)
//
// with `scaleAdd` fed 1.0 (the constant at 0x8b7cec) and the bloom added
// AFTER the exposure scale - the microcode's own operand order.
//
// `scaleFeedback` is `Bloom feedback` plus a runtime float that read 0.0 live.
// No circuit authors the key, so it is 0.0 and the lerp is the scene, except in
// a Zone race, where the engine writes -0.4 every frame: `1.4 * scene - 0.8 *
// feedbackBuffer`, which on a flat surface is `0.6 * scene` and across an edge
// an unsharp mask. The feedback buffer is the quarter-res scene (its alpha
// reads 255 everywhere live, so the weight is `scaleFeedback` alone). It is
// the buffer the zoom ring's history draw blends into, at weight zero outside
// a boost or damage pulse; this reads the frame's own quarter-res scene, so a
// pulse in a Zone race is not in it
// (docs/ghidra/functions/ps3-hdfury-eu/zone-frame.md, "The feedback term").
// The persistent `fullscreenTintColour` (an event tint this renderer does not
// model) is left out.
//
// The encode at the end is the ROP's sRGB encode on write (`SET_SHADER_PACKER`
// is 1 on the scene and ladder draws), the same piecewise curve `scene_tap`
// decodes with, so a scene value no bloom reaches resolves to itself; it is
// not an exposure stage. The original's resolve itself ends on the ADD_SAT.
@fragment
fn fs_encode(in: VertexOutput) -> @location(0) vec4<f32> {
    let uv = in.uv + constants.read_shift;
    let scene = resolve_scene_tap(uv);
    let bloom = textureSample(bloom_tex, source_sampler, drawn(uv)).rgb;
    let adapted = textureSample(state_tex, source_sampler, vec2<f32>(0.5, 0.5)).x;
    let scale = constants.tone_maximum_brightness
        - min(
            adapted * constants.tone_adaption_boost,
            constants.tone_darkening_clamp,
        );
    var mixed = scene;
    if constants.feedback != 0.0 {
        let history = surface(textureSample(feedback_tex, source_sampler, drawn(uv))).rgb;
        mixed = mix(scene, 2.0 * history, constants.feedback);
    }
    let resolved = clamp(mixed * scale + bloom, vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(srgb_encode(resolved), 1.0);
}

