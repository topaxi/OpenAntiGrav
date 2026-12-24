use super::Style;
use oag_mesh::mesh::BlendFactor;

#[test]
fn the_arc_draw_leaves_vertex_alpha_out_of_the_colour() {
    let arc = std::hint::black_box(Style::magstrip(1));
    assert!(!arc.vertex_alpha_weights_colour);
    let beam = std::hint::black_box(Style::BEAM);
    assert!(beam.vertex_alpha_weights_colour);
    // No transfer function in the program: the arc adds gamma values as they
    // are, the beam keeps the decode every other additive draw has.
    assert!(!arc.decodes_source && beam.decodes_source);
    let shader = include_str!(concat!(env!("OUT_DIR"), "/beam.wgsl"));
    assert!(shader.contains("mix(1.0, in.colour.a, vertex_alpha_weight)"));
    assert!(shader.contains("linear_out * decode_source"));
}

#[test]
fn the_arc_adds_its_fragment_alpha_into_the_frame_alpha_and_the_ribbon_does_not() {
    // `Rsx_SetBlendFunc` writes one factor for both channels, so the arc's
    // `ONE, ONE` is the alpha function too, and `MagStripArc_fp`'s
    // `a = vertex.a * tex.a` is what it adds (the glow mask HD's bloom gate
    // reads). The LeachBeam replaces alpha with its constant stamp instead.
    let arc = Style::magstrip(8);
    assert!(arc.alpha_is_fragment);
    assert_eq!(arc.blend.alpha.src, BlendFactor::One);
    assert_eq!(arc.blend.alpha.dst, BlendFactor::One);
    let ribbon = Style::BEAM;
    assert_ne!(ribbon.alpha_is_fragment, arc.alpha_is_fragment);
}
