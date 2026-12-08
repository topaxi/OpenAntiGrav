// The PSP SPU light sum.

import package::bindings::{light_select_table, scene};

// **Wipeout HD's `EdgeGeom` light loop, per vertex.** Read off the SPU job's
// own binary (`docs/ghidra/functions/ps3-hdfury-eu/renderer.md`, "`EdgeGeom`'s
// light path is read", confidence 80): for every light within range,
//
//     max(0, 1 - |light.pos - P| / D) ^ w  *  max(0, N . L)  *  colour
//
// summed, with `L` the unit vector from the vertex to the light and `w` the
// record's own exponent - `1.0` on every record ever captured, which is the
// job's fast path, so the `pow` is only reached where a record says
// otherwise. The `256/255` is the RGBE round trip the `SVC1` decode's own
// `255`/`128` literals introduce (same page, "The `SVC1` combine is read",
// confidence 88) - the packer's quantisation itself is not reproduced.
//
// **Chosen, not measured**: no per-chunk sphere cull. The original's
// `LightCulling` job drops a light from a chunk's list when it is more than
// `D` from the chunk's bounding sphere - a light whose falloff would be zero
// on every vertex in it anyway - so the sum is the same either way.
//
// **`mask` names the lights the draw keeps** among the list's first eight (bit `i` for light
// `i`); `0xffffffff` keeps all. 2048's road draws keep the first six whose sphere overlaps the
// draw's bound (`mesh_render::light_select`).
fn spu_light_sum(world: vec3<f32>, normal: vec3<f32>, mask: u32) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    let count = min(scene.spu_lights.count.x, 128u);
    let n = select(vec3<f32>(0.0), normalize(normal), dot(normal, normal) > 0.0);
    for (var i = 0u; i < count; i++) {
        if i < 8u && ((mask >> i) & 1u) == 0u {
            continue;
        }
        let light = scene.spu_lights.lights[i];
        let range = light.colour.w;
        let d = light.position.xyz - world;
        let dist = length(d);
        if range <= 0.0 || dist >= range {
            continue;
        }
        let linear = 1.0 - dist / range;
        let w = light.position.w;
        let att = select(pow(linear, w), linear, w == 1.0);
        let ndl = max(dot(n, d / max(dist, 1e-6)), 0.0);
        sum += light.colour.rgb * (att * ndl);
    }
    return sum * (256.0 / 255.0);
}

// The mask of the draw whose bound is the `bound`th plus one (0 for none), from the table
// `mesh_render::light_select::table` fills: four 8-bit masks to a word. A bound the table does not
// hold, and a mask of zero (nothing selected), keep every light.
fn light_select_mask(bound: u32) -> u32 {
    if bound == 0u || bound > 16384u {
        return 0xffffffffu;
    }
    let at = bound - 1u;
    let word = light_select_table[at >> 4u][(at >> 2u) & 3u];
    let mask = (word >> ((at & 3u) * 8u)) & 0xffu;
    return select(mask, 0xffffffffu, mask == 0u);
}
