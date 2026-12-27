// Wipeout HD's authored spot lights, as its `Spot1`/`Spot2` fragment programs
// sum them (`docs/rendering/hd-spot-lights.md`).

import package::bindings::{spot_table};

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

// The lights the chunk lists, packed as `(first + 1) + 128 * (second + 1)`
// (`oag_mesh::mesh::spot_bound`). `normal` and `to_eye` are unit vectors.
fn spot_sum(world: vec3<f32>, normal: vec3<f32>, to_eye: vec3<f32>, pair: u32) -> SpotSum {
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
        let radiance = colour.rgb * (cookie(q.xy / q.w) * atten);
        let ndl = dot(normal, l);
        sum.diffuse += radiance * max(ndl, 0.0);
        let h = l + to_eye;
        let ndh = clamp(dot(normal, h) / max(length(h), 1e-6), 0.0, 1.0);
        sum.specular += radiance * (colour.w * pow(ndh, 32.0) * clamp(8.0 * ndl, 0.0, 1.0));
    }
    return sum;
}
