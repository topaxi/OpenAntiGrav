//! The weapon pads' light-bar colour, per pad: HD's pads, which are a model of their own
//! ([`Drawable::glow_weapon_pads`]), and 2048's and Omega's, which are part of their circuit
//! ([`Drawable::glow_pad_bars`]).

use super::*;
use oag_mesh_render::mesh_render::encode;

/// Each weapon pad's place in its colour cycle, plus the race clock it was last advanced at.
#[derive(Default)]
pub(super) struct PadGlow {
    /// Keyframes into the cycle, one per pad.
    pub(super) position: Vec<f32>,
    /// The `seconds` of the last advance, so the next one adds only the gap.
    pub(super) last: Option<f32>,
    /// [`Drawable::glow_pad_bars`]' rows as last written, so a second view of the same frame
    /// writes nothing.
    written: Vec<[f32; 4]>,
    /// [`Drawable::glow_pad_bars`]' working rows and each pad's colour this frame, kept so a
    /// frame allocates nothing.
    rows: Vec<[f32; 4]>,
    stepped: Vec<Option<[f32; 3]>>,
}

impl PadGlow {
    /// The clock's gap since the last call, which this one records, at most `0.1` s and at
    /// least `floor`.
    ///
    /// The first call covers the clock from zero: every pad is ready from the start of the
    /// race, so a capture taken after N ticks sits N ticks into its cycle rather than on its
    /// starting key.
    fn gap(&mut self, seconds: f32, floor: f32) -> f32 {
        let gap = self
            .last
            .map_or(seconds.max(0.0), |last| (seconds - last).clamp(floor, 0.1));
        self.last = Some(seconds);
        gap
    }

    /// Gives `pads` positions, pad `i` on keyframe `i % keys`, unless they are already held.
    fn seed(&mut self, pads: usize, keys: usize) {
        if self.position.len() != pads {
            self.position = (0..pads).map(|i| (i % keys.max(1)) as f32).collect();
        }
    }
}

impl Drawable {
    /// Forgets each pad's place in the colour cycle and the clock it was advanced at, so the
    /// next call seeds and advances as a drawable just built does.
    pub(crate) fn forget_pad_glow(&self) {
        *super::lock(&self.pad_glow) = PadGlow::default();
    }

    /// The clock of the last advance and how many pads hold a place.
    #[cfg(test)]
    pub(crate) fn pad_glow_held(&self) -> (Option<f32>, usize) {
        let state = super::lock(&self.pad_glow);
        (state.last, state.position.len())
    }

    /// Each [`mesh::Model::pad_bars`] entry's colour as last written.
    #[cfg(test)]
    pub(crate) fn pad_bar_colours(&self) -> Vec<[f32; 3]> {
        let state = super::lock(&self.pad_glow);
        state.written.iter().map(|r| [r[0], r[1], r[2]]).collect()
    }

    /// The pad bar entries of the model drawn.
    #[cfg(test)]
    pub(crate) fn pad_bars(&self) -> &[mesh::rcs::psp2::circuit_pads::PadBar] {
        &self.model.pad_bars
    }

    /// Retints each HD weapon pad's light bars from that pad's own cycle - the
    /// colour `WeaponPad_UpdateRefreshTimer` hands the fragment program's
    /// inline constant, see [`oag_title::weapon_pad`].
    ///
    /// `ready[i]` pairs with this drawable's `i`-th
    /// [`mesh::Model::node_vertex_ranges`] entry, as
    /// [`Self::tint_weapon_pads`]' own does. A ready pad's position advances by
    /// the race clock's gap at `cycle.keys_per_second`; a cooling pad's does
    /// not move and it shows `cycle.cooling`, the original's two branches.
    ///
    /// **A pad's starting position is chosen, not measured**: the original
    /// seeds it from the pad object's heap address modulo six, which this
    /// project has no counterpart for, so pad `i` starts on keyframe
    /// `i % 6`. Only the cycle's shape and rate are the original's.
    ///
    /// The values pass through unclamped (the red channel reaches `2.0`), as
    /// the program's own constant does. A no-op unless every pad node carries
    /// its own glow entry, which `mesh::rcs::build_weapon_pads` gives it.
    pub(crate) fn glow_weapon_pads(
        &self,
        queue: &dyn oag_gpu::writes::Writes,
        seconds: f32,
        cycle: &oag_title::weapon_pad::Cycle,
        ready: &[bool],
    ) {
        let mut state = super::lock(&self.pad_glow);
        state.seed(self.model.node_vertex_ranges.len(), cycle.keyframes.len());
        let gap = state.gap(seconds, 0.0);
        let mut table = mesh_render::Emissives::of(&self.model);
        for (i, range) in self.model.node_vertex_ranges.iter().enumerate() {
            if range.is_empty() {
                continue;
            }
            let Some(vertex) = self.model.vertices.get(range.start as usize) else {
                continue;
            };
            let entry = mesh::slots::material_index(vertex.slots) as usize;
            if entry == 0 || entry >= table.tint_offset.len() {
                continue;
            }
            // A copy borrowed for a classed pad names its class and takes that class's colour,
            // dark while it cools down; a disc pad names none.
            let own = entry
                .checked_sub(1)
                .and_then(|at| self.model.materials.get(at))
                .and_then(|m| m.pad_bars)
                .filter(|&class| class != oag_vex::pads::PadClass::Other);
            let is_ready = ready.get(i).copied().unwrap_or(true);
            let (position, colour) = match own {
                // Dark as 2048's and Omega's are when taken, not Pulse's grey.
                Some(class) => (
                    state.position[i],
                    if is_ready {
                        super::pad_tint::pad_colour(class, seconds, true)
                    } else {
                        oag_title::weapon_pad::ClassCycles::LINEAGE
                            .offensive
                            .cooling
                    },
                ),
                None => cycle.step(state.position[i], is_ready, gap),
            };
            state.position[i] = position;
            table.tint_offset[entry][..3].copy_from_slice(&colour);
            #[cfg(test)]
            {
                state.written.truncate(i);
                state.written.push([colour[0], colour[1], colour[2], 0.0]);
            }
        }
        queue.write_buffer(
            &self.emissive,
            self.offsets.emissive,
            bytemuck::bytes_of(&table),
        );
    }

    /// Retints the light bars of each of a 2048 or Omega circuit's weapon pads from that pad's
    /// own cycle, the table of its class, in one write over the pads' consecutive glow entries.
    ///
    /// `ready` runs over the race's armed pads, which each `mesh::Model::pad_bars` entry names.
    /// The start phase is chosen as [`Self::glow_weapon_pads`]' is, by the pad's authored place,
    /// so a set the race leaves out shifts no other pad's.
    pub(crate) fn glow_pad_bars(
        &self,
        queue: &dyn oag_gpu::writes::Writes,
        seconds: f32,
        classes: &oag_title::weapon_pad::ClassCycles,
        ready: &[bool],
    ) {
        let bars = &self.model.pad_bars;
        let Some(first) = bars.first().map(|bar| bar.slot) else {
            return;
        };
        let cycles = classes.in_order();
        let mut state = super::lock(&self.pad_glow);
        let pads = bars
            .iter()
            .filter_map(|bar| bar.trigger)
            .map(|trigger| trigger.authored as usize + 1)
            .max()
            .unwrap_or(0);
        // The three tables are one length (`ClassCycles::LINEAGE`), so one seed serves them.
        state.seed(pads, cycles[0].keyframes.len());
        // No floor: a clock that goes back (a replay seek, the photo camera) rewinds the
        // ready pads with it.
        let gap = state.gap(seconds, f32::MIN);
        let PadGlow {
            position,
            written,
            rows,
            stepped,
            ..
        } = &mut *state;
        rows.clear();
        // A pad drawn on two materials has two entries and steps once.
        stepped.clear();
        stepped.resize(pads, None);
        for bar in bars {
            let Some(entry) = self.model.materials.get(bar.slot as usize - 1) else {
                return;
            };
            let cycle = entry
                .pad_bars
                .map_or(cycles[2], |class| cycles[class as usize]);
            let colour = match bar.trigger {
                Some(trigger) => {
                    let at = trigger.authored as usize;
                    match stepped[at] {
                        Some(colour) => colour,
                        None => {
                            let (next, colour) = cycle.step(
                                position[at],
                                ready.get(trigger.armed as usize).copied().unwrap_or(true),
                                gap,
                            );
                            position[at] = next;
                            stepped[at] = Some(colour);
                            colour
                        }
                    }
                }
                None => cycle.colour(seconds.max(0.0) * cycle.keys_per_second),
            };
            rows.push(encode::live_row(colour, encode::row(entry).offset));
        }
        if rows != written {
            queue.write_buffer(
                &self.emissive,
                self.offsets.emissive + u64::from(first) * std::mem::size_of::<[f32; 4]>() as u64,
                bytemuck::cast_slice(rows),
            );
            std::mem::swap(rows, written);
        }
    }
}
