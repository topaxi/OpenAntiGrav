//! The circuit's motion: the engine's own animated nodes and texture transforms, rebuilt
//! from the pack's `.move` file and sampled on the race clock.

use oag_console_pack::moving as plain;
use oag_core::math::Mat4;
use oag_mesh::mesh::{AnimNode, Motion, compose_anim_nodes_where, flare_key};
use oag_vex::vex;

pub struct Moving {
    /// For each draw: its node and its track, each the index plus one, 0 none.
    pub hung: Vec<(u16, u16)>,
    nodes: Vec<AnimNode>,
    tracks: Vec<vex::TexTransform>,
    /// What a board leaves out by the clock, and the time it was last placed at.
    hidden: plain::Hidden,
    seconds: f32,
    queue: Vec<plain::Queue>,
    pads: Vec<(u16, u16)>,
    pub card: plain::Card,
    /// Where each node stands now.
    pub worlds: Vec<Mat4>,
    /// Each track's texture coordinates now: scale, then offset, in the pack's flipped `t`.
    pub uv: Vec<[f32; 4]>,
    matrices: Vec<[f32; 16]>,
    /// For each node, then each track: the sections of the draws that need it, a parent
    /// its children's too. Empty until [`Moving::hung_in`], and then every one is wanted.
    node_sections: Vec<u64>,
    track_sections: Vec<u64>,
}

fn channel(from: plain::Channel) -> vex::AnimChannel {
    vex::AnimChannel::new(from.times, from.values, from.w, from.wide)
}

fn keys(from: plain::Keys) -> vex::TexTransformTrack {
    vex::TexTransformTrack {
        times: from.times,
        values: from.values,
    }
}

impl Moving {
    pub fn read(bytes: &[u8], draws: usize) -> Result<Self, &'static str> {
        let from = plain::read(bytes).ok_or("the .move file does not read")?;
        if from.draws.len() != draws
            || from.queue.len() != draws
            || from.draws.iter().any(|&(node, track)| {
                usize::from(node) > from.nodes.len() || usize::from(track) > from.tracks.len()
            })
        {
            return Err("the .move file is another pack's");
        }
        let nodes = from
            .nodes
            .into_iter()
            .map(|node| AnimNode {
                transform: Motion::Vex(Box::new(vex::AnimTransform {
                    translation: channel(node.translation),
                    translation_quantum: node.quantum,
                    translation_base: node.base,
                    rotation: channel(node.rotation),
                    scale: channel(node.scale),
                    seconds_per_key: node.seconds_per_key,
                    flags: node.flags,
                    rate_denominator: node.rate_denominator,
                    loop_seconds: node.loop_seconds,
                    step: node.step,
                })),
                static_above: node.above,
                parent: node.parent.map(usize::from),
            })
            .collect();
        let tracks: Vec<_> = from
            .tracks
            .into_iter()
            .map(|track| vex::TexTransform {
                offset: keys(track.offset),
                scale: keys(track.scale),
                seconds_per_key: track.seconds_per_key,
                loop_seconds: track.loop_seconds,
                step: track.step,
            })
            .collect();
        Ok(Self {
            hung: from.draws,
            worlds: Vec::new(),
            uv: Vec::with_capacity(tracks.len()),
            matrices: Vec::new(),
            node_sections: Vec::new(),
            track_sections: Vec::new(),
            nodes,
            tracks,
            hidden: from.hidden,
            seconds: 0.0,
            queue: from.queue,
            card: from.card,
            pads: from.pads,
        })
    }

    /// The first texture track the file carries.
    pub fn track(&self) -> Option<&vex::TexTransform> {
        self.tracks.first()
    }

    /// Takes the sections each draw is in, so that [`Moving::at`] can leave out what no
    /// draw in sight hangs on.
    pub fn hung_in(&mut self, draws: impl Iterator<Item = u64>) {
        self.node_sections = vec![0; self.nodes.len()];
        self.track_sections = vec![0; self.tracks.len()];
        for (&(node, track), sections) in self.hung.iter().zip(draws) {
            if let Some(mask) = usize::from(node)
                .checked_sub(1)
                .and_then(|at| self.node_sections.get_mut(at))
            {
                *mask |= sections;
            }
            if let Some(mask) = usize::from(track)
                .checked_sub(1)
                .and_then(|at| self.track_sections.get_mut(at))
            {
                *mask |= sections;
            }
        }
        // A parent precedes its children.
        for at in (0..self.nodes.len()).rev() {
            if let Some(parent) = self.nodes[at].parent {
                self.node_sections[parent] |= self.node_sections[at];
            }
        }
    }

    /// Places every node and texture at `seconds`.
    pub fn at(&mut self, seconds: f32) {
        self.at_in(seconds, u64::MAX);
    }

    /// Whether `draw` is left out at the time last placed.
    pub fn is_hidden(&self, draw: usize) -> bool {
        let hidden = &self.hidden;
        let set = if self.seconds < hidden.from || hidden.frames.is_empty() {
            &hidden.before
        } else {
            let frame = (self.seconds * 60.0).round() as u32;
            let at = frame.saturating_sub(hidden.first_frame) as usize;
            &hidden.frames[at.min(hidden.frames.len() - 1)]
        };
        set.iter().any(|&i| usize::from(i) == draw)
    }

    /// Puts blended draws in the original's order for this view, far to near: the engine's
    /// own queue key (`oag_mesh`'s `Model::blended_order`), ties in the pack's order.
    /// `plane` gives a point's distance in front of the eye.
    pub fn order(&self, which: &mut [usize], plane: [f32; 4]) {
        which.sort_by_key(|&i| {
            let queue = &self.queue[i];
            queue
                .depth_point
                .map_or(queue.layer, |point| flare_key(plane, point))
        });
    }

    /// The weapon pad `draw` is part of.
    pub fn pad_of(&self, draw: usize) -> Option<usize> {
        let at = self.pads.iter().find(|&&(i, _)| usize::from(i) == draw)?;
        Some(usize::from(at.1))
    }

    /// The slot whose card `draw` shows.
    pub fn card_of(&self, draw: usize) -> Option<u16> {
        let at = self.card.draws.iter().find(|&&(i, _)| usize::from(i) == draw)?;
        Some(at.1)
    }

    /// Whether nothing moves: every time draws the same picture.
    pub fn is_still(&self) -> bool {
        self.nodes.is_empty() && self.tracks.is_empty()
    }

    /// Places the nodes and textures the sections `in_sight` need at `seconds`; the others
    /// are left as the identity.
    pub fn at_in(&mut self, seconds: f32, in_sight: u64) {
        self.seconds = seconds;
        let wanted =
            |sections: &[u64], at: usize| sections.get(at).is_none_or(|&mask| mask & in_sight != 0);
        self.matrices.clear();
        compose_anim_nodes_where(
            &self.nodes,
            seconds,
            &|_| None,
            |node| wanted(&self.node_sections, node),
            &mut self.matrices,
        );
        self.worlds.clear();
        // A row-major matrix for row vectors is a column-major one for column vectors.
        self.worlds
            .extend(self.matrices.iter().map(Mat4::from_cols_array));
        self.uv.clear();
        let track_sections = &self.track_sections;
        self.uv
            .extend(self.tracks.iter().enumerate().map(|(at, track)| {
                if !wanted(track_sections, at) {
                    return [1.0, 1.0, 0.0, 0.0];
                }
                let ([su, sv], [u, v]) = track.sample(seconds);
                // The pack stores `1 - v`: `1 - (v sv + o) = (1 - v) sv + (1 - sv - o)`.
                [su, sv, u, 1.0 - sv - v]
            }));
    }
}
