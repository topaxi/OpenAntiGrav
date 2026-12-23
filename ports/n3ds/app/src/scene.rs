//! One pack's geometry and textures, loaded for drawing.

use oag_console_pack as pack;

use crate::gpu;

pub struct Scene {
    pub draws: Vec<pack::Draw>,
    materials: Vec<pack::Material>,
    linear: Vec<gpu::Texture>,
    video: Vec<Option<gpu::Texture>>,
    vertices: gpu::Linear,
    indices: gpu::Linear,
    placed: Vec<(usize, usize)>,
}

impl Scene {
    pub fn load(circuit: &pack::Pack<'_>) -> Result<Self, &'static str> {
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
            .map(|source| gpu::Texture::new(source, true))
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
        })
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

    pub fn draw(&mut self, screen: &mut gpu::Gpu, which: &[usize]) {
        let mut state = None;
        let mut bound = None;
        for &i in which {
            let draw = &self.draws[i];
            let wanted = (draw.material, draw.culled, draw.writes_depth);
            if state != Some(wanted) {
                state = Some(wanted);
                let material = &self.materials[usize::from(draw.material)];
                screen.material(material, draw.culled, draw.writes_depth);
            }
            if bound != Some(draw.texture) {
                bound = Some(draw.texture);
                let at = usize::from(draw.texture);
                let texture = match self.video.get_mut(at) {
                    Some(Some(texture)) => Some(texture),
                    _ => self.linear.get_mut(at),
                };
                screen.texture(texture);
            }
            screen.draw(
                &self.vertices,
                self.placed[i].0,
                &self.indices,
                self.placed[i].1,
                draw.indices,
            );
        }
    }
}
