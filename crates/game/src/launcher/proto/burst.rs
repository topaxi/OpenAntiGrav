//! What stands behind prototype B's buildings: an exploded drawing, flat shards and hairlines
//! flying out of one point on the ground line. All of it is generated here, once, on the art
//! worker.

use std::f32::consts::PI;
use std::fmt::Write as _;

use oag_hud::sprite::DecodedImage;
use oag_ui::frontend::Draw;

use super::kit::{self, Ink, Rect};

const KEY: &str = "proto:burst";
const SIZE: (f32, f32) = (2240.0, 1080.0);
/// The share of the drawing's width a window shows: the rest is for following the focus.
const SEEN: f32 = 0.86;
const HAIR: &str = "#b9b3d2";
/// The flat colours, and how many of thirty shards wear each; the others are outlines.
const FLATS: [(&str, u32); 5] = [
    ("#ffffff", 7),
    ("#d8cacd", 6),
    ("#c9dbe8", 5),
    ("#f2dfa6", 3),
    ("#eec3c4", 1),
];

/// The same shards every time.
struct Dice(u32);

impl Dice {
    /// From `low` to `high`.
    fn roll(&mut self, low: f32, high: f32) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        low + (high - low) * (self.0 >> 12) as f32 / (1 << 20) as f32
    }
}

fn svg() -> String {
    let (width, height) = SIZE;
    let mut dice = Dice(3);
    let mut out = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='{width}' height='{height}' \
         stroke='{HAIR}' stroke-linejoin='round' fill='none'>"
    );
    let at = |angle: f32, reach: f32| {
        // Wider than high, as the window is.
        [
            width / 2.0 + angle.cos() * reach * 1.25,
            height - angle.sin() * reach,
        ]
    };
    let path = |points: &[[f32; 2]]| {
        let mut d = String::from("M");
        for [x, y] in points {
            let _ = write!(d, "{x:.1} {y:.1} ");
        }
        d
    };
    const COUNT: usize = 74;
    for i in 0..COUNT {
        // Spread over the half circle, in an order that lets neighbours overlap either way.
        let turn = (i * 29 % COUNT) as f32 + dice.roll(0.0, 0.9);
        let angle = PI * (0.02 + 0.96 * turn / COUNT as f32);
        let near = dice.roll(230.0, 860.0);
        let far = near + dice.roll(120.0, 420.0);
        let half = dice.roll(0.008, 0.036);
        let skew = dice.roll(-70.0, 70.0);
        let front = [
            at(angle - half, near),
            at(angle - half, far - skew),
            at(angle + half * 0.4, far),
            at(angle + half, far + skew - 50.0),
            at(angle + half, near + skew * 0.4),
        ];
        // The lines it flew out along.
        for corner in [front[0], front[4]] {
            let start = at(angle, dice.roll(40.0, 160.0));
            let _ = write!(
                out,
                "<path d='{}' stroke-width='0.8'/>",
                path(&[start, corner])
            );
        }
        // Its far side, joined to the near one: a sheet with some thickness.
        let (dx, dy) = (dice.roll(-16.0, 16.0), dice.roll(6.0, 22.0));
        let back = front.map(|[x, y]| [x + dx, y + dy]);
        let mut pick = dice.roll(0.0, 30.0) as u32;
        let flat = FLATS.iter().find_map(|&(color, share)| {
            if pick < share {
                return Some(color);
            }
            pick -= share;
            None
        });
        let fill = flat.unwrap_or("none");
        let _ = write!(
            out,
            "<path d='{}Z' fill='{fill}' stroke-width='1'/>",
            path(&back)
        );
        for (a, b) in front.into_iter().zip(back) {
            let _ = write!(out, "<path d='{}' stroke-width='1'/>", path(&[a, b]));
        }
        let _ = write!(
            out,
            "<path d='{}Z' fill='{fill}' stroke-width='1.6'/>",
            path(&front)
        );
        // A dimension: a line along one side, a tick at each end.
        if i % 5 == 0 {
            let (a, b) = (at(angle + half * 1.6, near), at(angle + half * 1.6, far));
            let _ = write!(out, "<path d='{}' stroke-width='1'/>", path(&[a, b]));
            for reach in [near, far] {
                let tick = [at(angle + half * 1.3, reach), at(angle + half * 1.9, reach)];
                let _ = write!(out, "<path d='{}' stroke-width='2'/>", path(&tick));
            }
        }
    }
    out.push_str("</svg>");
    out
}

pub fn artwork() -> Option<DecodedImage> {
    let (width, height) = (SIZE.0 as u32, SIZE.1 as u32);
    kit::raster_color(KEY.to_string(), &svg(), width, height)
}

/// Draws it over `rect`, whose foot is the ground line. `follow` from 0 to 1 is where on the
/// line the focus is: the point everything flies out of leans that way.
pub fn draw(ink: &mut Ink, [x, y, w, h]: Rect, follow: f32) {
    let Some(placed) = ink.sheet.get(KEY) else {
        return;
    };
    let (pw, ph) = (placed.width as f32, placed.height as f32);
    let wide = (pw * SEEN).min((ph - 1.0) * w / h);
    let high = wide * h / w;
    let slack = pw * (1.0 - SEEN);
    let left = (pw - wide) / 2.0 + slack * (0.5 - follow.clamp(0.0, 1.0)) * 0.98;
    ink.out.push(Draw::Sprite {
        rect: [x, y, w, h],
        uv: [
            placed.x as f32 + left,
            placed.y as f32 + ph - high - 0.5,
            wide,
            high,
        ],
        color: [1.0; 4],
    });
}
