// The site's line pass: each instance is one segment, drawn as a quad of constant pixel
// width, additive.

struct Uniforms {
    view_projection: mat4x4<f32>,
    colour: vec4<f32>,
    eye: vec4<f32>,
    // x, y: viewport in pixels; z: line width in pixels; w: distance at which a line has
    // faded to its floor (0: no fade).
    viewport: vec4<f32>,
    // x: the alpha a faded line keeps.
    fade: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: Uniforms;

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) alpha: f32,
};

@vertex
fn vs_main(@builtin(vertex_index) vi: u32, @location(0) a: vec3<f32>, @location(1) b: vec3<f32>) -> Out {
    var ca = u.view_projection * vec4<f32>(a, 1.0);
    var cb = u.view_projection * vec4<f32>(b, 1.0);
    let near = 0.01;
    var out: Out;
    if (ca.w < near && cb.w < near) {
        out.position = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        out.alpha = 0.0;
        return out;
    }
    if (ca.w < near) {
        ca = mix(ca, cb, (near - ca.w) / (cb.w - ca.w));
    }
    if (cb.w < near) {
        cb = mix(cb, ca, (near - cb.w) / (ca.w - cb.w));
    }
    let viewport = u.viewport.xy;
    let sa = ca.xy / ca.w;
    let sb = cb.xy / cb.w;
    var d = (sb - sa) * viewport;
    if (dot(d, d) < 1e-6) {
        d = vec2<f32>(1.0, 0.0);
    }
    let dir = normalize(d);
    let normal = vec2<f32>(-dir.y, dir.x);
    // Two triangles: (end, side) per corner.
    var ends = array<f32, 6>(0.0, 0.0, 1.0, 0.0, 1.0, 1.0);
    var sides = array<f32, 6>(-1.0, 1.0, 1.0, -1.0, 1.0, -1.0);
    let end = ends[vi];
    let side = sides[vi];
    var p = select(ca, cb, end > 0.5);
    p = vec4<f32>(p.xy + normal * side * u.viewport.z / viewport * p.w, p.zw);
    out.position = p;
    let world = select(a, b, end > 0.5);
    var alpha = 1.0;
    if (u.viewport.w > 0.0) {
        alpha = clamp(1.0 - distance(world, u.eye.xyz) / u.viewport.w, u.fade.x, 1.0);
    }
    out.alpha = alpha;
    return out;
}

@fragment
fn fs_main(in: Out) -> @location(0) vec4<f32> {
    return vec4<f32>(u.colour.rgb * u.colour.a * in.alpha, 1.0);
}
