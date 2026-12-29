// `enhanced` water's waterfalls: the disc's own sheets drawn in the race pass, at the place
// their authored draws have in the blended list. The water is a height field that leaves the
// lip smooth, speeds up and breaks apart as it drops, and is lit like the enhanced sea: a
// normal from the height's slopes, a sun, a sky that grazes it, a glint. `fs_water` lays it,
// `fs_detail` moves light about inside a sheet the circuit drew itself, `fs_apron` draws the
// foam and mist at the foot. Every number is chosen, not measured. This project's own look.

import oag_shaders::target::{linear_out, gamma_to_target, target_out};

struct Params {
    view_projection: mat4x4<f32>,
    // The eye, and the race's clock in seconds.
    eye: vec4<f32>,
    // The circuit's fog colour, and whether it is on.
    fog: vec4<f32>,
    // Its near and far.
    ramp: vec4<f32>,
};

struct Rocks {
    // In the fall's plane: across, drop below the lip, half width, half height. Zero is none.
    at: array<vec4<f32>, 4>,
};

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var height_tex: texture_2d<f32>;
@group(0) @binding(2) var height_sampler: sampler;
@group(1) @binding(0) var fall_tex: texture_2d<f32>;
@group(1) @binding(1) var fall_sampler: sampler;
@group(1) @binding(2) var<uniform> rocks: Rocks;

struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) colour: vec4<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) flow: vec2<f32>,
    @location(4) span: vec2<f32>,
    @location(5) @interpolate(flat) kind: f32,
    @location(6) @interpolate(flat) mean: f32,
    @location(7) @interpolate(flat) style: f32,
    @location(8) normal: vec3<f32>,
    @location(9) frame: vec3<f32>,
    @location(10) @interpolate(flat) axis: vec2<f32>,
    @location(11) @interpolate(flat) layer: f32,
    @location(12) edges: vec2<f32>,
};

const MIST: f32 = 5.0;
// How far the second copy of a sheet stands nearer the eye, in world units.
const LAYER_GAP: f32 = 2.2;
// The mist's rise, in world units, and its cycles a second.
const MIST_RISE: f32 = 7.0;
const MIST_RATE: f32 = 0.35;

@vertex
fn vs_main(
    @location(0) position: vec3<f32>,
    @location(1) colour: vec4<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) flow: vec2<f32>,
    @location(4) span: vec2<f32>,
    @location(5) kind: f32,
    @location(6) mean: f32,
    @location(7) style: f32,
    @location(8) normal: vec3<f32>,
    @location(9) frame: vec3<f32>,
    @location(10) axis: vec2<f32>,
    @location(11) edges: vec2<f32>,
    @builtin(instance_index) instance: u32,
) -> VertexOutput {
    var out: VertexOutput;
    var at = position;
    var life = span;
    let to_eye = params.eye.xyz - position;
    if abs(kind - MIST) < 0.5 {
        // A puff swells as it rises, faces the eye, and starts again at the foot.
        let age = fract(params.eye.w * MIST_RATE + span.y);
        let right = normalize(vec3<f32>(to_eye.z, 0.0, -to_eye.x) + vec3<f32>(1e-4, 0.0, 0.0));
        let size = span.x * (0.55 + 0.75 * age);
        // The heap's puffs boil low and fast where the water lands; the mist drifts wide.
        let heap = style > 0.5;
        let lift = select(MIST_RISE * age, MIST_RISE * 1.3 * sin(age * 3.14159), heap);
        let shape = select(vec2<f32>(1.5, 0.45), vec2<f32>(1.0, 1.0), heap);
        at = position + vec3<f32>(0.0, lift + size * 0.25, 0.0)
            + (right * uv.x * shape.x + vec3<f32>(0.0, uv.y * shape.y, 0.0)) * size;
        life = vec2<f32>(age, span.y);
    } else if instance > 0u {
        let n = normal * select(-1.0, 1.0, dot(normal, to_eye) >= 0.0);
        at = position + n * LAYER_GAP;
    }
    out.clip = params.view_projection * vec4<f32>(at, 1.0);
    out.world = at;
    out.colour = colour;
    out.uv = uv;
    out.flow = flow;
    out.span = life;
    out.kind = kind;
    out.mean = mean;
    out.style = style;
    out.normal = normal;
    out.frame = frame;
    out.axis = axis;
    out.edges = edges;
    out.layer = f32(instance);
    return out;
}

fn clear_factor(world: vec3<f32>) -> f32 {
    if params.fog.a < 0.5 {
        return 1.0;
    }
    let span = max(params.ramp.y - params.ramp.x, 1e-6);
    return clamp((params.ramp.y - length(world - params.eye.xyz)) / span, 0.0, 1.0);
}

fn fogged(water: vec4<f32>, world: vec3<f32>) -> vec4<f32> {
    return vec4<f32>(mix(params.fog.rgb * water.a, water.rgb, clear_factor(world)), water.a);
}

fn over(top: vec4<f32>, under: vec4<f32>) -> vec4<f32> {
    return top + under * (1.0 - top.a);
}

// A premultiplied colour as the scene target stores it.
fn stored(c: vec4<f32>) -> vec4<f32> {
    let by = select(1.0, c.a, c.a > 0.0);
    let rgb = target_out(gamma_to_target(c.rgb / by, linear_out));
    return vec4<f32>(rgb * by, c.a);
}

fn premultiplied(rgb: vec3<f32>, a: f32) -> vec4<f32> {
    return vec4<f32>(rgb * a, a);
}

// The enhanced sea's sun (`mesh-render/shaders/water.wesl`).
const SUN: vec3<f32> = vec3<f32>(0.404, 0.808, 0.505);
const SKY: vec3<f32> = vec3<f32>(0.66, 0.75, 0.86);
const FOAM: vec3<f32> = vec3<f32>(0.88, 0.92, 0.95);

// Cells a side of the height texture (`falls/noise.rs`).
const CELLS: f32 = 16.0;

// Height, and its slope per world unit across and down, of one octave of water whose features
// are `size` world units. `at` is world units across and along the fall's own clock.
@diagnostic(off, derivative_uniformity)
fn octave(at: vec2<f32>, size: vec2<f32>, shift: vec2<f32>) -> vec3<f32> {
    let t = textureSample(height_tex, height_sampler, at / (size * CELLS) + shift);
    return vec3<f32>(t.r, (t.gb * 2.0 - 1.0) / size);
}

// How long the water has been falling at `drop` under a lip `height` high, as a distance at
// the authored speed: it leaves the lip at a third of that speed and reaches near twice it, so
// whatever is scrolled along this stretches and speeds up as it drops.
fn fallen(drop: f32, height: f32) -> f32 {
    let h = max(height, 1.0);
    return h / 1.6 * log(1.0 + 4.6 * clamp(drop / h, -0.05, 1.2));
}

struct Water {
    height: f32,
    // The slopes across and down, in height per world unit.
    slope: vec2<f32>,
    // The broad clumps alone, for edges and gaps.
    broad: f32,
};

fn water_at(across: f32, drop: f32, height: f32, speed: f32, scale: f32, layer: f32) -> Water {
    let along = fallen(drop, height);
    let time = params.eye.w * speed;
    // The ropes waver as they fall.
    let sway = (textureSample(height_tex, height_sampler, vec2<f32>(across / 180.0, (along - time) / 420.0)).r - 0.5) * 7.0;
    let a = across + sway + layer * 17.0;
    let ropes = octave(vec2<f32>(a, along - time), vec2<f32>(4.5, 34.0) * scale, vec2<f32>(0.0));
    let fine = octave(vec2<f32>(a, along - time * 1.3), vec2<f32>(1.7, 13.0) * scale, vec2<f32>(0.37, 0.61));
    let broad = octave(vec2<f32>(a, along - time * 0.85), vec2<f32>(13.0, 24.0) * scale, vec2<f32>(0.71, 0.23));
    var out: Water;
    out.height = ropes.x * 0.45 + fine.x * 0.27 + broad.x * 0.28;
    // Averaged texels lose their spread, so the height is stretched back about its middle.
    out.height = clamp((out.height - 0.5) * 2.7 + 0.5, 0.0, 1.0);
    out.slope = ropes.yz * 0.45 + fine.yz * 0.27 + broad.yz * 0.28;
    out.broad = clamp((broad.x - 0.5) * 2.2 + 0.5, 0.0, 1.0);
    return out;
}

// Long bands of thicker and thinner water, a few units wide: what still tells strands apart
// where distance has filtered the finer pattern flat.
fn bands(across: f32, drop: f32, height: f32, speed: f32) -> f32 {
    let along = fallen(drop, height) - params.eye.w * speed;
    let t = textureSample(height_tex, height_sampler, vec2<f32>(across / 110.0, along / 900.0)).r;
    return clamp((t - 0.5) * 2.6, -0.5, 0.5);
}

// How much of the distance contrast applies at `world`.
fn far_off(world: vec3<f32>) -> f32 {
    return smoothstep(70.0, 260.0, length(params.eye.xyz - world));
}

// The water's colour as lit: `body` is the fall's own colour here, `white` how far it has
// turned to foam.
fn lit(body: vec3<f32>, white: f32, n: vec3<f32>, to_eye: vec3<f32>, thin: f32) -> vec3<f32> {
    let ndl = dot(n, SUN);
    let facing = clamp(dot(n, to_eye), 0.0, 1.0);
    let lean = 1.0 - facing;
    let fresnel = 0.04 + 0.6 * lean * lean * lean;
    // Foam scatters light round it, so it never goes as dark as clear water.
    let wrap = clamp(ndl * 0.5 + 0.5, 0.0, 1.0);
    let diffuse = mix(0.62 + 0.55 * clamp(ndl, 0.0, 1.0), 0.6 + 0.45 * wrap, white);
    var colour = body * diffuse;
    let half_vector = normalize(to_eye + SUN);
    let glint = pow(clamp(dot(n, half_vector), 0.0, 1.0), 70.0) * (1.0 - 0.7 * white);
    let back = pow(clamp(dot(-to_eye, SUN), 0.0, 1.0), 3.0) * thin;
    let sky = select(SKY, mix(SKY, params.fog.rgb, 0.6), params.fog.a > 0.5);
    colour = mix(colour, sky, fresnel * (1.0 - 0.6 * white));
    return colour + vec3<f32>(glint * 0.85) + body * back * 0.6;
}

// `pow` is undefined for a negative base, which either side of a rock is.
fn sq(x: f32) -> f32 {
    return x * x;
}

@fragment
fn fs_water(in: VertexOutput) -> @location(0) vec4<f32> {
    let drop = in.span.x;
    let height = max(in.span.x + in.span.y, 1.0);
    // How far the water has come apart: by the distance fallen, however tall the fall.
    let share = clamp(drop / min(height, 110.0), 0.0, 1.0);
    let wall = clamp(in.style, 0.0, 1.0);
    let laid = in.style < -0.5;
    var across = in.frame.x;
    let half_width = in.frame.y;

    // The rocks standing through a wall: the water parts round them, piles white where it
    // strikes, and runs thin and calm in their shadow.
    var strike = 0.0;
    var shadow = 0.0;
    for (var i = 0; i < 4; i += 1) {
        let rock = rocks.at[i];
        if rock.z <= 0.0 {
            continue;
        }
        let off = across - rock.x;
        let top = rock.y - rock.w;
        let beside = exp(-sq(off / (rock.z * 1.5)));
        // Parted: the pattern is pushed outwards around the rock.
        across += clamp(off / (rock.z * 0.9), -1.0, 1.0) * rock.z * 0.55 * exp(-sq(off / (rock.z * 1.6))) * smoothstep(-18.0, 0.0, drop - top);
        strike = max(strike, exp(-sq((drop - top + 2.0) / 9.0) - sq(off / (rock.z * 1.6))));
        // White water runs down the rock's two flanks.
        let flank = exp(-sq((abs(off) - rock.z * 1.35) / (2.0 + rock.z * 0.25)));
        strike = max(strike, flank * smoothstep(-4.0, 4.0, drop - top) * (1.0 - smoothstep(0.0, 34.0, drop - rock.y)) * 0.85);
        shadow = max(shadow, beside * smoothstep(0.0, 6.0, drop - rock.y) * (1.0 - smoothstep(0.0, 42.0, drop - rock.y - rock.w)));
    }

    let w = water_at(across, drop, height, in.frame.z, 1.0 - 0.28 * wall, in.layer);
    let geometric = normalize(in.normal);
    let to_eye = normalize(params.eye.xyz - in.world);
    let front = geometric * select(-1.0, 1.0, dot(geometric, to_eye) >= 0.0);
    let right = normalize(vec3<f32>(in.axis.x, 0.0, in.axis.y));
    var down = cross(front, right);
    down = down * select(1.0, -1.0, down.y > 0.0);
    // A plume is round: its normal rolls over from one edge to the other.
    let side = clamp(across / half_width, -1.0, 1.0);
    let roll = side * 0.85 * (1.0 - wall);
    // A wall's pieces face as one, or the light shows where they meet.
    var level = vec3<f32>(-right.z, 0.0, right.x);
    level *= select(-1.0, 1.0, dot(level, to_eye) >= 0.0);
    let joined = normalize(level * length(front.xz) + vec3<f32>(0.0, front.y, 0.0));
    let facing = normalize(mix(front, joined, wall));
    let base = normalize(facing * sqrt(max(1.0 - roll * roll, 0.05)) + right * roll);
    // The lip is smooth glass; the slopes grow as the water breaks.
    let rough = mix(1.2, 5.0, smoothstep(0.02, 0.35, share));
    let n = normalize(base - (right * w.slope.x + down * w.slope.y) * rough);

    // The disc's own picture gives the fall its colour and where it is thin.
    let authored = textureSample(fall_tex, fall_sampler, in.uv + in.flow * params.eye.w);
    let average = textureSampleLevel(fall_tex, fall_sampler, in.uv, 16.0);
    // The picture's own light and dark, carried as a mood over the water.
    let mood = clamp(dot(authored.rgb, vec3<f32>(0.3, 0.59, 0.11)) / max(in.mean, 0.02), 0.7, 1.35);
    let tone = clamp(average.rgb * in.colour.rgb * 1.35 * mood, vec3<f32>(0.08), vec3<f32>(1.0));
    let deep = tone * vec3<f32>(0.55, 0.73, 0.90);
    let pale = mix(tone, FOAM, 0.75);
    // Fine threads drawn from the disc's picture, wavering with the water and falling along
    // the same clock, so a wall keeps the grain its texture authored.
    let along = fallen(drop, height);
    let thread = textureSample(fall_tex, fall_sampler, vec2<f32>(
        across / 30.0 + (w.broad - 0.5) * 0.12,
        (along - params.eye.w * in.frame.z * 1.15) / 75.0,
    ));
    let fibre = clamp((dot(thread.rgb, vec3<f32>(0.3, 0.59, 0.11)) / max(in.mean, 0.02) - 1.0) * 2.4, -1.0, 1.0) * thread.a;
    let aerated = smoothstep(0.02, 0.32, share);
    var white = smoothstep(0.3 - 0.08 * wall, 0.78 - 0.14 * wall, w.height + (share - 0.5) * 0.3) * aerated;
    white = clamp(white + fibre * 0.45 * aerated, 0.0, 1.0);
    white = max(white * (1.0 - 0.75 * shadow), strike * smoothstep(0.1, 0.55, w.height + 0.15));
    // The lip: a bright thread where the water rolls over.
    let lip = (1.0 - smoothstep(0.0, 3.5, drop));
    let body = mix(mix(deep, tone, aerated * 0.5 + w.height * 0.5), pale, white);

    // Ragged outline: the edge eats inwards, more the further the water has come.
    let ragged = abs(side) + (0.55 - w.broad) * mix(0.45, 1.2, share) + (0.5 - w.height) * 0.35;
    // Toward either side of a plume the water thins into separate threads that fray and fall
    // away. A wall keeps its sides: the circuit's rock stands along them, and a fade there
    // only draws bands beside it.
    let inset = max(min(in.edges.x, in.edges.y), 0.0);
    let run = fallen(drop, height) - params.eye.w * in.frame.z;
    let thread_at = textureSample(height_tex, height_sampler, vec2<f32>(in.frame.x / 34.0, run / 900.0)).r;
    let nick = textureSample(height_tex, height_sampler, vec2<f32>(in.frame.x / 11.0 + 0.37, run / 520.0)).r;
    let frayed = smoothstep(-0.45, 0.45,
        inset / max(half_width * 0.3, 0.5) - 0.18 - (0.5 - thread_at) * 2.4 - (0.5 - nick) * 1.1);
    let edge = mix((1.0 - smoothstep(0.62, 1.02, ragged)) * mix(0.6, 1.0, frayed), 1.0, wall);
    // Gaps open and the sheet breaks into clumps on the way down.
    let cut = mix(-0.35, mix(0.46, 0.34, wall), share * share);
    let held = smoothstep(cut - 0.16, cut + 0.2, w.height * 0.6 + w.broad * 0.4);
    let glass = mix(0.55 + 0.15 * wall, 0.92, max(aerated * (0.6 + 0.2 * wall), white));
    let presence = in.colour.a * clamp(authored.a * 2.2, 0.0, 1.0);
    var alpha = clamp((glass * held + strike * 0.7) * edge, 0.0, 1.0) * presence;
    alpha *= 1.0 - 0.45 * shadow * (1.0 - w.broad);

    var colour = lit(body, white, n, to_eye, 1.0 - alpha) * (1.0 + 0.13 * fibre);
    colour = mix(colour, FOAM, lip * 0.5 * presence);

    // Where the water strikes a rock it bursts white; below the rock it runs thin and dim.
    let burst = strike * smoothstep(0.15, 0.75, w.height * 0.5 + w.broad * 0.5 + 0.15);
    colour = mix(colour, FOAM * 1.04, burst);
    colour *= 1.0 - 0.28 * shadow * (1.0 - burst);
    alpha = max(alpha, burst * 0.95 * presence);

    // The heap where it lands, torn by noise that falls with the water.
    let boil = textureSample(height_tex, height_sampler,
        vec2<f32>(across / 190.0, in.span.y / 130.0 + params.eye.w * 0.26)).r;
    let spray = textureSample(height_tex, height_sampler,
        vec2<f32>(across / 85.0 + params.eye.w * 0.08, in.span.y / 60.0 + params.eye.w * 0.55)).r;
    let reach = max(in.span.y, 0.0) / 36.0 + (1.0 - boil - spray) * 0.9 + 0.1;
    let heap = (1.0 - smoothstep(0.0, 0.9, reach)) * (1.0 - smoothstep(0.75, 1.15, abs(side) + 0.5 - boil))
        * clamp(presence * 1.6, 0.55, 1.0) * clamp(in.colour.a * 3.0, 0.0, 1.0);
    colour = mix(colour, FOAM, heap * 0.85);
    alpha = max(alpha, heap * 0.8);

    let band = bands(across, drop, height, in.frame.z) * far_off(in.world);
    colour *= 1.0 + 0.55 * band;
    alpha = clamp(alpha * (1.0 + 0.45 * band), 0.0, 1.0);

    if in.layer > 0.5 {
        // The nearer copy holds only what has broken free: clumps and drops, lit white.
        let drops = smoothstep(0.66, 0.9, w.height * 0.55 + w.broad * 0.45) * smoothstep(0.12, 0.6, share);
        alpha = drops * edge * presence * 0.8;
        colour = lit(pale, 1.0, n, to_eye, 0.5);
    } else if laid {
        // The circuit drew the sheet itself: the water's strands and glints go over it.
        alpha = smoothstep(0.52, 0.86, w.height) * edge * presence * mix(0.25, 0.75, aerated);
    }
    if in.kind > 3.5 {
        // An additive layer stays one: its alpha adds nothing to what hides the scene.
        let light = colour * alpha * 0.75;
        return stored(vec4<f32>(light * clear_factor(in.world), 0.0));
    }
    return stored(fogged(premultiplied(colour, alpha), in.world));
}

// Light moved about inside a sheet the circuit drew: the scene is multiplied by about one,
// darker in the hollows between the strands and brighter on them.
@fragment
fn fs_detail(in: VertexOutput) -> @location(0) vec4<f32> {
    let height = max(in.span.x + in.span.y, 1.0);
    let w = water_at(in.frame.x, in.span.x, height, in.frame.z, 1.0, in.layer);
    let authored = textureSample(fall_tex, fall_sampler, in.uv + in.flow * params.eye.w);
    let side = clamp(abs(in.frame.x) / in.frame.y, 0.0, 1.0);
    let cover = in.colour.a * (1.0 - smoothstep(0.6, 1.0, side)) * clamp(authored.a * 1.6, 0.0, 1.0)
        * smoothstep(0.0, 1.0, in.span.y) * clear_factor(in.world);
    let band = bands(in.frame.x, in.span.x, height, in.frame.z) * far_off(in.world);
    let factor = 1.0 + ((w.height - 0.5) * 1.1 + band * 0.7) * cover;
    let tint = mix(vec3<f32>(1.0), vec3<f32>(0.82, 0.95, 1.12), clamp((0.5 - w.height) * 2.0, 0.0, 1.0) * cover);
    return vec4<f32>(factor * tint * 0.5, 1.0);
}

// The foam at a fall's foot: the fan spreading over the water (kind 2), the low ring standing
// on it (kind 3) and the mist rising off both (kind 5).
// `in.kind` is flat over a primitive, so the reads behind it still see whole quads; Tint
// cannot tell that of a varying.
@diagnostic(off, derivative_uniformity)
@fragment
fn fs_apron(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = params.eye.w;
    let to_eye = normalize(params.eye.xyz - in.world);
    let sun = 0.82 + 0.18 * clamp(dot(to_eye, SUN), 0.0, 1.0);
    if abs(in.kind - MIST) < 0.5 {
        let age = in.span.x;
        let r = length(in.uv);
        let at = in.uv * 0.45 + vec2<f32>(in.span.y * 7.0, in.span.y * 3.0 + t * 0.35);
        let a = textureSample(height_tex, height_sampler, at * 0.22).r;
        let b = textureSample(height_tex, height_sampler, at * 0.71 + vec2<f32>(0.0, t * 0.13)).r;
        let body = (1.0 - smoothstep(0.05, 1.0, r + (0.5 - a) * 0.8));
        let grain = clamp(0.75 + (a - 0.5) * 0.9 + (b - 0.5) * 0.5, 0.0, 1.0);
        let life = smoothstep(0.0, 0.18, age) * (1.0 - smoothstep(0.45, 1.0, age));
        let thick = select(0.75, 2.4, in.style > 0.5);
        let alpha = clamp(body * grain * life * thick, 0.0, select(0.6, 0.9, in.style > 0.5));
        if in.style > 0.5 {
            // The heap is torn by finer noise and shaded, lit on its crowns and blue-grey in
            // its hollows, so it boils and does not stand as one white mass.
            let fine = textureSample(height_tex, height_sampler, at * 0.55 + vec2<f32>(t * 0.09, t * 0.21)).r;
            let clumps = clamp((fine - 0.5) * 1.8 + (b - 0.5) * 0.7 + 0.5, 0.0, 1.0);
            let torn = alpha * body * mix(0.35, 1.0, smoothstep(0.0, 1.0, clumps));
            let crown = clamp(clumps * 0.75 + in.uv.y * 0.35 + 0.15, 0.0, 1.0);
            let foam = mix(vec3<f32>(0.62, 0.71, 0.80), FOAM, crown) * sun;
            return stored(fogged(premultiplied(foam, torn), in.world));
        }
        return stored(fogged(premultiplied(FOAM * sun, alpha), in.world));
    }
    let standing = in.kind > 2.5;
    // The fan churns in world coordinates, so it has no seam and no swirl at its middle; the
    // ring runs round its own angle, falling.
    let flat_at = in.world.xz / 190.0;
    let ring_at = vec2<f32>(in.span.y * 1.0, in.span.x * 0.12);
    let at = select(flat_at, ring_at, standing);
    let a = textureSample(height_tex, height_sampler, at + vec2<f32>(0.02 * t, 0.07 * t)).r;
    let b = textureSample(height_tex, height_sampler, at * 2.6 + vec2<f32>(0.31 - 0.05 * t, 0.81 + 0.11 * t)).r;
    let churn = (a - 0.5) * 2.0 + (b - 0.5) * 1.6;
    var alpha: f32;
    var shade = FOAM * sun;
    if standing {
        let body = 1.0 - in.span.x;
        alpha = smoothstep(0.55, 1.25, body + churn) * smoothstep(0.0, 0.6, body) * 0.6;
    } else {
        let body = 1.0 - smoothstep(0.1, 1.0, in.span.x);
        alpha = smoothstep(0.3, 1.05, body * 0.95 + churn * 0.8) * body * 0.95;
        // Rings running out over the water, lit on one face and dark on the other.
        let phase = in.span.x * 26.0 - t * 4.2 + churn * 1.6;
        let ring = sin(phase + churn * 1.2) * smoothstep(0.08, 0.3, in.span.x) * (1.0 - smoothstep(0.55, 1.0, in.span.x))
            * smoothstep(-0.7, 0.5, churn);
        let lift = vec4<f32>(FOAM * max(ring, 0.0) * 0.22, max(ring, 0.0) * 0.22);
        let sink = vec4<f32>(vec3<f32>(0.0), max(-ring, 0.0) * 0.14);
        let water = over(premultiplied(shade, alpha), over(lift, sink));
        return stored(fogged(water, in.world));
    }
    return stored(fogged(premultiplied(shade, alpha), in.world));
}

// The falls that run into no water (`oag_mesh::mesh::vex_falls::live`): a fine sheet of our
// own that bulges, waves at its sides and tears as it falls, with drops and mist leaving it.
// `kind` 6 is the sheet, 7 a thrown drop, 8 a puff.

const DROP: f32 = 7.0;
const PUFF: f32 = 8.0;
const TUBE: f32 = 9.0;
// Brings a jet's colour (picture times vertex shade) to what the authored ribbon shows.
const JET_GAIN: f32 = 1.1;
// The fall of a thrown drop and of the sheet's water, in world units a second squared.
const GRAVITY: f32 = 34.0;
// How fast the sheet's water leaves the lip, in world units a second.
const LIP_SPEED: f32 = 12.0;

// Seconds the water has been falling at `drop` under the lip. Anything scrolled along this
// stretches and speeds up as free fall does.
fn falling(drop: f32) -> f32 {
    return (sqrt(LIP_SPEED * LIP_SPEED + 2.0 * GRAVITY * max(drop, 0.0)) - LIP_SPEED) / GRAVITY;
}

fn level_noise(at: vec2<f32>) -> f32 {
    // The averaged noise sits close about its middle; stretched back to about -1..1.
    return clamp((textureSampleLevel(height_tex, height_sampler, at, 0.0).r - 0.5) * 3.2, -1.0, 1.0);
}

@vertex
fn vs_live(
    @location(0) position: vec3<f32>,
    @location(1) colour: vec4<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) flow: vec2<f32>,
    @location(4) span: vec2<f32>,
    @location(5) kind: f32,
    @location(6) mean: f32,
    @location(7) style: f32,
    @location(8) normal: vec3<f32>,
    @location(9) frame: vec3<f32>,
    @location(10) axis: vec2<f32>,
    @location(11) edges: vec2<f32>,
) -> VertexOutput {
    var out: VertexOutput;
    let t = params.eye.w;
    let right = normalize(vec3<f32>(axis.x, 0.0, axis.y));
    var front = vec3<f32>(-right.z, 0.0, right.x);
    front *= select(-1.0, 1.0, dot(front, params.eye.xyz - position) >= 0.0);
    var at = position;
    var life = span;
    var corner = uv;
    var face = normal;
    if kind > TUBE - 0.5 {
        // A jet: it keeps the way it left the mouth and only spreads a little, wider with
        // the fall. Nothing here moves sideways.
        let share = clamp(span.x / max(span.x + span.y, 1.0), 0.0, 1.0);
        at += normal * frame.y * 0.24 * share * share;
    } else if kind < DROP - 0.5 {
        let drop = span.x;
        let height = max(span.x + span.y, 1.0);
        let share = clamp(drop / height, 0.0, 1.0);
        let u = falling(drop) - t;
        let loose = smoothstep(0.02, 0.45, share);
        // Lumps of thicker water running down, standing out from the sheet.
        let big = level_noise(vec2<f32>(frame.x / 150.0, u / 9.0));
        let small = level_noise(vec2<f32>(frame.x / 55.0 + 0.3, u / 3.5));
        // Flat against a rock, so it stands out of the water.
        var held = 0.0;
        for (var i = 0; i < 4; i += 1) {
            let rock = rocks.at[i];
            if rock.z > 0.0 {
                let off = vec2<f32>(frame.x - rock.x, drop - rock.y) / (rock.zw * 1.8 + 5.0);
                held = max(held, 1.0 - smoothstep(0.6, 1.3, length(off)));
            }
        }
        let bulge = 0.6 + loose * 1.8 + (big * 2.4 + small * 0.6) * (0.2 + loose);
        at += front * mix(bulge, 0.35, held);
        // The sides fray outwards a little as they fall.
        let inset = max(min(edges.x, edges.y), 0.0);
        let near = 1.0 - smoothstep(0.0, 10.0, inset);
        let outward = select(1.0, -1.0, edges.x < edges.y);
        let swing = level_noise(vec2<f32>(outward * 0.37 + 0.11, u / 2.5));
        at += right * outward * near * (swing * 0.35 + 0.3) * (0.25 + loose);
    } else {
        let seconds = max(frame.y, 0.1);
        let age = fract(t / seconds + span.y);
        let lived = age * seconds;
        let puff = kind > PUFF - 0.5;
        let gravity = select(GRAVITY, GRAVITY * 0.12, puff);
        // What a rock throws swells and dies, each side in its own time.
        var surge = 1.0;
        if mean > 0.5 {
            let swell = level_noise(vec2<f32>(t * 0.11 + mean * 0.31, mean * 0.17));
            surge = mix(0.55, 1.0, smoothstep(-0.45, 0.65, swell));
        }
        let speeds = normal * (0.55 + 0.65 * surge);
        let v = right * speeds.x + front * speeds.z;
        at = position + front * frame.z + v * lived
            + vec3<f32>(0.0, speeds.y * lived - 0.5 * gravity * lived * lived, 0.0);
        let to_eye = normalize(params.eye.xyz - at);
        let side = normalize(vec3<f32>(to_eye.z, 0.0, -to_eye.x) + vec3<f32>(1e-4, 0.0, 0.0));
        let up = normalize(cross(to_eye, side));
        if puff {
            let size = span.x * (0.5 + 1.1 * age) * surge;
            at += (side * uv.x + up * uv.y) * size;
        } else {
            // A drop is drawn out along the way it is moving.
            let moving = v + vec3<f32>(0.0, speeds.y - gravity * lived, 0.0);
            var long = moving - to_eye * dot(moving, to_eye);
            long = long / max(length(long), 1e-3);
            let wide = normalize(cross(to_eye, long));
            let grain = fract(span.y * 5.7);
            let drawn = 1.0 + length(moving) * 0.1 * fract(span.y * 11.3);
            at += (wide * uv.x + long * uv.y * drawn)
                * span.x * (0.4 + 2.2 * grain * grain * grain) * min(surge * 1.6, 1.0);
        }
        life = vec2<f32>(age, span.y);
    }
    out.clip = params.view_projection * vec4<f32>(at, 1.0);
    out.world = at;
    out.colour = colour;
    out.uv = corner;
    out.flow = flow;
    out.span = life;
    out.kind = kind;
    out.mean = mean;
    out.style = style;
    out.normal = face;
    out.frame = frame;
    out.axis = axis;
    out.edges = edges;
    out.layer = 0.0;
    return out;
}

// A pipe's jet: a solid body of water to about two fifths of the drop, which tears into short
// ragged clumps and then into grainy spray that thins toward the foot.
@diagnostic(off, derivative_uniformity)
fn jet(in: VertexOutput, to_eye: vec3<f32>) -> vec4<f32> {
    let drop = in.span.x;
    let share = clamp(drop / max(in.span.x + in.span.y, 1.0), 0.0, 1.0);
    let u = falling(drop) - params.eye.w;
    // Strands of uneven width: the shift depends on the place round the jet alone, so they
    // stay straight.
    let uneven = textureSample(height_tex, height_sampler, vec2<f32>(in.frame.x / 17.0, 0.29)).r;
    let a = in.frame.x + (uneven - 0.5) * 3.0;
    let broad = octave(vec2<f32>(a, u), vec2<f32>(3.1, 0.8), vec2<f32>(0.13, 0.0)).x;
    let fine = octave(vec2<f32>(a, u - params.eye.w * 0.2), vec2<f32>(1.15, 0.3), vec2<f32>(0.61, 0.37)).x;
    let grain = textureSample(height_tex, height_sampler, vec2<f32>(a / 7.0 + 0.31, u * 1.7)).r;
    let water = clamp(0.5 + (broad - 0.5) * 1.1 + (fine - 0.5) * 0.9 + (grain - 0.5) * 0.7, 0.0, 1.0);

    let average = textureSampleLevel(fall_tex, fall_sampler, vec2<f32>(0.5), 16.0);
    let tone = average.rgb * in.colour.rgb * JET_GAIN;
    let n = normalize(in.normal);
    let front_side = dot(n, to_eye) > 0.0;
    let facing = abs(dot(n, to_eye));
    let ndl = clamp(dot(n, SUN) * 0.5 + 0.5, 0.0, 1.0);
    // The ribbon's own painted shade sets the colour; the water only moves it a little.
    var body = tone * (0.86 + 0.28 * water) * (0.9 + 0.18 * ndl);
    let glint = pow(clamp(dot(n, normalize(SUN + to_eye)), 0.0, 1.0), 30.0);
    body += FOAM * (glint * 0.12 * water + smoothstep(0.68, 0.95, water) * 0.07);

    // Clumps and the gaps between them, carried down with the water.
    let clump = octave(vec2<f32>(a, u), vec2<f32>(3.0, 0.12), vec2<f32>(0.37, 0.71)).x;
    let ragged = octave(vec2<f32>(a, u - params.eye.w * 0.12), vec2<f32>(1.3, 0.07), vec2<f32>(0.71, 0.19)).x;
    let mass = 0.5 + (clump - 0.5) * 1.9 + (ragged - 0.5) * 1.0 + (grain - 0.5) * 0.6;
    let tear = smoothstep(0.34, 0.68, share);
    let cut = mix(0.1, 0.55, tear);
    var alpha = 0.93 * mix(1.0, smoothstep(cut - 0.24, cut + 0.24, mass), smoothstep(0.34, 0.46, share));
    // Lower down what is left is grainy and see-through.
    let speck = textureSample(height_tex, height_sampler, vec2<f32>(a / 4.0 + 0.77, u * 3.1)).r;
    let spray = smoothstep(0.58, 0.95, share);
    alpha *= mix(1.0, smoothstep(0.3, 0.68, speck) * 0.85, spray);
    body = mix(body, mix(body, FOAM, 0.35), spray);
    // Soft at the outline from the mouth down, the last part of the width by angle and grain.
    alpha *= smoothstep(0.04, 0.62, facing + (grain - 0.5) * 0.45 + (speck - 0.5) * 0.25);
    alpha *= 1.0 - smoothstep(0.82, 1.0, share);
    if !front_side {
        alpha *= 0.5;
        body *= 0.82;
    }
    return stored(fogged(premultiplied(min(body, vec3<f32>(1.1)), alpha), in.world));
}

// `in.kind` is flat over a primitive, so the reads behind it still see whole quads; Tint
// cannot tell that of a varying.
@diagnostic(off, derivative_uniformity)
@fragment
fn fs_live(in: VertexOutput) -> @location(0) vec4<f32> {
    let to_eye = normalize(params.eye.xyz - in.world);
    let right = normalize(vec3<f32>(in.axis.x, 0.0, in.axis.y));
    var front = vec3<f32>(-right.z, 0.0, right.x);
    front *= select(-1.0, 1.0, dot(front, to_eye) >= 0.0);

    // Spray, drops and jets leave here.
    if in.kind > TUBE - 0.5 {
        return jet(in, to_eye);
    }
    let dot_at = length(in.uv);
    let average = textureSampleLevel(fall_tex, fall_sampler, vec2<f32>(0.5), 16.0);
    let tone = clamp(average.rgb * in.colour.rgb * 1.5, vec3<f32>(0.25), vec3<f32>(1.0));

    if in.kind > DROP - 0.5 {
        let grain = textureSample(height_tex, height_sampler,
            in.uv * 0.09 + vec2<f32>(in.span.y * 5.0, params.eye.w * 0.19)).r;
        let speck = textureSample(height_tex, height_sampler,
            in.uv * 0.23 + vec2<f32>(in.span.y * 7.0, -params.eye.w * 0.31)).r;
        let age = in.span.x;
        let fade = smoothstep(0.0, 0.12, age) * (1.0 - smoothstep(0.55, 1.0, age));
        let puff = in.kind > PUFF - 0.5;
        // Hard drops and soft ones, strong and faint.
        let inner = mix(-0.3, 0.55, fract(in.span.y * 7.3));
        var alpha = (1.0 - smoothstep(inner, 1.0, dot_at)) * fade * mix(0.3, 0.8, fract(in.span.y * 3.1));
        if puff {
            // The bank at the foot is dense; the puffs off the rocks are thin.
            let thick = select(0.55, 0.72, in.mean < -0.5);
            let torn = dot_at + (0.5 - grain) * 1.9 + (0.5 - speck) * 0.8;
            // Torn inside, and gone before the quad's own border.
            alpha = (1.0 - smoothstep(0.2, 0.95, torn)) * fade * thick
                * (1.0 - smoothstep(0.65, 1.0, dot_at));
        }
        var white = mix(tone, FOAM, 0.85) * (0.9 + 0.2 * clamp(dot(front, SUN), 0.0, 1.0));
        if puff {
            // Lit crowns and blue hollows, so the cloud is lumpy.
            white *= mix(vec3<f32>(0.74, 0.82, 0.9), vec3<f32>(1.08), smoothstep(0.3, 0.7, speck));
        }
        return stored(fogged(premultiplied(white, alpha), in.world));
    }

    let drop = in.span.x;
    let height = max(in.span.x + in.span.y, 1.0);
    let share = clamp(drop / height, 0.0, 1.0);
    var across = in.frame.x;

    var strike = 0.0;
    var shadow = 0.0;
    for (var i = 0; i < 4; i += 1) {
        let rock = rocks.at[i];
        if rock.z <= 0.0 {
            continue;
        }
        let off = across - rock.x;
        let top = rock.y - rock.w;
        // Every term below is under one part in a thousand out here.
        if abs(off) > rock.z * 4.5 + 6.0 || drop - top < -30.0 {
            continue;
        }
        let beside = exp(-sq(off / (rock.z * 1.5)));
        // Parted, close to the rock alone: a wider push would bend the whole fall.
        across += clamp(off / (rock.z * 0.9), -1.0, 1.0) * rock.z * 0.3
            * exp(-sq(off / (rock.z * 1.15))) * smoothstep(-30.0, 2.0, drop - top);
        strike = max(strike, exp(-sq((drop - top + 2.0) / 9.0) - sq(off / (rock.z * 1.7))));
        let flank = exp(-sq((abs(off) - rock.z * 1.35) / (2.0 + rock.z * 0.3)));
        strike = max(strike, flank * smoothstep(-4.0, 4.0, drop - top) * (1.0 - smoothstep(0.0, 34.0, drop - rock.y)));
        shadow = max(shadow, beside * smoothstep(0.0, 6.0, drop - rock.y) * (1.0 - smoothstep(0.0, 42.0, drop - rock.y - rock.w)));
    }

    // Seconds fallen less the clock: what is scrolled along this falls freely.
    let u = falling(drop) - params.eye.w;
    let v = sqrt(LIP_SPEED * LIP_SPEED + 2.0 * GRAVITY * max(drop, 0.0));
    let a = across + (textureSample(height_tex, height_sampler,
        vec2<f32>(across / 130.0, u / 6.0)).r - 0.5) * 0.8;

    // The front water: narrow ropes, fine threads and clumps, each a little faster or slower
    // than the last, so they form and tear as they fall.
    let ropes = octave(vec2<f32>(a, u), vec2<f32>(1.9, 0.36), vec2<f32>(0.13, 0.0));
    let fine = octave(vec2<f32>(a, u - params.eye.w * 0.34), vec2<f32>(0.95, 0.2), vec2<f32>(0.61, 0.37));
    let clumps = octave(vec2<f32>(a, u + params.eye.w * 0.28), vec2<f32>(5.0, 0.26), vec2<f32>(0.37, 0.71));
    // The disc's own picture, narrow across, gives the strands their grain.
    let strand = textureSample(fall_tex, fall_sampler, vec2<f32>(a / 24.0, u * 0.9));
    let fibre = clamp(dot(strand.rgb, vec3<f32>(0.3, 0.59, 0.11)) / max(in.mean, 0.02) - 1.0, -0.6, 0.8);
    // Thick and thin patches that drift down slower than the water, so a strand swells into
    // one and dies out of it.
    let surge = textureSample(height_tex, height_sampler,
        vec2<f32>(a / 75.0 + 0.2, drop / 260.0 - params.eye.w * 0.085)).r - 0.5;
    // Beads of broken water, finer than any strand, and lumps of foam lower down.
    let beads = octave(vec2<f32>(a, u - params.eye.w * 0.07), vec2<f32>(0.6, 0.11), vec2<f32>(0.47, 0.83));
    let lumps = octave(vec2<f32>(a * 1.0, u + params.eye.w * 0.05), vec2<f32>(1.9, 0.17), vec2<f32>(0.91, 0.13));
    var water = ropes.x * 0.4 + fine.x * 0.38 + clumps.x * 0.22;
    water = clamp((water - 0.5) * 2.7 + 0.5 + fibre * 0.45 + surge * 0.85
        + (beads.x - 0.5) * 0.25 + (lumps.x - 0.5) * 1.0 * smoothstep(0.3, 0.9, share), 0.0, 1.0);
    let slope = vec2<f32>(ropes.y * 0.5 + fine.y * 0.25 + clumps.y * 0.25,
        (ropes.z * 0.5 + fine.z * 0.25 + clumps.z * 0.25) / v);

    // The circuit's own wall is under this and gives the water its colour. This lays threads
    // of lighter water and a few narrow shades over it, all of them see-through.
    let thread = textureSample(height_tex, height_sampler, vec2<f32>(a / 9.0, u * 0.75)).r;
    let hair = textureSample(height_tex, height_sampler, vec2<f32>(a / 3.2 + 0.31, u * 1.3)).r;
    let threads = clamp(1.0 + (thread - 0.5) * 2.2 + (hair - 0.5) * 1.6, 0.0, 1.9);
    let gather = smoothstep(0.5, 1.0, share);
    let crest = smoothstep(0.54, 1.08, water + (threads - 1.0) * 0.16);
    var light = crest * threads * mix(0.07, 0.13, smoothstep(0.1, 0.5, share));
    light += gather * smoothstep(0.15, 0.9, water) * 0.32 * threads;
    light = max(light, strike * smoothstep(0.15, 0.7, water + 0.15) * 0.75);
    light = clamp(light * (1.0 - 0.6 * shadow), 0.0, 0.82);
    var shade = smoothstep(0.3, 1.15, 1.0 - water) * (1.3 - 0.3 * threads)
        * mix(0.3, 0.8, smoothstep(0.08, 0.4, share)) * (1.0 - 0.45 * gather);
    // A faint veil of the deep colour pays back the light the strands add.
    shade += 0.36 * smoothstep(0.05, 0.35, share) * (1.0 - gather);
    shade = max(shade, 0.25 * shadow * (1.0 - strike));

    let white = mix(tone, FOAM, mix(0.72, 0.95, smoothstep(0.7, 1.0, light + gather * 0.3)))
        * (0.96 + 0.08 * clamp(slope.x * -3.0 + 0.5, 0.0, 1.0));
    let deep = mix(tone, vec3<f32>(dot(tone, vec3<f32>(0.3, 0.59, 0.11))), 0.4)
        * vec3<f32>(0.46, 0.5, 0.56);

    // The thin sides break into threads.
    let inset = max(min(in.edges.x, in.edges.y), 0.0);
    let side = smoothstep(-0.45, 0.45, inset / 6.0 - 0.45 + (ropes.x - 0.5) * 2.2);
    // A rock's cut-out is an edge of the mesh and not a side of the fall.
    var by_rock = 0.0;
    for (var n = 0; n < 4; n++) {
        let rock = rocks.at[n];
        // Past this the distance below is over its 1.5.
        if rock.z > 0.0 && abs(in.frame.x - rock.x) < rock.z * 2.7 + 7.5 {
            let off = vec2<f32>(in.frame.x - rock.x, drop - rock.y) / (rock.zw * 1.8 + 5.0);
            by_rock = max(by_rock, 1.0 - smoothstep(0.9, 1.5, length(off)));
        }
    }
    let fade = max(side, by_rock) * smoothstep(0.0, 9.0, in.span.y) * smoothstep(0.0, 0.05, share)
        * clamp(in.colour.a * 3.0, 0.0, 1.0);
    let lit_at = light * fade;
    let dark_at = shade * fade * (1.0 - lit_at);
    let out = vec4<f32>(white * lit_at + deep * dark_at, lit_at + dark_at);
    // The lip: a thin bright thread where the water rolls over.
    let lip = (1.0 - smoothstep(0.0, 3.0, drop)) * 0.2 * side;
    return stored(fogged(over(premultiplied(FOAM, lip), out), in.world));
}
