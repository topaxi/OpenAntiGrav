use super::*;

/// Every factor, each with the GPU value of the same name.
fn factors() -> [(BlendFactor, wgpu::BlendFactor); 5] {
    // No wildcard: a new variant stops compiling here until it is listed below.
    let exhaustive = |factor: BlendFactor| match factor {
        BlendFactor::Zero
        | BlendFactor::One
        | BlendFactor::Src
        | BlendFactor::SrcAlpha
        | BlendFactor::OneMinusSrcAlpha => {}
    };
    let table = [
        (BlendFactor::Zero, wgpu::BlendFactor::Zero),
        (BlendFactor::One, wgpu::BlendFactor::One),
        (BlendFactor::Src, wgpu::BlendFactor::Src),
        (BlendFactor::SrcAlpha, wgpu::BlendFactor::SrcAlpha),
        (
            BlendFactor::OneMinusSrcAlpha,
            wgpu::BlendFactor::OneMinusSrcAlpha,
        ),
    ];
    table.iter().for_each(|(factor, _)| exhaustive(*factor));
    table
}

#[test]
fn every_factor_lowers_to_the_gpu_factor_of_its_name() {
    for (factor, expected) in factors() {
        assert_eq!(lower_blend_factor(factor), expected, "{factor:?}");
    }
}

#[test]
fn every_factor_pair_lowers_to_an_add_of_exactly_those_factors() {
    for (src, want_src) in factors() {
        for (dst, want_dst) in factors() {
            let component = wgpu::BlendComponent {
                src_factor: want_src,
                dst_factor: want_dst,
                operation: wgpu::BlendOperation::Add,
            };
            assert_eq!(
                lower_blend_state(Blend::same(src, dst)),
                wgpu::BlendState {
                    color: component,
                    alpha: component,
                },
                "{src:?}/{dst:?}"
            );
        }
    }
}

/// Lowering never folds two blends into one, so a pipeline keyed on the GPU state is keyed on
/// the blend.
#[test]
fn lowering_is_injective_over_every_blend() {
    let mut seen: Vec<(wgpu::BlendState, Blend)> = Vec::new();
    for (cs, _) in factors() {
        for (cd, _) in factors() {
            for (a_s, _) in factors() {
                for (ad, _) in factors() {
                    let blend = Blend {
                        colour: BlendTerm { src: cs, dst: cd },
                        alpha: BlendTerm { src: a_s, dst: ad },
                    };
                    let lowered = lower_blend_state(blend);
                    if let Some((_, other)) = seen.iter().find(|(state, _)| *state == lowered) {
                        panic!("{blend:?} and {other:?} both lower to {lowered:?}");
                    }
                    seen.push((lowered, blend));
                }
            }
        }
    }
    assert_eq!(seen.len(), 625);
}

/// The two recovered equations, spelled out as the GPU states they were built as before they
/// were [`Blend`]s.
#[test]
fn the_recovered_equations_lower_to_the_states_they_were_built_as() {
    assert_eq!(
        TRANSPARENT_BLEND,
        wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::SrcAlpha,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
        }
    );
    let additive = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::SrcAlpha,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    };
    assert_eq!(
        ADDITIVE_BLEND,
        wgpu::BlendState {
            color: additive,
            alpha: additive,
        }
    );
}
