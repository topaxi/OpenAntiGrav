//! The unstyled placeholder both prototypes start from: every state, on screen, nothing designed.

use oag_hud::sprite::Sheet;
use oag_ui::frontend::{Align, Draw};

use super::super::cards;
use super::{CardHit, HintLine, Layout, Picture, View, shapes};
use crate::launcher::text;

const GREY: [f32; 4] = [0.25, 0.25, 0.25, 1.0];
const WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
const DIM: [f32; 4] = [0.6, 0.6, 0.6, 1.0];

pub(super) fn layout(view: &View) -> Layout {
    let cards = cards::layout(view.cards.len(), view.notes.len())
        .into_iter()
        .zip(&view.cards)
        .map(|(rect, card)| CardHit {
            rect,
            cycle: (card.variants > 1).then(|| cards::disc_hit(rect)),
        })
        .collect();
    let footer_y = view.size.1 - 20.0 + view.extra;
    Layout {
        cards,
        extra: Vec::new(),
        footer: HintLine {
            x: 16.0,
            y: footer_y,
            align: Align::Left,
            scale: 1.0,
        },
        steam: HintLine {
            x: view.size.0 - 16.0,
            y: 24.0 - view.extra,
            align: Align::Right,
            scale: 1.0,
        },
        add: [16.0, footer_y - 24.0, 140.0, 14.0],
        cancel: [view.size.0 - 90.0, 32.0 - view.extra, 74.0, 14.0],
    }
}

pub(super) fn draw(name: &str, view: &View, layout: &Layout, sheet: &Sheet) -> Vec<Draw> {
    let mut out = vec![Draw::Fill {
        rect: view.visible(),
        color: [0.0, 0.0, 0.0, 1.0],
    }];
    let top = -view.extra;
    out.push(text(16.0, 12.0 + top, 1.0, WHITE, view.heading));
    out.push(text(
        16.0,
        24.0 + top,
        1.0,
        DIM,
        &format!("{} - {name} placeholder", view.choose),
    ));
    out.push(right(
        view.size.0 - 16.0,
        12.0 + top,
        view.build.clone(),
        DIM,
    ));
    for (index, (card, hit)) in view.cards.iter().zip(&layout.cards).enumerate() {
        let [x, y, w, h] = hit.rect;
        let focused = index == view.focus && !view.add_focused;
        if focused {
            // Grows over a quarter second: the focus clock is running.
            let grown = (view.seconds / 0.25).min(1.0);
            out.push(Draw::Fill {
                rect: [x - 2.0, y - 4.0, (w + 4.0) * grown, 2.0],
                color: WHITE,
            });
            out.push(Draw::Fill {
                rect: [x - 2.0, y - 2.0, w + 4.0, h + 4.0],
                color: WHITE,
            });
        }
        out.push(Draw::Fill {
            rect: hit.rect,
            color: GREY,
        });
        match &card.picture {
            Picture::Ready { key, logo } => {
                if let Some(placed) = sheet.get(key) {
                    out.push(Draw::Sprite {
                        rect: hit.rect,
                        uv: shapes::cover_uv(placed, hit.rect),
                        color: WHITE,
                    });
                }
                if let Some(placed) = sheet.get(logo) {
                    let width = w * 0.5;
                    let height = width * placed.height as f32 / placed.width as f32;
                    out.push(Draw::Sprite {
                        rect: [x + 4.0, y + (h - height) / 2.0, width, height],
                        uv: placed.sheet_rect([
                            0.0,
                            0.0,
                            placed.width as f32,
                            placed.height as f32,
                        ]),
                        color: WHITE,
                    });
                }
            }
            state => {
                let word = match state {
                    Picture::Reading => "READING",
                    _ => "NO PICTURE",
                };
                out.push(centred(x + w / 2.0, y + h / 2.0, word.to_string(), DIM));
            }
        }
        if !card.selectable {
            out.push(centred(
                x + w / 2.0,
                y + h / 2.0 - 10.0,
                "CANNOT OPEN".into(),
                WHITE,
            ));
        }
        if let Some(cycle) = hit.cycle {
            out.push(Draw::Fill {
                rect: cycle,
                color: [0.0, 0.0, 0.0, 0.7],
            });
            out.push(centred(
                cycle[0] + cycle[2] / 2.0,
                cycle[1] + 8.0,
                format!("{}/{}", card.variant + 1, card.variants),
                WHITE,
            ));
        }
        let mut under = format!("{} {}", card.title, card.image);
        if card.platform_badge {
            under = format!("{under} [{}]", card.platform);
        }
        if let Some(badge) = &card.in_steam {
            under = format!("{badge} {under}");
        }
        let room = (w / 4.5) as usize;
        under.truncate(under.char_indices().nth(room).map_or(under.len(), |c| c.0));
        out.push(text(
            x,
            y + h + 3.0,
            0.75,
            if focused { WHITE } else { DIM },
            &under,
        ));
    }
    for (line, note) in view.notes.iter().enumerate() {
        let y = layout.add[1] - (view.notes.len() - line) as f32 * 11.0;
        out.push(text(16.0, y, 1.0, DIM, note));
    }
    for (label, rect, on) in [
        (&view.add, layout.add, view.add_focused),
        (&view.cancel, layout.cancel, true),
    ] {
        if let Some(label) = label {
            out.push(Draw::Fill {
                rect,
                color: if on { [0.45, 0.45, 0.45, 1.0] } else { GREY },
            });
            out.push(text(rect[0] + 6.0, rect[1] + 3.0, 1.0, WHITE, label));
        }
    }
    for (line, content) in [
        (layout.footer, Some(view.hints.clone())),
        (
            layout.steam,
            view.steam.as_ref().map(|(text, _)| text.clone()),
        ),
    ] {
        if let Some(content) = content {
            out.push(Draw::Text {
                x: line.x,
                y: line.y,
                scale: line.scale,
                color: DIM,
                border: None,
                align: line.align,
                text: content,
                wrap_width: None,
            });
        }
    }
    if let Some(note) = &view.drop_note {
        out.push(centred(view.size.0 / 2.0, 36.0 + top, note.clone(), WHITE));
    }
    out
}

fn centred(x: f32, y: f32, text: String, color: [f32; 4]) -> Draw {
    aligned(x, y, text, color, Align::Centre)
}

fn right(x: f32, y: f32, text: String, color: [f32; 4]) -> Draw {
    aligned(x, y, text, color, Align::Right)
}

fn aligned(x: f32, y: f32, text: String, color: [f32; 4], align: Align) -> Draw {
    Draw::Text {
        x,
        y,
        scale: 1.0,
        color,
        border: None,
        align,
        text,
        wrap_width: None,
    }
}
