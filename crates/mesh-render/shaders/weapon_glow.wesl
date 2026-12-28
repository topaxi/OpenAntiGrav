// Omega's glowing weapon bodies (`mesh::rcs::psp2::weapon_glow`, `Emissive::program` mode 44):
// unlit programs, each answered whole. Read off the `data08` pixel programs instruction by
// instruction (docs/rendering/hd-unlit-programs.md, "The weapon glows on Omega").
//
// The pictures are sRGB-typed, so the console's texture unit decodes their colour and leaves their
// alpha, the noise, as it is: `glow_tap` does both. No program closes on HD's `/2`, and the colour
// goes to a float target, so neither a colour above 1 nor an alpha above 1 is held back. The fog is
// the caller's.

import package::bindings::{emissive_scale, emissive_tint, scene, uniforms};
import oag_shaders::target::{decode, linear_out};
import package::texture_lod::{MATERIAL_ALBEDO, detail_sample};
import package::types::{VertexOutput};

fn glow_tap(uv: vec2<f32>) -> vec4<f32> {
    let texel = detail_sample(MATERIAL_ALBEDO, uv);
    return vec4<f32>(mix(texel.rgb, decode(texel.rgb), linear_out), texel.a);
}

fn glow_noise(uv: vec2<f32>) -> f32 {
    return detail_sample(MATERIAL_ALBEDO, uv).a;
}

fn fifth(x: f32) -> f32 {
    let x2 = x * x;
    return x2 * x2 * x;
}

@diagnostic(off, derivative_uniformity)
fn weapon_glow(entry: u32, in: VertexOutput, n: vec3<f32>, to_eye: vec3<f32>) -> vec4<f32> {
    let row = emissive_scale(entry);
    // `Constant1`, and the bomb halo's `Speed`.
    let constant = row.x;
    let speed = emissive_tint(entry).w;
    let kind = i32(row.w + 0.5);
    let uv = in.texcoord;
    let t = scene.time.x;
    let clock = uniforms.model_clock;
    let rim = clamp(1.0 - dot(to_eye, n), 0.0, 1.0);

    switch kind {
        // The Plasma bolt's head: 1000 rim^5 c, alpha `Constant1`.
        // The LeachBeam's and the Missile's ball: f = sat(0.9 - 0.9 rim^5)^5, (f c^2, f).
        //     c = tex(uv + 0.2 tex(u, 4 v + 0.0004 t).a + 0.4 t)
        case 1, 2: {
            let noise = glow_noise(vec2<f32>(uv.x, 4.0 * uv.y + 0.0004 * t));
            let c = glow_tap(uv + vec2<f32>(0.2 * noise + 0.4 * t)).rgb;
            if kind == 1 {
                return vec4<f32>(1000.0 * fifth(rim) * c, constant);
            }
            let fade = fifth(clamp(0.9 - 0.9 * fifth(rim), 0.0, 1.0));
            return vec4<f32>(fade * c * c, fade);
        }
        // The Bomb's fireball and core, `A` = `AlphaAnim`:
        //     b = tex(u, v + 0.04 t + tex(u, 0.5 v + 0.15 t).a)
        //     kill where sat((0.25 b.a + 0.75 - A) / max(1 - A, 0.001)) >= 0.5
        //     h = sat(0.86 - 0.86 rim^5)^50
        //     rgb = 20 Constant1 (b + 100 h (1, 1, 0)) tex(6 u, 3 v + 0.9 t)
        case 3: {
            let noise = glow_noise(vec2<f32>(uv.x, 0.5 * uv.y + 0.15 * t));
            let b = glow_tap(vec2<f32>(uv.x, uv.y + noise + 0.04 * t));
            let c = glow_tap(vec2<f32>(6.0 * uv.x, 3.0 * uv.y + 0.9 * t)).rgb;
            let burn = (0.25 * b.a + 0.75 - clock) / max(1.0 - clock, 0.001);
            if clamp(burn, 0.0, 1.0) >= 0.5 {
                discard;
            }
            let h = 100.0 * pow(clamp(0.86 - 0.86 * fifth(rim), 0.0, 1.0), 50.0);
            return vec4<f32>(20.0 * constant * c * (b.rgb + vec3<f32>(h, h, 0.0)), 1.0);
        }
        // The Bomb's rings, `S` = `Shockwave_scalar`:
        //     m = tex(u, 4 v + 0.04 S).a;  d = v + 0.45 S + 0.05 m
        //     (tex(u + m, d).rgb VertexColour1.rgb, sum(tex(d, d).rgb) VertexColour2.a)
        case 4: {
            let m = glow_noise(vec2<f32>(uv.x, 4.0 * uv.y + 0.04 * clock));
            let d = uv.y + 0.45 * clock + 0.05 * m;
            let diagonal = glow_tap(vec2<f32>(d, d)).rgb;
            let c = glow_tap(vec2<f32>(uv.x + m, d)).rgb;
            return vec4<f32>(c * in.colour.rgb, in.sun_mask * (diagonal.x + diagonal.y + diagonal.z));
        }
        // The laid Bomb's shell: r = tex(u, v + Speed), (r.rgb, 5 r.a^2 rim^(10 - 10 r.a)).
        case 5: {
            let ramp = glow_tap(vec2<f32>(uv.x, uv.y + speed));
            let edge = pow(max(rim, 0.001), 10.0 - 10.0 * ramp.a);
            return vec4<f32>(ramp.rgb, 5.0 * ramp.a * ramp.a * edge);
        }
        // The bloom discs: the ramp at `V_Anim`, or at `time`.
        case 6: {
            return glow_tap(vec2<f32>(uv.x, clock));
        }
        case 7: {
            return glow_tap(vec2<f32>(uv.x, t));
        }
        // The Plasma explosion's ring, `U` = `UV_offset`:
        //     c = tex(uv + 0.15 tex(u, 4 v + 0.04 U).a + 0.1 U)
        //     (c VertexColour1.rgb, sum(c) VertexColour2.a)
        case 8: {
            let noise = glow_noise(vec2<f32>(uv.x, 4.0 * uv.y + 0.04 * clock));
            let c = glow_tap(uv + vec2<f32>(0.15 * noise + 0.1 * clock)).rgb;
            return vec4<f32>(c * in.colour.rgb, in.sun_mask * (c.x + c.y + c.z));
        }
        // The Missile explosion's core, `U` = `UV_offset`: c = tex(u, v + 0.5 U), the scroll its
        // vertex program's;  (2 c.rgb VertexColour1.rgb, 4 c.a VertexColour1.a)
        case 10: {
            let core = glow_tap(vec2<f32>(uv.x, uv.y + 0.5 * clock));
            return vec4<f32>(2.0 * core.rgb * in.colour.rgb, 4.0 * core.a * in.sun_mask);
        }
        // Its rays and bloom disc: t = tex(u, U);  f = sat(0.9 - 0.9 rim^5)^5;  (2 t.rgb f, t.a)
        case 11: {
            let ray = glow_tap(vec2<f32>(uv.x, clock));
            let f = fifth(clamp(0.9 - 0.9 * fifth(rim), 0.0, 1.0));
            return vec4<f32>(2.0 * ray.rgb * f, ray.a);
        }
        // Its rings, `S` = `Shockwave_scalar`:
        //     m = tex(u, 4 v + 0.04 S).a;  d = 0.45 S - v - 0.05 m
        //     (tex(u + m, d).rgb VertexColour1.rgb, sum(tex(d, d).rgb) VertexColour2.a (1 - S))
        case 12: {
            let m = glow_noise(vec2<f32>(uv.x, 4.0 * uv.y + 0.04 * clock));
            let d = 0.45 * clock - uv.y - 0.05 * m;
            let diagonal = glow_tap(vec2<f32>(d, d)).rgb;
            let c = glow_tap(vec2<f32>(uv.x + m, d)).rgb;
            let a = in.sun_mask * (diagonal.x + diagonal.y + diagonal.z) * (1.0 - clock);
            return vec4<f32>(c * in.colour.rgb, a);
        }
        // The Plasma explosion's halo: c = tex(2 u + 0.1 U, v + 0.14 U + 0.1 tex(u, v + 0.4 U).a)
        //     (c VertexColour1.rgb VertexColour1.a, 0.33333 sum(c))
        default: {
            let noise = glow_noise(vec2<f32>(uv.x, uv.y + 0.4 * clock));
            let c = glow_tap(vec2<f32>(
                2.0 * uv.x + 0.1 * clock,
                uv.y + 0.14 * clock + 0.1 * noise,
            )).rgb;
            return vec4<f32>(c * in.colour.rgb, 0.33333 * (c.x + c.y + c.z));
        }
    }
}
