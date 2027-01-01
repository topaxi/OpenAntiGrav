//! One pack's geometry and textures, loaded for drawing.

use oag_console_pack as pack;

use crate::gpu;
use crate::moving::Moving;
use oag_core::math::{Mat3, Mat4, Vec3};

/// One past the largest billboard slot.
pub const SLOTS: usize = 9;

/// The card each slot's quads sample, where one is loaded.
pub type Textures<'a> = [Option<&'a mut gpu::Texture>; SLOTS];

pub struct Scene {
    pub draws: Vec<pack::Draw>,
    materials: Vec<pack::Material>,
    linear: Vec<gpu::Texture>,
    video: Vec<Option<gpu::Texture>>,
    vertices: gpu::Linear,
    indices: gpu::Linear,
    placed: Vec<(usize, usize)>,
    moving: Option<Moving>,
    /// Each weapon pad's colour now; with none the pads are not drawn.
    pub pad_colours: Vec<[f32; 3]>,
    /// A colour and alpha in place of the vertices', for a model drawn in one tint.
    pub tint: Option<[f32; 4]>,
    /// A hull overlay: the draws are added over fragments their own vertices have already
    /// drawn, and every draw samples this texture in place of its own.
    pub over: Option<u16>,
    /// A craft's normals, and where each draw's stand in them.
    normals: Option<(gpu::Linear, Vec<usize>)>,
    /// Where an extra pass's model stands on screen, so its environment map follows it.
    pub environment: Mat4,
    /// The extra pass's two lights in the world; `None` is the camera's X and Y, a cup's.
    pub lights: Option<[Vec3; 2]>,
    flaps: [pack::craft::Flap; 2],
    /// Each draw's bounds as packed: a hung one's are in its node's space.
    packed: Vec<([f32; 3], f32)>,
}

impl Scene {
    pub fn load(circuit: &pack::Pack<'_>) -> Result<Self, &'static str> {
        Self::load_into(circuit, true)
    }

    /// The draws' vertices, one after another, for what moves them in place.
    pub fn vertices(&mut self) -> &mut gpu::Linear {
        &mut self.vertices
    }

    /// [`Scene::load`] with every texture in linear memory: filling video memory needs the
    /// GPU idle ([`gpu::Gpu::loading`]), which a load between presses does not give.
    pub fn load_linear(circuit: &pack::Pack<'_>) -> Result<Self, &'static str> {
        Self::load_into(circuit, false)
    }

    /// Every texture held at its edge: for a model that scrolls one in from outside.
    pub fn clamp_textures(&mut self) {
        for texture in self
            .linear
            .iter_mut()
            .chain(self.video.iter_mut().flatten())
        {
            texture.clamp();
        }
    }

    fn load_into(circuit: &pack::Pack<'_>, vram: bool) -> Result<Self, &'static str> {
        let linear = circuit
            .pica
            .textures
            .iter()
            .map(|source| gpu::Texture::new(source, false).ok_or("out of memory for textures"))
            .collect::<Result<Vec<_>, _>>()?;
        let video = circuit
            .pica
            .textures
            .iter()
            .map(|source| vram.then(|| gpu::Texture::new(source, true)).flatten())
            .collect();
        let (mut vertices, mut indices) = (Vec::new(), Vec::new());
        let mut placed = Vec::new();
        for geometry in &circuit.pica.geometry {
            placed.push((vertices.len(), indices.len()));
            vertices.extend_from_slice(geometry.vertices);
            indices.extend_from_slice(geometry.indices);
        }
        Ok(Self {
            draws: circuit.draws.clone(),
            materials: circuit.materials.clone(),
            linear,
            video,
            vertices: gpu::Linear::copy_of(&vertices).ok_or("out of memory for vertices")?,
            indices: gpu::Linear::copy_of(&indices).ok_or("out of memory for indices")?,
            placed,
            moving: None,
            pad_colours: Vec::new(),
            tint: None,
            over: None,
            normals: None,
            environment: Mat4::IDENTITY,
            lights: None,
            flaps: Default::default(),
            packed: circuit.draws.iter().map(|d| (d.centre, d.radius)).collect(),
        })
    }

    pub fn moving(&self) -> Option<&Moving> {
        self.moving.as_ref()
    }

    /// A hull pack's `.craft` sidecar (`oag_console_pack::craft`).
    pub fn set_craft(&mut self, bytes: &[u8]) -> Result<(), String> {
        let craft = pack::craft::read(bytes).ok_or("the .craft file does not read")?;
        let mut at = 0;
        let placed = self
            .draws
            .iter()
            .map(|draw| {
                let from = at;
                at += draw.vertices as usize * 4;
                from
            })
            .collect();
        if at != craft.normals.len() {
            return Err("the .craft file is not this craft's".into());
        }
        let normals = gpu::Linear::copy_of(craft.normals).ok_or("out of memory for normals")?;
        self.normals = Some((normals, placed));
        self.flaps = craft.flaps;
        Ok(())
    }

    pub fn has_normals(&self) -> bool {
        self.normals.is_some()
    }

    /// The airbrake flaps, left then right.
    pub fn flaps(&self) -> &[pack::craft::Flap; 2] {
        &self.flaps
    }

    pub fn set_moving(&mut self, moving: Moving) {
        self.moving = Some(moving);
    }

    /// The texture track of what moves in this scene, `None` where nothing scrolls.
    pub fn track(&self) -> Option<&oag_vex::vex::TexTransform> {
        self.moving.as_ref().and_then(Moving::track)
    }

    /// Puts `which`, blended draws, in the order `view` sees them ([`Moving::order`]).
    pub fn order_blended(&self, which: &mut [usize], view: &Mat4) {
        if let Some(moving) = &self.moving {
            let row = view.row(2);
            moving.order(which, (-row).to_array());
        }
    }

    pub fn is_hidden(&self, draw: usize) -> bool {
        self.moving.as_ref().is_some_and(|m| m.is_hidden(draw))
    }

    /// Places what moves at `seconds`, and the bounds of the draws that hang on it.
    pub fn animate(&mut self, seconds: f32) {
        let Some(moving) = &mut self.moving else {
            return;
        };
        moving.at(seconds);
        let hung = moving.hung.iter().zip(&self.packed);
        for (draw, (&(node, _), &(centre, radius))) in self.draws.iter_mut().zip(hung) {
            let Some(world) = usize::from(node).checked_sub(1) else {
                continue;
            };
            let Some(world) = moving.worlds.get(world) else {
                continue;
            };
            draw.centre = world.transform_point3(centre.into()).to_array();
            let stretch = [world.x_axis, world.y_axis, world.z_axis]
                .map(|axis| axis.truncate().length())
                .into_iter()
                .fold(0.0, f32::max);
            draw.radius = radius * stretch;
        }
    }

    /// The pack as a sky: every draw, none writing depth.
    pub fn draw_sky(&mut self, screen: &mut gpu::Gpu) {
        screen.behind(true);
        for draw in &mut self.draws {
            draw.writes_depth = false;
        }
        let all: Vec<usize> = (0..self.draws.len()).collect();
        self.draw(screen, &all);
        screen.behind(false);
    }

    /// Whether `draw` is an extra pass's, which reads its texture by environment mapping.
    pub fn is_environment(&self, draw: usize) -> bool {
        let material = self.draws[draw].material;
        self.materials[usize::from(material)].surface == pack::Surface::Environment
    }

    /// Draws `which` through the matrix already set.
    pub fn draw(&mut self, screen: &mut gpu::Gpu, which: &[usize]) {
        self.submit(screen, which, None, &mut Textures::default());
    }

    /// Draws `which` where they stand now: `rows` gives the matrix for a model matrix, and
    /// is left set to the identity's.
    pub fn draw_moving(
        &mut self,
        screen: &mut gpu::Gpu,
        which: &[usize],
        rows: &dyn Fn(Mat4) -> [[f32; 4]; 4],
        cards: &mut Textures<'_>,
    ) {
        self.submit(screen, which, Some(rows), cards);
    }

    fn submit(
        &mut self,
        screen: &mut gpu::Gpu,
        which: &[usize],
        rows: Option<&dyn Fn(Mat4) -> [[f32; 4]; 4]>,
        cards: &mut Textures<'_>,
    ) {
        const AS_PACKED: [f32; 4] = [1.0, 1.0, 0.0, 0.0];
        let mut state = None;
        let mut bound = None;
        // The node and the track whose uniforms are set; the caller's are for neither.
        let mut hung = (0, 0);
        let mut environment = false;
        let moving = self.moving.as_ref().zip(rows);
        for &i in which {
            let draw = &self.draws[i];
            if let Some((moving, rows)) = moving {
                let (node, track) = moving.hung[i];
                if node != hung.0 {
                    let at = usize::from(node).checked_sub(1);
                    let world = at.and_then(|n| moving.worlds.get(n));
                    screen.matrix(rows(world.copied().unwrap_or(Mat4::IDENTITY)));
                }
                if track != hung.1 {
                    let at = usize::from(track).checked_sub(1);
                    let uv = at.and_then(|t| moving.uv.get(t));
                    screen.uvmap(uv.copied().unwrap_or(AS_PACKED));
                }
                hung = (node, track);
            }
            if self.materials[usize::from(draw.material)].surface == pack::Surface::Environment {
                let node = self.moving.as_ref().and_then(|moving| {
                    let at = usize::from(moving.hung[i].0).checked_sub(1)?;
                    moving.worlds.get(at).copied()
                });
                let turn = Mat3::from_mat4(self.environment * node.unwrap_or(Mat4::IDENTITY));
                // The two lights, turned back into the vertices' own space.
                let axis = |light: Vec3| (turn.transpose() * light).normalize_or_zero().to_array();
                screen.environment(Some(self.lights.unwrap_or([Vec3::X, Vec3::Y]).map(axis)));
                environment = true;
            } else if environment {
                screen.environment(None);
                environment = false;
            }
            let wanted = (draw.material, draw.culled, draw.writes_depth);
            if state != Some(wanted) {
                state = Some(wanted);
                let material = &self.materials[usize::from(draw.material)];
                screen.material(material, draw.culled, draw.writes_depth);
                if self.over.is_some() {
                    screen.same_depth();
                }
            }
            let pad = self.moving.as_ref().and_then(|m| m.pad_of(i));
            let tint = pad.and_then(|pad| self.pad_colours.get(pad).copied());
            if pad.is_some() && tint.is_none() {
                continue;
            }
            // A draw that shows the card samples it instead of its own texture.
            let slot = self.moving.as_ref().and_then(|m| m.card_of(i));
            let card = slot.and_then(|slot| cards.get_mut(usize::from(slot))?.as_deref_mut());
            if let Some(card) = card {
                screen.texture(Some(card));
                bound = None;
            } else if let Some(colour) = self.tint {
                let at = usize::from(self.over.unwrap_or(draw.texture));
                let texture = match self.video.get_mut(at) {
                    Some(Some(texture)) => Some(texture),
                    _ => self.linear.get_mut(at),
                };
                screen.texture_coloured(texture, colour);
                bound = None;
            } else if tint.is_some() || bound != Some(draw.texture) {
                // A tinted draw leaves the unit set for itself alone.
                bound = tint.is_none().then_some(draw.texture);
                let at = usize::from(draw.texture);
                let texture = match self.video.get_mut(at) {
                    Some(Some(texture)) => Some(texture),
                    _ => self.linear.get_mut(at),
                };
                match tint {
                    Some(colour) => screen.texture_tinted(texture, colour),
                    None => screen.texture(texture),
                }
            }
            screen.draw(
                &self.vertices,
                self.placed[i].0,
                &self.indices,
                self.placed[i].1,
                draw.indices,
                self.normals.as_ref().map(|(at, placed)| (at, placed[i])),
            );
        }
        if environment {
            screen.environment(None);
        }
        if let Some((_, rows)) = moving {
            if hung.0 != 0 {
                screen.matrix(rows(Mat4::IDENTITY));
            }
            if hung.1 != 0 {
                screen.uvmap(AS_PACKED);
            }
        }
    }
}
