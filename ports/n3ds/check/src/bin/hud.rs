//! `hud <image> [ticks] [hold] [give=<weapon>]`: lays the HUD out at every tick of a race
//! flown by the autopilot (or with thrust held) as the console does, and again the plain way,
//! each draw by itself and the glow texel by texel. Stops at the first corner that differs.

use anyhow::{Result, anyhow};
use n3ds_drive::field::{Choice, Field};
use n3ds_drive::painter::{self, Fit, Page, Painter, Vertex, padded};
use n3ds_drive::replay::Pad;
use n3ds_drive::screens::{self, Overlay};
use n3ds_drive::ui::Screen;
use n3ds_drive::{Button, Input};
use oag_hud::Frame;
use oag_ui::quads::HudStretch;
use oag_ui::quads::triangles::Texture;

#[path = "../../../drive/tests/common/plain_glow.rs"]
mod plain_glow;

/// As the console's buffer.
const MOST: usize = 12_000;

/// A corner and what it is drawn with: what the GPU sees of it.
type Seen = (Page, bool, Vertex);

fn bytes_of(color: [f32; 4]) -> [u8; 4] {
    color.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8)
}

fn plain(field: &Field, frame: &Frame, overlay: Option<&Overlay>) -> Vec<Seen> {
    let hud = &field.hud;
    let mut style = HudStretch::default();
    style.take_hud_text(hud.art);
    let faces = painter::faces(hud);
    let mut lists: Vec<(&[_], usize)> = vec![
        (&frame.sprites, 0),
        (&frame.hud_text, 0),
        (&frame.small_text, 1),
        (&frame.default_text, 2),
        (&frame.skin_text, 3),
    ];
    if let Some(over) = overlay {
        lists.extend([(&over.rows[..], 2), (&over.large[..], 0)]);
    }
    let scale = (400.0 / hud.space.size.0).min(240.0 / hud.space.size.1);
    let left = (400.0 - hud.space.size.0 * scale) / 2.0;
    let top = (240.0 - hud.space.size.1 * scale) / 2.0;
    let place = |at: [f32; 2]| [left + at[0] * scale, top + at[1] * scale, 0.0];
    let mut seen = Vec::new();
    for (list, face) in lists {
        let mut screen = Screen::default();
        screen.list(list, faces[face], face, style);
        for run in &screen.triangles.runs {
            let sheet = run.texture == Texture::Sheet;
            let (wide, high) = if sheet {
                padded(hud.sheet.width, hud.sheet.height)
            } else {
                padded(faces[face].width, faces[face].height)
            };
            for vertex in &screen.triangles.vertices[run.vertices.clone()] {
                let page = if sheet {
                    Page::Sheet
                } else {
                    Page::Glyphs(face, bytes_of(vertex.border))
                };
                let uv = [vertex.uv[0] / wide as f32, 1.0 - vertex.uv[1] / high as f32];
                let color = bytes_of(vertex.color);
                let at = place(vertex.at);
                seen.push((page, run.additive, Vertex { at, uv, color }));
            }
        }
    }
    let glow = plain_glow::mesh(frame, &hud.sheet, hud.space.size);
    seen.extend(glow.iter().map(|corner| {
        let [r, g, b] = corner.color;
        let vertex = Vertex {
            at: place(corner.at),
            uv: [0.0; 2],
            color: [r, g, b, 0xff],
        };
        (Page::Glow, true, vertex)
    }));
    seen.truncate(MOST);
    seen
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [image, rest @ ..] = args.as_slice() else {
        return Err(anyhow!("usage: hud <image> [ticks] [hold] [give=<weapon>]"));
    };
    let mut field = Field::load(image, &Choice::default()).map_err(|e| anyhow!("{e}"))?;
    let ticks: u32 = rest.iter().find_map(|w| w.parse().ok()).unwrap_or(3000);
    let hold = rest.iter().any(|word| word == "hold");
    field.race.core.sim.set_autopilot(!hold);
    let give = rest.iter().find_map(|word| word.strip_prefix("give="));
    field.give = give.and_then(oag_tables::weapons::Weapon::from_type);
    let mut input = Input::default();
    let mut painter = Painter::default();
    let mut vertices = vec![Vertex::default(); MOST];
    let mut indices = vec![0_u16; MOST];
    let fit = Fit::of(field.hud.space.size, (400.0, 240.0));
    let (mut most, mut glowing) = (0, 0);
    for tick in 1..=ticks {
        let mut held = if hold { Button::Cross.bit() } else { 0 };
        // Every 5 seconds a pickup is absorbed, and halfway between fired.
        match tick % 300 {
            0 => held |= Button::Circle.bit(),
            150 => held |= Button::Square.bit(),
            _ => {}
        }
        field.tick(Pad { held, x: 0, y: 0, brake: false }.snapshot(&mut input));
        let results = field.race.core.results();
        let frame = match results {
            None => field.hud_frame().unwrap_or_default(),
            Some(_) => Frame::default(),
        };
        // The pause list now and then, its rows moving.
        let overlay = match results {
            Some(board) => Some(screens::result(&field.hud.strings, board, &field.teams)),
            None => {
                (tick % 100 < 8).then(|| screens::pause(&field.hud.strings, tick as usize / 2 % 3))
            }
        };
        let count = painter.lay(
            &field.hud,
            &frame,
            overlay.as_ref(),
            fit,
            &mut vertices,
            &mut indices,
        );
        let mut ours: Vec<Seen> = Vec::new();
        for run in painter.runs() {
            let of = run.first..run.first + run.count;
            let seen = |v: Vertex| (run.page, run.additive, v);
            match run.page {
                Page::Glow => ours.extend(
                    indices[of]
                        .iter()
                        .map(|&at| seen(vertices[usize::from(at)])),
                ),
                _ => ours.extend(vertices[of].iter().map(|&v| seen(v))),
            }
        }
        let want = plain(&field, &frame, overlay.as_ref());
        if ours != want {
            let at = ours.iter().zip(&want).position(|(a, b)| a != b);
            let of = at.map(|at| (ours[at], want[at]));
            return Err(anyhow!(
                "tick {tick}: {} vertices, {} plainly, first difference {at:?}: {of:?}",
                ours.len(),
                want.len()
            ));
        }
        most = most.max(count);
        glowing += u32::from(!frame.glow.is_empty());
    }
    println!("SAME over {ticks} ticks, {glowing} of them glowing, at most {most} vertices");
    Ok(())
}
