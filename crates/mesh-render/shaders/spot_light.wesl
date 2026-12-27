// Wipeout HD's authored spot lights, as its `Spot1`/`Spot2` fragment programs
// sum them (`docs/rendering/hd-spot-lights.md`).

import package::bindings::{shadow_depth_sampler, shadow_depth_tex, spot_table};

struct SpotSum {
    diffuse: vec3<f32>,
    specular: vec3<f32>,
}

const COOKIE: i32 = 64;

fn cookie_texel(x: i32, y: i32) -> f32 {
    let at = u32(clamp(y, 0, COOKIE - 1) * COOKIE + clamp(x, 0, COOKIE - 1));
    let word = spot_table.gobo[at >> 3u][(at >> 1u) & 3u];
    return f32((word >> ((at & 1u) * 16u)) & 0xffffu) / 65535.0;
}

// Bilinear, clamped to the edge, as the original's sampler state is.
fn cookie(uv: vec2<f32>) -> f32 {
    let at = uv * f32(COOKIE) - 0.5;
    let base = vec2<i32>(floor(at));
    let part = at - floor(at);
    let top = mix(cookie_texel(base.x, base.y), cookie_texel(base.x + 1, base.y), part.x);
    let low = mix(cookie_texel(base.x, base.y + 1), cookie_texel(base.x + 1, base.y + 1), part.x);
    return mix(top, low, part.y);
}

// The layer of the depth array the lamp maps are squares of (`spot_table::LAMP_LAYER`).
const LAMP_LAYER: i32 = 2;

// How much of light `i` reaches the point whose cookie coordinate is `q`, `0.0` to `1.0`: the
// light's own depth map of the craft it touches, compared as the RSX compares a depth texture,
// which is lit where the point is no further than the texel, four texels each compared and then
// filtered. No bias, as the original has none
// (`docs/ghidra/functions/ps3-hdfury-eu/spot-shadow-maps.md`, "The compare").
fn lamp_shadow(i: u32, q: vec4<f32>) -> f32 {
    let held = (spot_table.maps[i >> 3u] >> ((i & 7u) * 4u)) & 15u;
    if held == 0u {
        return 1.0;
    }
    // The rank's square, in shares of the layer (`spot_table::lamp_square`).
    let rank = f32(held - 1u);
    let side = select(exp2(-rank - 1.0), 1.0 / 64.0, held > 4u);
    let left = select(1.0 - 2.0 * side, 1.0 - (8.0 - rank) * side, held > 4u);
    let size = f32(textureDimensions(shadow_depth_tex).x);
    let last = side * size - 1.0;
    // The projection's depth: near plane 1, far plane the light's outer radius.
    let outer = spot_table.lights[i].position.w;
    let depth = min(outer / (outer - 1.0) * (1.0 - 1.0 / q.w), 1.0);
    let at = q.xy / q.w * (side * size) - 0.5;
    let base = floor(at);
    let part = at - base;
    var lit = 0.0;
    for (var k = 0; k < 4; k++) {
        let step = vec2<f32>(f32(k & 1), f32(k >> 1u));
        let texel = clamp(base + step, vec2<f32>(0.0), vec2<f32>(last));
        let uv = (vec2<f32>(left * size, 0.0) + texel + 0.5) / size;
        let nearest = textureSampleLevel(shadow_depth_tex, shadow_depth_sampler, uv, LAMP_LAYER, 0);
        let weight = mix(1.0 - part, part, step);
        lit += select(0.0, weight.x * weight.y, depth <= nearest);
    }
    return lit;
}

// The lights the chunk lists, packed as `(first + 1) + 128 * (second + 1)`
// (`oag_mesh::mesh::spot_bound`). `normal` and `to_eye` are unit vectors, `exponent` the
// highlight's.
fn spot_sum(world: vec3<f32>, normal: vec3<f32>, to_eye: vec3<f32>, pair: u32, exponent: f32) -> SpotSum {
    var sum = SpotSum(vec3<f32>(0.0), vec3<f32>(0.0));
    let count = min(spot_table.count.x, 32u);
    if pair == 0u || count == 0u {
        return sum;
    }
    let listed = vec2<u32>(pair & 127u, pair >> 7u);
    for (var k = 0u; k < 2u; k++) {
        let entry = listed[k];
        if entry == 0u || entry > count {
            continue;
        }
        let i = entry - 1u;
        if ((spot_table.count.y >> i) & 1u) == 0u {
            continue;
        }
        let rows = spot_table.lights[i].rows;
        let q = rows[0] * world.x + rows[1] * world.y + rows[2] * world.z + rows[3];
        if q.w <= 0.0 {
            continue;
        }
        let d = spot_table.lights[i].position.xyz - world;
        let l = normalize(d);
        // **The program's distance is 1.** It normalises the direction to the light and then
        // measures the length of that, so the authored radii never dim a surface
        // (`docs/rendering/hd-spot-lights.md`, "The distance the program reads").
        let atten = clamp((spot_table.lights[i].position.w - 1.0) * spot_table.lights[i].falloff.x, 0.0, 1.0);
        let colour = spot_table.lights[i].colour;
        let radiance = colour.rgb * (cookie(q.xy / q.w) * atten * lamp_shadow(i, q));
        let ndl = dot(normal, l);
        sum.diffuse += radiance * max(ndl, 0.0);
        let h = l + to_eye;
        let ndh = clamp(dot(normal, h) / max(length(h), 1e-6), 0.0, 1.0);
        sum.specular += radiance * (colour.w * pow(ndh, exponent) * clamp(8.0 * ndl, 0.0, 1.0));
    }
    return sum;
}
