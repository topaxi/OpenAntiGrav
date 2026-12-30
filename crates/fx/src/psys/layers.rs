//! Gathering a frame's particle geometry, by layer: the additive and alpha-over lists
//! the pass draws and the underlay that draws before the alpha-over one
//! ([`super::EmitterSpec::under_alpha`]).

use oag_core::math::Vec3;
use oag_mesh::mesh::GpuVertex;

use super::{
    Blend, Cull, Effect, EmitterSpec, Instance, Kept, Particle, Playing, Quad, Render, Sink, Stage,
    System, billboard, channel_sample, guard, near, streak,
};

impl System {
    /// This frame's geometry, split by blend class: `(additive, alpha_over)`,
    /// the two GE configurations the original's state selector switches
    /// between. `right` and `up` come from the camera; streaks follow the
    /// streak-quad builder at `0x08916820`.
    #[must_use]
    pub fn vertices(
        &self,
        effect: &Effect,
        right: Vec3,
        up: Vec3,
    ) -> (Vec<GpuVertex>, Vec<GpuVertex>) {
        let mut additive = Vec::new();
        let mut alpha_over = Vec::new();
        self.extend_vertices(
            &mut additive,
            &mut alpha_over,
            effect,
            right,
            up,
            Cull::NONE,
        );
        (additive, alpha_over)
    }

    /// The additive geometry of the emitters flagged [`EmitterSpec::under_alpha`], which
    /// [`Self::extend_vertices`] leaves out: drawn before the alpha-over layer.
    pub fn extend_underlay_vertices<S: Sink>(
        &self,
        out: &mut S,
        effect: &Effect,
        right: Vec3,
        up: Vec3,
        cull: Cull<'_>,
    ) {
        self.extend_layer(true, out, None, effect, right, up, cull);
    }

    /// [`Self::vertices`], appended to two lists the caller owns - the
    /// renderer's form (a returned pair per effect allocated 1.99 MB a frame
    /// with rockets in the air). `cull` is what the view knows that drops or
    /// reshapes a quad ([`Cull`]).
    pub fn extend_vertices<S: Sink>(
        &self,
        additive: &mut S,
        alpha_over: &mut S,
        effect: &Effect,
        right: Vec3,
        up: Vec3,
        cull: Cull<'_>,
    ) {
        self.extend_layer(false, additive, Some(alpha_over), effect, right, up, cull);
    }

    /// A particle's age and half size this frame: all a view cone needs to drop it.
    #[inline]
    fn extent(&self, spec: &EmitterSpec, particle: &Particle) -> (f32, f32) {
        let age = 1.0 - (particle.life / particle.max_life).clamp(0.0, 1.0);
        let half = spec.size_now(particle, age) * self.drawn_scale(spec, particle);
        (age, half)
    }

    /// A particle's alpha and palette colour at `age`.
    fn paint(&self, spec: &EmitterSpec, particle: &Particle, age: f32) -> (f32, [f32; 4]) {
        let alpha = channel_sample(
            &spec.alpha,
            spec.alpha_repeat.fold(age),
            particle.alpha_sample,
        ) / spec.colour_divisor;
        let colour = spec
            .colour_mode
            .colour(&spec.palette, age, particle.colour_index, self.light);
        (alpha, colour)
    }

    /// This frame's quads of the emitters a mod's shader draws, which [`Self::extend_vertices`]
    /// leaves out, each onto the list of its shader's place in `out`. Only a mod's file names
    /// a shader, and it can only name it on a billboard, so nothing else ever lands here.
    pub fn extend_shaded(
        &self,
        out: &mut Vec<(usize, Vec<GpuVertex>)>,
        effect: &Effect,
        right: Vec3,
        up: Vec3,
        cull: Cull<'_>,
    ) {
        let mut remaining = self.live;
        if remaining == 0 {
            return;
        }
        for particle in &self.particles {
            if !particle.alive() {
                continue;
            }
            remaining -= 1;
            let spec = &effect.emitters[usize::from(particle.spec)];
            if let Some(shader) = spec.shader {
                let (age, half) = self.extent(spec, particle);
                let (alpha, colour) = self.paint(spec, particle, age);
                if let Some((half, alpha)) =
                    near::apply(effect, spec, particle, cull.near, half, alpha)
                {
                    let rgb = [colour[0], colour[1], colour[2]];
                    let mut quad = billboard(spec, particle, age, half, right, up, rgb, alpha);
                    quad.shift = [particle.shift(); 4];
                    let place = usize::from(shader);
                    match out.iter_mut().find(|(at, _)| *at == place) {
                        Some((_, list)) => list.put(&quad, Kept::Both),
                        None => {
                            let mut list = Vec::new();
                            list.put(&quad, Kept::Both);
                            out.push((place, list));
                        }
                    }
                }
            }
            if remaining == 0 {
                break;
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn extend_layer<S: Sink>(
        &self,
        underlay: bool,
        additive: &mut S,
        mut alpha_over: Option<&mut S>,
        effect: &Effect,
        right: Vec3,
        up: Vec3,
        cull: Cull<'_>,
    ) {
        let mut remaining = self.live;
        if remaining == 0 || !self.in_sight(cull.seen) {
            return;
        }
        let full = |list: &S| cull.most.is_some_and(|most| list.quads() >= most);
        // A power, so kept from one particle of an emitter to its next.
        let mut gained = None;
        for particle in &self.particles {
            if full(additive) && alpha_over.as_deref().is_none_or(full) {
                break;
            }
            if !particle.alive() {
                continue;
            }
            remaining -= 1;
            let spec = &effect.emitters[usize::from(particle.spec)];
            if spec.shader.is_none()
                && spec.under_alpha == underlay
                && match spec.blend {
                    Blend::Additive => !full(additive),
                    Blend::AlphaOver => alpha_over.as_deref().is_some_and(|list| !full(list)),
                    Blend::Distort => false,
                }
            {
                let (age, half) = self.extent(spec, particle);
                let unseen = cull
                    .seen
                    .is_some_and(|cone| !cone.sees_particle(particle, half));
                if !unseen
                    && let (alpha, colour) = self.paint(spec, particle, age)
                    && let Some(alpha) = guard::depth_law(effect, spec, particle, cull.near, alpha)
                {
                    let gain = match gained {
                        Some((of, gain)) if of == particle.spec => gain,
                        _ => spec.streak.colour_gain(spec.colour_scale),
                    };
                    gained = Some((particle.spec, gain));
                    let rgb = [colour[0] * gain, colour[1] * gain, colour[2] * gain];
                    let out = match spec.blend {
                        Blend::Additive => &mut *additive,
                        Blend::AlphaOver => match alpha_over.as_deref_mut() {
                            Some(out) => out,
                            None => unreachable!("full above"),
                        },
                        Blend::Distort => unreachable!(),
                    };
                    let mut put = |quad: &Quad| {
                        let axes = (right, up);
                        if let Some(kept) = guard::kept(effect, spec, cull.near, axes, quad) {
                            out.put(quad, kept);
                        }
                    };
                    if let Render::Streak { .. } = spec.render {
                        let rgba = [rgb[0], rgb[1], rgb[2], alpha];
                        let mut quad =
                            streak::quad_of(spec, particle, half, rgba, (right, up), cull.guard);
                        if S::MOVES {
                            quad.shift = streak::moves(spec, particle, &quad.at);
                        }
                        put(&quad);
                    } else if let Some((half, alpha)) =
                        near::apply(effect, spec, particle, cull.near, half, alpha)
                    {
                        let mut quad = billboard(spec, particle, age, half, right, up, rgb, alpha);
                        if S::MOVES {
                            quad.shift = [particle.shift(); 4];
                        }
                        put(&quad);
                    }
                }
            }
            if remaining == 0 {
                break;
            }
        }
    }
}

impl Stage {
    /// The instances a view draws: all but `hidden`.
    pub(super) fn shown<'a>(&'a self, hidden: &'a [Playing]) -> impl Iterator<Item = &'a Instance> {
        self.instances
            .iter()
            .enumerate()
            .filter_map(|(index, instance)| {
                let left_out = hidden.iter().any(|playing| {
                    usize::from(playing.index) == index && playing.generation == instance.generation
                });
                (!left_out).then_some(instance)
            })
    }

    /// Every playing instance's geometry, split by blend class the same way
    /// [`System::vertices`] splits one.
    #[must_use]
    pub fn vertices(&self, right: Vec3, up: Vec3) -> (Vec<GpuVertex>, Vec<GpuVertex>) {
        let mut additive = Vec::new();
        let mut alpha_over = Vec::new();
        self.extend_vertices(&mut additive, &mut alpha_over, right, up, Cull::NONE);
        (additive, alpha_over)
    }

    /// [`Self::vertices`], appended to two lists the caller owns - the form
    /// the renderer uses, for the reason [`System::extend_vertices`] gives.
    pub fn extend_vertices<S: Sink>(
        &self,
        additive: &mut S,
        alpha_over: &mut S,
        right: Vec3,
        up: Vec3,
        cull: Cull<'_>,
    ) {
        for instance in self.shown(cull.hidden) {
            let Some(effect) = instance.effect.as_deref() else {
                continue;
            };
            instance
                .system
                .extend_vertices(additive, alpha_over, effect, right, up, cull);
        }
    }

    /// [`System::extend_shaded`] for every playing instance.
    pub fn extend_shaded(
        &self,
        out: &mut Vec<(usize, Vec<GpuVertex>)>,
        right: Vec3,
        up: Vec3,
        cull: Cull<'_>,
    ) {
        for instance in self.shown(cull.hidden) {
            let Some(effect) = instance.effect.as_deref() else {
                continue;
            };
            instance.system.extend_shaded(out, effect, right, up, cull);
        }
    }

    /// [`System::extend_underlay_vertices`] for every playing instance.
    pub fn extend_underlay_vertices<S: Sink>(
        &self,
        out: &mut S,
        right: Vec3,
        up: Vec3,
        cull: Cull<'_>,
    ) {
        let shown = self.shown(cull.hidden);
        for instance in shown.filter(|instance| instance.underlay) {
            let Some(effect) = instance.effect.as_deref() else {
                continue;
            };
            instance
                .system
                .extend_underlay_vertices(out, effect, right, up, cull);
        }
    }
}
