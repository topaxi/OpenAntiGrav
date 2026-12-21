//! What an effect's render pipeline needs, as plain data: no device and no GPU type.
//! [`super::lower`] turns one into a pipeline.
//! (`docs/architecture/adr/0123-the-engine-owns-what-is-drawn-and-wgpu-draws-it.md`, decision 1).

use oag_mesh::mesh::Blend;

/// One effect pipeline. The shader module and the bind group layouts are the caller's, because
/// pipelines of one effect share them.
#[derive(Debug, Clone, Copy)]
pub struct Description<'a> {
    pub label: &'a str,
    /// The vertex entry point.
    pub vertex: &'static str,
    /// The fragment entry point, unless [`Velocity::Coverage`] replaces it.
    pub fragment: &'static str,
    /// Override constants of the fragment stage. The vertex stage takes none.
    pub constants: &'a [(&'a str, f64)],
    pub buffers: &'a [VertexBuffer<'a>],
    pub topology: Topology,
    pub cull: Cull,
    /// `None` for a pass with no depth attachment.
    pub depth: Option<Depth>,
    pub colour: Colour,
    pub velocity: Velocity,
    /// Whether it draws at the scene's sample count, or one sample.
    pub multisampled: bool,
}

/// A per-vertex buffer.
#[derive(Debug, Clone, Copy)]
pub struct VertexBuffer<'a> {
    pub stride: u64,
    pub attributes: &'a [Attribute],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Attribute {
    pub location: u32,
    pub format: AttributeFormat,
    pub offset: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttributeFormat {
    Float32,
    Float32x2,
    Float32x3,
    Float32x4,
    Uint32x2,
}

impl AttributeFormat {
    pub const fn size(self) -> u64 {
        match self {
            Self::Float32 => 4,
            Self::Float32x2 | Self::Uint32x2 => 8,
            Self::Float32x3 => 12,
            Self::Float32x4 => 16,
        }
    }
}

/// Attributes laid end to end in the order given, at these shader locations.
pub const fn packed<const N: usize>(formats: [(u32, AttributeFormat); N]) -> [Attribute; N] {
    let mut out = [Attribute {
        location: 0,
        format: AttributeFormat::Float32,
        offset: 0,
    }; N];
    let mut offset = 0;
    let mut i = 0;
    while i < N {
        let (location, format) = formats[i];
        out[i] = Attribute {
            location,
            format,
            offset,
        };
        offset += format.size();
        i += 1;
    }
    out
}

/// The layout of a [`oag_mesh::mesh::GpuVertex`] read as position, normal, colour, texcoord and
/// sun mask: the quads and ribbons that draw with the mesh shader's vertex.
pub const MESH_ATTRIBUTES: [Attribute; 5] = packed([
    (0, AttributeFormat::Float32x3),
    (1, AttributeFormat::Float32x3),
    (2, AttributeFormat::Float32x4),
    (3, AttributeFormat::Float32x2),
    (4, AttributeFormat::Float32),
]);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Topology {
    TriangleList,
    TriangleStrip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cull {
    None,
    Front,
    Back,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Depth {
    pub test: Compare,
    pub write: bool,
    pub bias: DepthBias,
}

impl Depth {
    /// A test that writes nothing and biases nothing.
    pub const fn read(test: Compare) -> Self {
        Self {
            test,
            write: false,
            bias: DepthBias::NONE,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Compare {
    Less,
    LessEqual,
    Always,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DepthBias {
    pub constant: i32,
    pub slope: f32,
    pub clamp: f32,
}

impl DepthBias {
    pub const NONE: Self = Self {
        constant: 0,
        slope: 0.0,
        clamp: 0.0,
    };
}

/// The first colour target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Colour {
    pub format: ColourFormat,
    /// `None` replaces what is there.
    pub blend: Option<Blend>,
    pub writes: Writes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColourFormat {
    /// The pass's own scene format, the caller's.
    Scene,
    /// `oag_gpu::formats::DISTORTION_FORMAT`.
    Distortion,
    /// One 32-bit float channel.
    R32Float,
}

/// Which channels are written. The alpha of a scene target is the bloom's glow mask.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Writes {
    Rgb,
    Rgba,
}

/// The second colour target of a race pass, which only a pipeline drawn in it declares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Velocity {
    /// No second target: the pass has one attachment.
    Absent,
    /// The velocity target with its write mask empty, when the race has one.
    Masked,
    /// Written through `entry`, weighted by alpha, when the race has one.
    Coverage { entry: &'static str },
}

/// Who reads a binding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stages {
    Vertex,
    Fragment,
    VertexFragment,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BindingKind {
    Uniform {
        min_size: Option<u64>,
    },
    /// A 2D float texture.
    Texture {
        filterable: bool,
        multisampled: bool,
    },
    /// A filtering sampler.
    Sampler,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Binding {
    pub slot: u32,
    pub stages: Stages,
    pub kind: BindingKind,
}

impl Binding {
    pub const fn new(slot: u32, stages: Stages, kind: BindingKind) -> Self {
        Self { slot, stages, kind }
    }

    pub const fn uniform(slot: u32, stages: Stages) -> Self {
        Self::new(slot, stages, BindingKind::Uniform { min_size: None })
    }

    /// A filterable single-sample texture read by the fragment stage.
    pub const fn texture(slot: u32) -> Self {
        Self::new(
            slot,
            Stages::Fragment,
            BindingKind::Texture {
                filterable: true,
                multisampled: false,
            },
        )
    }

    pub const fn sampler(slot: u32) -> Self {
        Self::new(slot, Stages::Fragment, BindingKind::Sampler)
    }
}
