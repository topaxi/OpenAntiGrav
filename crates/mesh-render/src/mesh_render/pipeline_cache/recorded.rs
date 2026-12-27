//! What a race asked for, written down: every mesh pipeline a race scene requests, as text, so the
//! menus can compile it before a race is chosen ([`super::ahead`]).
//!
//! A file is recorded from real races, never written by hand (`scripts/record-race-pipelines.py`;
//! `docs/architecture/load-time.md`, "A race's shaders compile while the player is in the menus").
//! It holds descriptions, not compiled code: the driver of the player's machine compiles them. A
//! pipeline is a function of its circuit and of a few settings of the player; [`Settings::apply`]
//! puts the settings back in. Recorded with four samples and simplified lighting on, so a line
//! says by itself what follows them.
//!
//! A pipeline the file lacks, or describes as an older shader wanted it, costs its compile in the
//! race load, as without the file. `ahead_pipelines_ground_truth` fails on one.

#[cfg(not(target_arch = "wasm32"))]
use super::compile;
use super::{OVERRIDE_READS, Request};
use crate::mesh_render::Anisotropy;

/// The samples a recording's races draw with, so that a line with this count follows the setting.
const RECORDED_SAMPLES: u32 = 4;

/// One recorded pipeline: what it is created from, less its overrides.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
struct State {
    /// Built with the binding-array shader, where the device has it.
    bindless: bool,
    /// Reads `texcoord` from a buffer of its own.
    streamed: bool,
    vertex: String,
    fragment: String,
    /// As the recording's race drew into them; [`Settings::apply`] says which follow the settings.
    targets: Vec<wgpu::ColorTargetState>,
    culled: bool,
    /// Draws into the scene target that stores encoded values.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    encoded: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    depth: Option<(bool, wgpu::CompareFunction)>,
    multisampled: bool,
    /// Draws straight into the window ([`super::Scope::draws_to_window`]), so it takes the
    /// window's format.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    window: bool,
}

/// One recorded pipeline.
#[derive(Debug, Clone, PartialEq)]
pub struct Description {
    state: State,
    vertex_entry: &'static str,
    fragment_entry: &'static str,
    constants: Vec<(&'static str, f64)>,
}

/// The settings that change which pipelines a race asks for, not only how one is made: each
/// recorded line says under which combinations a race asked for it.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Variant {
    /// WATER, a law lent by another title counting as `original`.
    pub water: oag_display::display::Water,
    /// The circuit's blended foliage writes its own depth (SCENERY SORT `depth`, or 3D).
    pub foliage_depth: bool,
    /// `[graphics] own_shield`.
    pub own_shield: bool,
}

impl Variant {
    /// How many combinations [`Self::index`] tells apart.
    pub const COUNT: u32 = 12;

    /// This combination's bit in a line's set, as `scripts/record-race-pipelines.py` counts it.
    #[must_use]
    pub fn index(self) -> u32 {
        use oag_display::display::Water;
        let water = match self.water {
            Water::Off => 1,
            Water::Enhanced => 2,
            _ => 0,
        };
        water + 3 * u32::from(self.foliage_depth) + 6 * u32::from(self.own_shield)
    }
}

/// The player's settings a race's pipelines depend on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// Which of a recording's lines these settings ask for.
    pub variant: Variant,
    /// The format of the target the race is presented into.
    pub format: wgpu::TextureFormat,
    pub samples: u32,
    pub anisotropy: Anisotropy,
    pub eight_bit_scene: bool,
    pub simplified_lighting: bool,
}

/// The shader's own spelling of an entry point, `None` for one it no longer has.
fn entry_named(name: &str) -> Option<&'static str> {
    OVERRIDE_READS
        .iter()
        .flat_map(|table| table.iter())
        .map(|(entry, _)| *entry)
        .find(|entry| *entry == name)
}

/// The shader's own spelling of an override some entry point reads, `None` for any other.
fn override_named(name: &str) -> Option<&'static str> {
    OVERRIDE_READS
        .iter()
        .flat_map(|table| table.iter())
        .flat_map(|(_, reads)| reads.iter())
        .copied()
        .find(|read| *read == name)
}

impl Description {
    /// Whether the race built it with the binding-array shader, where the device has it.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn is_bindless(&self) -> bool {
        self.state.bindless
    }

    /// Whether this is what `other` is but for the shader variant.
    fn is_as(&self, other: &Self) -> bool {
        let mut other = other.clone();
        other.state.bindless = self.state.bindless;
        *self == other
    }

    /// `request` with the settings taken out, or `None` for one this form cannot hold.
    fn of(request: &Request<'_>, bindless: bool, window: bool) -> Option<Self> {
        let depth = match &request.depth_stencil {
            Some(depth) => Some((depth.depth_write_enabled?, depth.depth_compare?)),
            None => None,
        };
        Some(Self {
            state: State {
                bindless,
                streamed: request.vertex_buffers.len() > 1,
                vertex: request.vertex_entry.to_string(),
                fragment: request.fragment_entry.to_string(),
                targets: request.targets.iter().cloned().collect::<Option<_>>()?,
                culled: request.primitive.cull_mode.is_some(),
                encoded: request
                    .constants
                    .iter()
                    .any(|(name, value)| *name == "encoded_out" && *value != 0.0),
                depth,
                multisampled: request.multisample.count == RECORDED_SAMPLES,
                window,
            },
            vertex_entry: request.vertex_entry,
            fragment_entry: request.fragment_entry,
            constants: request
                .constants
                .iter()
                .copied()
                .filter(|(name, _)| {
                    super::read_by(request.vertex_entry, name)
                        || super::read_by(request.fragment_entry, name)
                })
                .collect(),
        })
    }

    /// The line [`Self::parse`] reads: the state as an inline TOML table, a tab, the overrides.
    fn text(&self) -> Option<String> {
        let state = toml::Value::try_from(&self.state).ok()?;
        let constants: Vec<String> = self
            .constants
            .iter()
            .map(|(name, value)| format!("{name}={value}"))
            .collect();
        Some(format!("{state}\t{}", constants.join(" ")))
    }

    /// One recorded line, or `None` where this build's shader cannot be asked for it.
    fn parse(line: &str) -> Option<Self> {
        let (state, overrides) = line.split_once('\t')?;
        let state: State =
            serde::Deserialize::deserialize(toml::de::ValueDeserializer::parse(state).ok()?)
                .ok()?;
        let mut constants = Vec::new();
        for pair in overrides.split_whitespace() {
            let (name, value) = pair.split_once('=')?;
            constants.push((override_named(name)?, value.parse().ok()?));
        }
        Some(Self {
            vertex_entry: entry_named(&state.vertex)?,
            fragment_entry: entry_named(&state.fragment)?,
            state,
            constants,
        })
    }
}

impl Settings {
    /// What `description` asks for under these settings, against `shader` and `layout`.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn apply(
        &self,
        description: &Description,
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        layout: &wgpu::PipelineLayout,
    ) -> compile::Owned {
        let state = &description.state;
        // The recording's race drew without a window, into this format.
        let recorded = wgpu::TextureFormat::Rgba8Unorm;
        let format = |format| {
            if format == oag_gpu::formats::VELOCITY_FORMAT {
                format
            } else if state.encoded {
                // The scene target that stores encoded values: 8-bit or float, as the player
                // sets it.
                oag_gpu::formats::scene_format(
                    oag_display::scene_store::SceneStore::Encoded,
                    self.eight_bit_scene,
                )
            } else if format == recorded && (state.multisampled || state.window) {
                self.format
            } else {
                format
            }
        };
        let streamed = crate::mesh_render::vertex_layout::streamed_attributes();
        let texcoords = if state.streamed {
            crate::mesh_render::Texcoords::Streamed
        } else {
            crate::mesh_render::Texcoords::Interleaved
        };
        let targets: Vec<_> = state
            .targets
            .iter()
            .map(|target| {
                let mut target = target.clone();
                target.format = format(target.format);
                Some(target)
            })
            .collect();
        let constants: Vec<(&'static str, f64)> = description
            .constants
            .iter()
            .filter(|(name, _)| self.simplified_lighting || *name != "simplified_lighting")
            .map(|(name, value)| match *name {
                "aniso_max" => (*name, f64::from(self.anisotropy.clamp())),
                _ => (*name, *value),
            })
            .collect();
        Request {
            device,
            layout,
            label: "mesh",
            shader,
            vertex_entry: description.vertex_entry,
            vertex_buffers: &crate::mesh_render::vertex_layout::buffers(texcoords, &streamed),
            fragment_entry: description.fragment_entry,
            targets: &targets,
            primitive: wgpu::PrimitiveState {
                cull_mode: state.culled.then_some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: state.depth.map(|(write, compare)| wgpu::DepthStencilState {
                format: crate::mesh_render::DEPTH_FORMAT,
                depth_write_enabled: Some(write),
                depth_compare: Some(compare),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: if state.multisampled { self.samples } else { 1 },
                ..Default::default()
            },
            constants: &constants,
        }
        .owned()
    }
}

/// A title's recorded pipelines and the circuits whose races asked for each.
///
/// A file starts with a `circuits` line naming each circuit, tab-separated, then a `state` line for
/// every distinct [`Description`] without its overrides and an `override` line for every distinct
/// `name=value`. Every other line that is not a `#` comment is a pipeline: the hexadecimal set of
/// circuits (bit `n` for the `n`th name), the hexadecimal set of [`Variant`]s under which they
/// ask for it (bit [`Variant::index`]), and which state and overrides it has, by position. A
/// pipeline takes several lines where circuits ask for it under different variants.
///
/// A race of another kind on the same circuit (a Zone race, a PS2 pressing's) is recorded under its
/// own name, the circuit's with a mark such as `#zone` behind it: its pipelines differ. The marks
/// are the recorder's and the caller's; `""` is a race of the title's own kind.
#[derive(Debug, Default)]
pub struct Recording {
    circuits: Vec<String>,
    pipelines: Vec<(u128, u16, Description)>,
    /// Lines this build's shader cannot be asked for: the recording is older than the shader.
    pub stale: usize,
}

impl Recording {
    /// The name the pipelines one craft asks for and another does not are filed under, a race's
    /// kind behind it. They are asked for on every circuit.
    pub const CRAFT: &'static str = "*craft";

    /// Reads a recorded file. A line that does not parse is counted as [`Self::stale`].
    #[must_use]
    pub fn parse(text: &str) -> Self {
        let mut recording = Self::default();
        let (mut states, mut overrides) = (Vec::new(), Vec::new());
        for line in text.lines() {
            if line.is_empty() || line.starts_with("# ") {
                continue;
            }
            match line.split_once('\t') {
                Some(("circuits", names)) => {
                    recording.circuits = names.split('\t').map(str::to_string).collect();
                }
                Some(("state", state)) => states.push(state),
                Some(("override", pair)) => overrides.push(pair),
                Some((circuits, pipeline)) => {
                    match Self::pipeline(circuits, pipeline, &states, &overrides) {
                        Some(pipeline) => recording.pipelines.push(pipeline),
                        None => recording.stale += 1,
                    }
                }
                None => recording.stale += 1,
            }
        }
        recording
    }

    fn pipeline(
        circuits: &str,
        pipeline: &str,
        states: &[&str],
        overrides: &[&str],
    ) -> Option<(u128, u16, Description)> {
        let (variants, pipeline) = pipeline.split_once('\t')?;
        let (state, chosen) = pipeline.split_once('\t')?;
        let state = states.get(state.parse::<usize>().ok()?)?;
        let chosen: Vec<&str> = chosen
            .split_whitespace()
            .map(|at| overrides.get(at.parse::<usize>().ok()?).copied())
            .collect::<Option<_>>()?;
        let description = Description::parse(&format!("{state}\t{}", chosen.join(" ")))?;
        Some((
            u128::from_str_radix(circuits, 16).ok()?,
            u16::from_str_radix(variants, 16).ok()?,
            description,
        ))
    }

    /// The circuits recorded.
    #[must_use]
    pub fn circuits(&self) -> &[String] {
        &self.circuits
    }

    /// Every pipeline `variant` asks for, once each, with the circuits that ask for it.
    fn asked_under(&self, variant: Variant) -> Vec<(u128, &Description)> {
        let bit = variant.index();
        let mut all: Vec<(u128, &Description)> = Vec::new();
        for (set, variants, description) in &self.pipelines {
            if variants >> bit & 1 == 0 {
                continue;
            }
            match all.iter_mut().find(|(_, held)| *held == description) {
                Some((circuits, _)) => *circuits |= set,
                None => all.push((*set, description)),
            }
        }
        all
    }

    /// The pipelines at least half of the recorded races of `kind` ask for under `variant`: worth
    /// compiling before a circuit is chosen.
    #[must_use]
    pub fn common(&self, kind: &str, variant: Variant) -> Vec<Description> {
        self.shared(kind, variant, |asked, races| asked * 2 >= races)
    }

    /// The pipelines of `kind` whose number of recorded races asking, of how many there are,
    /// passes `enough`.
    fn shared(
        &self,
        kind: &str,
        variant: Variant,
        enough: impl Fn(u32, u32) -> bool,
    ) -> Vec<Description> {
        let of_kind = self.circuits.iter().enumerate().fold(0, |set, (at, name)| {
            if !name.starts_with(Self::CRAFT)
                && name.find('#').map_or("", |mark| &name[mark..]) == kind
            {
                set | 1u128 << at
            } else {
                set
            }
        });
        self.asked_under(variant)
            .into_iter()
            .filter(|(set, _)| {
                let asked = (set & of_kind).count_ones();
                asked > 0 && enough(asked, of_kind.count_ones())
            })
            .map(|(_, description)| description.clone())
            .collect()
    }

    /// The lines of `asked` ([`finish`]) a race of `kind` on `circuit` under `variant` would find
    /// unprepared: a recording that is out of date. The binding-array variant and the groups count
    /// as one, since a scene asks for the same set of either.
    #[must_use]
    pub fn missing<'a>(
        &self,
        kind: &str,
        circuit: &str,
        variant: Variant,
        asked: &'a [String],
    ) -> Vec<&'a str> {
        let held = self.for_race(kind, Some(circuit), None, variant);
        let is_held = |line: &str| {
            Description::parse(line).is_some_and(|asked| held.iter().any(|held| held.is_as(&asked)))
        };
        asked
            .iter()
            .map(String::as_str)
            .filter(|line| !is_held(line))
            .collect()
    }

    /// What to compile for the next race of `kind` under `variant`, first things first: a confirmed
    /// `circuit`'s own, what every recorded race asks for, the circuit it is likely to be on
    /// (`guess`) while none is confirmed, the rest of the common set, and what one craft asks for
    /// and another does not.
    #[must_use]
    pub fn for_race(
        &self,
        kind: &str,
        circuit: Option<&str>,
        guess: Option<&str>,
        variant: Variant,
    ) -> Vec<Description> {
        let own =
            |name: Option<&str>| name.map_or_else(Vec::new, |name| self.of_circuit(name, variant));
        let guess = guess.filter(|_| circuit.is_none());
        let craft = format!("{}{kind}", Self::CRAFT);
        let mut list: Vec<Description> = Vec::new();
        for next in own(circuit)
            .into_iter()
            .chain(self.shared(kind, variant, |asked, races| asked == races))
            .chain(own(guess))
            .chain(self.common(kind, variant))
            .chain(own(Some(&craft)))
        {
            if !list.contains(&next) {
                list.push(next);
            }
        }
        list
    }

    /// Every pipeline a race on `circuit` ([`circuit_name`]) asks for under `variant`; empty for
    /// one never recorded.
    #[must_use]
    pub fn of_circuit(&self, circuit: &str, variant: Variant) -> Vec<Description> {
        let Some(at) = self.circuits.iter().position(|name| name == circuit) else {
            return Vec::new();
        };
        self.asked_under(variant)
            .into_iter()
            .filter(|(set, _)| set >> at & 1 == 1)
            .map(|(_, description)| description.clone())
            .collect()
    }
}

/// The name a recording knows the race of `kind` on the circuit file `entry` by: the directory
/// its files are in, so a circuit driven backwards is the same one.
#[must_use]
pub fn circuit_name(entry: &str, kind: &str) -> String {
    let mut parts = entry.rsplit(['/', '\\']);
    let file = parts.next().unwrap_or(entry);
    let mut name = parts.next().unwrap_or(file).to_ascii_lowercase();
    name.push_str(kind);
    name
}

/// The lines of a recording being made.
static LINES: std::sync::Mutex<Option<Vec<String>>> = std::sync::Mutex::new(None);
/// Whether [`start`] was called, so a race that records nothing pays one relaxed load a request.
static ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Starts writing down every pipeline a scene's build asks for, for [`finish`].
pub fn start() {
    *LINES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Vec::new());
    ON.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// The lines asked for since [`start`], each once, in the order they were first asked for.
#[must_use]
pub fn finish() -> Vec<String> {
    ON.store(false, std::sync::atomic::Ordering::Relaxed);
    LINES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take()
        .unwrap_or_default()
}

pub(super) fn note(request: &Request<'_>, bindless: bool, window: bool) {
    if !ON.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    let Some(line) = Description::of(request, bindless, window).and_then(|asked| asked.text())
    else {
        log::warn!(
            "pipeline recording: {} cannot be written down, so no menu compiles it",
            request.label
        );
        return;
    };
    if let Some(lines) = LINES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .as_mut()
        && !lines.contains(&line)
    {
        lines.push(line);
    }
}

#[cfg(test)]
pub(super) mod tests;
