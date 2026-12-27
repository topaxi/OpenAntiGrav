//! The bind group layouts every mesh pipeline is built against, and the pipeline layout of the
//! four. They are fixed: none depends on the model, so a pipeline can be created before any
//! model is read ([`super::pipeline_cache::ahead`]).

/// One binding; every layout of the mesh pipelines is made of these.
fn entry(
    binding: u32,
    visibility: wgpu::ShaderStages,
    ty: wgpu::BindingType,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty,
        count: None,
    }
}

/// A uniform buffer of at least `size` bytes, or of any with none.
pub(super) fn uniform(
    binding: u32,
    visibility: wgpu::ShaderStages,
    size: Option<u64>,
) -> wgpu::BindGroupLayoutEntry {
    let ty = wgpu::BindingType::Buffer {
        ty: wgpu::BufferBindingType::Uniform,
        has_dynamic_offset: false,
        min_binding_size: size.and_then(std::num::NonZeroU64::new),
    };
    entry(binding, visibility, ty)
}

/// A uniform block of `size` bytes both stages read, bound at a dynamic offset.
fn dynamic_uniform(binding: u32, size: u64) -> wgpu::BindGroupLayoutEntry {
    let ty = wgpu::BindingType::Buffer {
        ty: wgpu::BufferBindingType::Uniform,
        has_dynamic_offset: true,
        min_binding_size: std::num::NonZeroU64::new(size),
    };
    entry(binding, wgpu::ShaderStages::VERTEX_FRAGMENT, ty)
}

/// A picture the fragment stage samples, one or an array of layers.
pub(super) fn texture(binding: u32, layered: bool) -> wgpu::BindGroupLayoutEntry {
    sampled(
        binding,
        wgpu::TextureSampleType::Float { filterable: true },
        layered,
    )
}

/// Layered depth maps the fragment stage reads.
pub(super) fn depth_layers(binding: u32) -> wgpu::BindGroupLayoutEntry {
    sampled(binding, wgpu::TextureSampleType::Depth, true)
}

fn sampled(
    binding: u32,
    sample_type: wgpu::TextureSampleType,
    layered: bool,
) -> wgpu::BindGroupLayoutEntry {
    let ty = wgpu::BindingType::Texture {
        sample_type,
        view_dimension: if layered {
            wgpu::TextureViewDimension::D2Array
        } else {
            wgpu::TextureViewDimension::D2
        },
        multisampled: false,
    };
    entry(binding, wgpu::ShaderStages::FRAGMENT, ty)
}

/// A fragment-stage sampler, `filtering` or not.
pub(super) fn sampler(binding: u32, filtering: bool) -> wgpu::BindGroupLayoutEntry {
    let kind = if filtering {
        wgpu::SamplerBindingType::Filtering
    } else {
        wgpu::SamplerBindingType::NonFiltering
    };
    entry(
        binding,
        wgpu::ShaderStages::FRAGMENT,
        wgpu::BindingType::Sampler(kind),
    )
}

/// Group 0: a drawable's matrices.
pub(super) fn uniforms(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("mesh"),
        // Both stages: the fragment stage reads `sun_occlusion_layer`, which picks a hull's
        // layer of the occlusion array.
        //
        // **A dynamic offset**, so a race keeps every drawable's matrices in one buffer with a
        // region per view ([`super::UNIFORMS_STRIDE`]); a caller with one block binds offset `0`.
        entries: &[dynamic_uniform(0, super::UNIFORMS_SIZE)],
    })
}

/// Group 2: the scene block, the Zone stage's pictures and the shadow maps.
pub(super) fn scene(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let zone_entries = super::zone::layout_entries();
    let shadow_entries = super::shadow_map::layout_entries();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        // Labelled for what the buffer holds, which is `Scene` - fog *and*
        // the light rig. The three "fog" labels here predated `Light`
        // joining it.
        label: Some("scene"),
        entries: &[
            // Both stages: the fragment stage reads the fog, the rig, the
            // Zone grade and the shadow map; the vertex stage reads the SPU
            // vertex-light list (`spu_light_sum`), per vertex as the original
            // does.
            //
            // **A dynamic offset**, so a race can keep one block per view and per kind of scene
            // in a single buffer and bind every drawable of a kind to it
            // ([`super::SCENE_STRIDE`]); a caller with one block binds offset `0`.
            dynamic_uniform(0, super::SCENE_SIZE),
            // The Zone stage's four textures, their two samplers and the
            // visualiser lookup, in the *scene* group rather than the
            // per-material one: they are a property of the race, not of a
            // material slot, so binding them here uploads them once per
            // model instead of once per slot naming a material. See
            // [`layout_entries`].
            zone_entries[0],
            zone_entries[1],
            zone_entries[2],
            zone_entries[3],
            zone_entries[4],
            zone_entries[5],
            // The shadow map, in the scene group for the same reason the
            // Zone stage's textures are: it is a property of the frame, not
            // of a material slot. Bound on every pipeline whether or not
            // anything shadows - `Scene::shadow.strength` at zero is what
            // makes it inert, so a title with no map still binds a
            // placeholder rather than needing a second layout.
            shadow_entries[0],
            shadow_entries[1],
            shadow_entries[2],
            shadow_entries[3],
            // The per-craft sun-occlusion array, binding 13 - past everything
            // above for the same reason, and in this group because a hull
            // picks its layer by a uniform field rather than by a bind group.
            // The self-shadow depth array, binding 14, beside it for the same
            // reason: the same hull compares against the same layer.
            shadow_entries[4],
            shadow_entries[5],
            // The behind-the-glass target, binding 15: a picture of the frame
            // like the maps above, read by Vineta K's tunnel glass alone.
            shadow_entries[6],
            // The per-craft environment probes, binding 16: the circuit's baked
            // `.probes` blended at each craft, read by a hull whose uniform
            // names a layer.
            shadow_entries[7],
            // The circuit's sky reflection map, binding 17: the engine's
            // `paraboloidReflectionTex`, read by scenery glass.
            shadow_entries[8],
            // The per-craft spherical-harmonic ambient, binding 18: Omega's `shCoeffs`.
            shadow_entries[9],
            // The per-draw engine-light masks, binding 19, read by the vertex stage.
            shadow_entries[10],
            // Wipeout HD's spot lights, binding 20.
            shadow_entries[11],
        ],
    })
}

/// Group 3: the texture and node animation tables and the emissive glow.
pub(super) fn animation(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    // **Two bindings in one group, not two groups.** wgpu's downlevel limit is
    // four bind groups and 0 to 3 are already the uniforms, the texture, the
    // fog and this - so the node matrices ride here as binding 1 rather than
    // claiming a fifth group, which fails shader creation outright.
    // Binding 2 is the glow table, and it is the one of the three the
    // *fragment* stage reads: the sample and its tint are per pixel, where the
    // two coordinate transforms above are per vertex.
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("animation"),
        entries: &[
            uniform(0, wgpu::ShaderStages::VERTEX, None),
            uniform(1, wgpu::ShaderStages::VERTEX, None),
            uniform(2, wgpu::ShaderStages::VERTEX_FRAGMENT, None),
        ],
    })
}

/// The pipeline layout of groups 0 to 3; `bindless` adds the variant's slot row.
pub(super) fn pipeline(
    device: &wgpu::Device,
    groups: [&wgpu::BindGroupLayout; 4],
    bindless: bool,
) -> wgpu::PipelineLayout {
    device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("mesh"),
        bind_group_layouts: &groups.map(Some),
        // The bindless variant's slot row (`bindless::Row`), pushed per slot change.
        immediate_size: if bindless {
            super::bindless::IMMEDIATE_SIZE
        } else {
            0
        },
    })
}

/// The layout every pipeline of one shader variant shares.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn whole(device: &wgpu::Device, bindless: bool) -> wgpu::PipelineLayout {
    let materials = if bindless {
        super::bindless::layout(device)
    } else {
        super::material_bind_group_layout(device)
    };
    pipeline(
        device,
        [
            &uniforms(device),
            &materials,
            &scene(device),
            &animation(device),
        ],
        bindless,
    )
}
