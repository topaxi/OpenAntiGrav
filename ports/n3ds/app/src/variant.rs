//! The GPU benchmark's passes: the same race flown with one thing changed. Only the
//! console can time them (`ports/n3ds/README.md`, "The GPU benchmark").

use oag_console_pack as pack;
use oag_core::math::Vec3;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Variant {
    /// As a race draws.
    Now,
    /// A scissor of a few pixels: nearly only vertex work is left.
    Vertex,
    /// 16 bits of colour and of depth.
    Low16,
    /// The early depth test.
    Early,
    /// Solid draws nearest first.
    FrontFirst,
    /// Solid draws by material and texture.
    ByState,
}

impl Variant {
    pub const ALL: [Self; 6] = [
        Self::Now,
        Self::Vertex,
        Self::Low16,
        Self::Early,
        Self::FrontFirst,
        Self::ByState,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Now => "now",
            Self::Vertex => "vertex",
            Self::Low16 => "low16",
            Self::Early => "early",
            Self::FrontFirst => "front",
            Self::ByState => "state",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|v| v.name() == name.trim())
    }

    /// Puts the solid draws of `draws` named by `which` in this variant's order.
    pub fn order(self, which: &mut [usize], draws: &[pack::Draw], eye: Vec3) {
        match self {
            Self::FrontFirst => {
                let near = |i: usize| {
                    let draw = &draws[i];
                    Vec3::from_array(draw.centre).distance(eye) - draw.radius
                };
                which.sort_by(|&a, &b| near(a).total_cmp(&near(b)));
            }
            Self::ByState => which.sort_by_key(|&i| (draws[i].material, draws[i].texture)),
            _ => {}
        }
    }
}

/// One pass of the benchmark.
#[derive(Clone, Copy, Debug)]
pub struct Plan {
    pub variant: Variant,
    pub slider: f32,
    /// Each eye recorded by itself, not the second copied.
    pub twice: bool,
}

/// One eye as raced, then both eyes with one change each. `low16` is not among them: it stops
/// a console. `early` comes last, as no console has run it.
pub fn plans() -> Vec<Plan> {
    let plan = |variant, slider| Plan {
        variant,
        slider,
        twice: false,
    };
    vec![
        plan(Variant::Now, 0.0),
        plan(Variant::Now, 1.0),
        plan(Variant::FrontFirst, 1.0),
        plan(Variant::ByState, 1.0),
        plan(Variant::Vertex, 1.0),
        plan(Variant::Early, 1.0),
    ]
}
