//! The circuit's motion: the engine's own animated nodes and texture transforms, rebuilt
//! from the pack's `.move` file and sampled on the race clock.

use oag_console_pack::moving as plain;
use oag_core::math::Mat4;
use oag_mesh::mesh::{AnimNode, Motion, compose_anim_nodes};
use oag_vex::vex;

pub struct Moving {
    /// For each draw: its node and its track, each the index plus one, 0 none.
    pub hung: Vec<(u16, u16)>,
    nodes: Vec<AnimNode>,
    tracks: Vec<vex::TexTransform>,
    /// Where each node stands now.
    pub worlds: Vec<Mat4>,
    /// Each track's texture coordinates now: scale, then offset, in the pack's flipped `t`.
    pub uv: Vec<[f32; 4]>,
    matrices: Vec<[f32; 16]>,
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
            nodes,
            tracks,
        })
    }

    /// Places every node and texture at `seconds`.
    pub fn at(&mut self, seconds: f32) {
        self.matrices.clear();
        compose_anim_nodes(&self.nodes, seconds, &|_| None, &mut self.matrices);
        self.worlds.clear();
        // A row-major matrix for row vectors is a column-major one for column vectors.
        self.worlds
            .extend(self.matrices.iter().map(Mat4::from_cols_array));
        self.uv.clear();
        self.uv.extend(self.tracks.iter().map(|track| {
            let ([su, sv], [u, v]) = track.sample(seconds);
            // The pack stores `1 - v`: `1 - (v sv + o) = (1 - v) sv + (1 - sv - o)`.
            [su, sv, u, 1.0 - sv - v]
        }));
    }
}
