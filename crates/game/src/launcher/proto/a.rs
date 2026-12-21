//! `[launcher] style = "proto-a"`: a poster per game. One flat ground and black; the focused
//! game's name is set in blocks that fill the sheet, its picture is a halftone locked into the
//! same block, and the others wait underneath as small stacked squares of letters. Moving the
//! focus changes the paper.

use oag_hud::sprite::{DecodedImage, Sheet};
use oag_ui::frontend::{Align, Draw};

use super::kit::{self, Ink, Rect, Rgba, SMALL, ease, rgb, text_width};
use super::slab::{self, Inks};
use super::{CardHit, CardView, HintLine, Layout, Picture, View, halftone_key};

const BLACK: Rgba = rgb(0x0c0b0a);
const WHITE: Rgba = rgb(0xfffdf6);
/// One paper per card, neighbours far apart.
const PAPERS: [Rgba; 6] = [
    rgb(0x18b4f4),
    rgb(0xffcf00),
    rgb(0xff3320),
    rgb(0x12c47c),
    rgb(0xff83b4),
    rgb(0xf39200),
];

const MARGIN: f32 = 12.0;
const GAP: f32 = 3.0;
const CHIP: f32 = 34.0;
const RAISE: f32 = 5.0;
const NOTE: f32 = 9.0;
const HEADER: f32 = 20.0;

fn paper(card: usize) -> Rgba {
    PAPERS[card % PAPERS.len()]
}

/// The parts of the sheet, from the window's real top to its real bottom.
struct Sheets {
    hero: Rect,
    chips: Vec<Rect>,
    notes: f32,
    foot: f32,
}

fn sheets(view: &View) -> Sheets {
    let (top, bottom) = (-view.extra, view.size.1 + view.extra);
    let width = view.size.0 - 2.0 * MARGIN;
    let foot = bottom - 21.0;
    let notes = foot - 5.0 - view.notes.len() as f32 * NOTE;
    let count = view.cards.len();
    let rows = count.div_ceil(9).max(1);
    let across = count.div_ceil(rows).max(1);
    let high = CHIP + 9.0;
    let first = notes - 3.0 - rows as f32 * high;
    let wide = ((width - GAP * (across - 1) as f32) / across as f32).min(width / 3.0);
    // A lone game needs no picker: the poster is the game.
    let chips = (count > 1)
        .then_some(0..count)
        .into_iter()
        .flatten()
        .map(|i| {
            [
                MARGIN + (i % across) as f32 * (wide + GAP),
                first + (i / across) as f32 * high,
                wide,
                CHIP,
            ]
        })
        .collect::<Vec<_>>();
    let end = if chips.is_empty() {
        notes - 3.0
    } else {
        first - RAISE - 5.0
    };
    let start = top + HEADER;
    Sheets {
        hero: [MARGIN, start, width, end - start],
        chips,
        notes,
        foot,
    }
}

/// The focused poster's three rows and picture.
struct Poster {
    top: Option<(String, Rect)>,
    word: (Vec<String>, Rect),
    rest: Option<(String, Rect)>,
    picture: Rect,
    caption: Rect,
}

fn poster(title: &str, [x, y, w, h]: Rect) -> Poster {
    let words: Vec<&str> = title
        .split_whitespace()
        .map(|word| word.trim_end_matches(':'))
        .collect();
    let (top, word, rest) = match words.as_slice() {
        [] => (None, "", String::new()),
        [one] => (None, *one, String::new()),
        [first, word, rest @ ..] => (Some(*first), *word, rest.join(" ")),
    };
    let head = if top.is_some() { h * 0.25 } else { 0.0 };
    let body = y + if top.is_some() { head + GAP } else { 0.0 };
    let high = y + h - body;
    let caption = 13.0;
    // A short word leaves the picture the room to be whole.
    let letters = word.chars().count().min(7) as f32;
    let most = (w - letters * 42.0).clamp(w * 0.4, w * 0.7);
    let wide = ((high - caption) * 16.0 / 9.0).min(most);
    let picture = [x + w - wide, body, wide, high - caption];
    let left = w - wide - GAP;
    let foot = if rest.is_empty() { 0.0 } else { high * 0.23 };
    let broken = if word.chars().count() > 7 { 2 } else { 1 };
    Poster {
        top: top.map(|t| (t.to_string(), [x, y, w, head])),
        word: (
            slab::stack(word, broken),
            [
                x,
                body,
                left,
                high - if foot > 0.0 { foot + GAP } else { 0.0 },
            ],
        ),
        rest: (foot > 0.0).then_some((rest, [x, y + h - foot, left, foot])),
        picture,
        caption: [picture[0], y + h - caption, wide, caption],
    }
}

pub(super) fn layout(view: &View) -> Layout {
    let sheets = sheets(view);
    let hero = view
        .cards
        .get(view.focus)
        .map(|card| poster(&card.title, sheets.hero));
    let turn = |rect: Rect| [rect[0] + rect[2] - 44.0, rect[1], 44.0, rect[3]];
    let cards = view
        .cards
        .iter()
        .enumerate()
        .map(|(i, card)| {
            let focused = i == view.focus && !view.add_focused;
            let chip = sheets.chips.get(i).copied().unwrap_or(sheets.hero);
            let cycle = if focused {
                hero.as_ref().map(|p| turn(p.caption))
            } else {
                Some([chip[0] + chip[2] - 12.0, chip[1], 12.0, chip[3]])
            };
            CardHit {
                rect: [chip[0], chip[1], chip[2], chip[3] + 8.0],
                cycle: cycle.filter(|_| card.variants > 1),
            }
        })
        .collect();
    let add = view.add.as_deref().map_or(0.0, |a| text_width(a, SMALL)) + 16.0;
    let right = view.size.0 - MARGIN;
    Layout {
        cards,
        extra: if view.add_focused {
            Vec::new()
        } else {
            vec![(view.focus, sheets.hero)]
        },
        footer: HintLine {
            x: MARGIN,
            y: sheets.foot + 4.0,
            align: Align::Left,
            scale: SMALL,
        },
        steam: HintLine {
            x: right - text_width(&view.build, SMALL) - 14.0,
            y: 8.0 - view.extra,
            align: Align::Right,
            scale: SMALL,
        },
        add: [right - add, sheets.foot, add, 14.0],
        cancel: [right - 74.0, sheets.foot, 74.0, 14.0],
    }
}

pub(super) fn draw(view: &View, layout: &Layout, sheet: &Sheet) -> Vec<Draw> {
    let mut ink = Ink::new(sheet);
    let sheets = sheets(view);
    let ground = if view.add_focused {
        WHITE
    } else {
        paper(view.focus)
    };
    let inks = Inks {
        block: BLACK,
        ground,
    };
    ink.fill(view.visible(), ground);
    header(&mut ink, view, layout);

    if view.add_focused {
        add_poster(
            &mut ink,
            view.add.as_deref().unwrap_or(""),
            sheets.hero,
            inks,
        );
    } else if let Some(card) = view.cards.get(view.focus) {
        focused_poster(&mut ink, view, card, sheets.hero, inks);
    }
    for (i, &rect) in sheets.chips.iter().enumerate() {
        let lift = if i == view.focus && !view.add_focused {
            ease(view.seconds, 0.16)
        } else {
            0.0
        };
        chip(&mut ink, &view.cards[i], rect, lift, ground);
    }
    for (line, note) in view.notes.iter().enumerate() {
        let y = sheets.notes + line as f32 * NOTE;
        ink.fill([MARGIN, y, view.size.0 - 2.0 * MARGIN, NOTE], BLACK);
        ink.small([MARGIN + 4.0, y + 1.5], Align::Left, WHITE, note, 448.0);
    }

    let hints = layout.footer;
    ink.text(
        [hints.x, hints.y],
        hints.scale,
        hints.align,
        BLACK,
        &view.hints,
    );
    for (label, [x, y, w, h]) in [(&view.add, layout.add), (&view.cancel, layout.cancel)] {
        if let Some(label) = label {
            ink.fill([x, y, w, h], BLACK);
            ink.text([x + 8.0, y + 4.0], SMALL, Align::Left, ground, label);
        }
    }
    if let Some(note) = &view.drop_note {
        let [x, y, w, h] = sheets.hero;
        ink.fill([x, y + h / 2.0 - 16.0, w, 32.0], WHITE);
        ink.text(
            [x + w / 2.0, y + h / 2.0 - 4.0],
            1.0,
            Align::Centre,
            BLACK,
            note,
        );
    }
    ink.out
}

fn header(ink: &mut Ink, view: &View, layout: &Layout) {
    let y = 8.0 - view.extra;
    ink.text([MARGIN, y], SMALL, Align::Left, BLACK, view.heading);
    let after = MARGIN + text_width(view.heading, SMALL) + 14.0;
    ink.text([after, y], SMALL, Align::Left, BLACK, &view.choose);
    ink.text(
        [view.size.0 - MARGIN, y],
        SMALL,
        Align::Right,
        BLACK,
        &view.build,
    );
    if let Some((steam, _)) = &view.steam {
        let line = layout.steam;
        ink.text([line.x, line.y], line.scale, line.align, BLACK, steam);
    }
}

fn focused_poster(ink: &mut Ink, view: &View, card: &CardView, area: Rect, inks: Inks) {
    let poster = poster(&card.title, area);
    // The word jacks itself up off its baseline and carries the row above with it.
    let grown = if view.previous == view.focus {
        1.0
    } else {
        ease(view.seconds, 0.28)
    };
    let (rows, [x, y, w, h]) = &poster.word;
    let (x, y, w, h) = (*x, *y, *w, *h);
    let short = h * (1.0 - grown) * 0.7;
    if let Some((top, [tx, ty, tw, th])) = &poster.top {
        slab::row(ink, top, [*tx, *ty, *tw, *th], inks);
    }
    let each = (h - short - GAP * (rows.len() - 1) as f32) / rows.len() as f32;
    for (i, row) in rows.iter().enumerate() {
        let at = y + short + i as f32 * (each + GAP);
        slab::row(ink, row, [x, at, w, each], inks);
    }
    if let Some((rest, rect)) = &poster.rest {
        slab::row(ink, rest, *rect, inks);
    }
    picture(ink, card, poster.picture, WHITE);
    caption(ink, card, poster.caption, inks.ground);
}

fn picture(ink: &mut Ink, card: &CardView, rect: Rect, light: Rgba) {
    ink.fill(rect, BLACK);
    let [x, y, w, h] = rect;
    let placed = match &card.picture {
        Picture::Ready { key, .. } => ink.sheet.get(&halftone_key(key)),
        _ => None,
    };
    if let Some(placed) = placed {
        ink.out.push(Draw::Sprite {
            rect,
            uv: super::shapes::cover_uv(placed, rect),
            color: light,
        });
    } else {
        // No picture: a disc in the light ink, the thing that is there.
        let r = h * 0.38;
        let centre = [x + w / 2.0, y + h / 2.0];
        ink.disc(centre, r, light);
        ink.ring(centre, r * 0.52, BLACK);
        ink.disc(centre, r * 0.12, BLACK);
    }
}

fn caption(ink: &mut Ink, card: &CardView, rect: Rect, light: Rgba) {
    ink.fill(rect, BLACK);
    let [x, y, w, _] = rect;
    let y = y + 3.5;
    let mut line = card.image.clone();
    if card.platform_known {
        line = format!("{line}  {}", card.platform);
    }
    if let Some(steam) = &card.in_steam {
        line = format!("{line}  {steam}");
    }
    let taken = if card.variants > 1 { 54.0 } else { 10.0 };
    ink.small([x + 5.0, y], Align::Left, light, &line, w - taken);
    if card.variants > 1 {
        let count = format!("{}/{}", card.variant + 1, card.variants);
        ink.text([x + w - 5.0, y], SMALL, Align::Right, light, &count);
        let start = x + w - 9.0 - text_width(&count, SMALL);
        for i in 0..card.variants.min(4) {
            let at = [start - 6.0 * (card.variants.min(4) - i) as f32, y, 4.5, 5.0];
            ink.fill(at, light);
            if i != card.variant {
                ink.fill([at[0] + 0.75, at[1] + 0.75, 3.0, 3.5], BLACK);
            }
        }
    }
}

/// The word a chip is known by: the title without what every game here shares.
fn short(title: &str) -> &str {
    let mut words = title.split_whitespace();
    let first = words.next().unwrap_or("");
    words.next().unwrap_or(first).trim_end_matches(':')
}

fn chip(ink: &mut Ink, card: &CardView, rect: Rect, lift: f32, ground: Rgba) {
    let [x, y, w, h] = rect;
    let y = y - RAISE * lift;
    let focused = lift > 0.0;
    let (block, letters) = if focused {
        (WHITE, BLACK)
    } else {
        (BLACK, ground)
    };
    let h = h + RAISE * lift;
    ink.fill([x, y, w, h], block);
    let inks = Inks {
        block: letters,
        ground: block,
    };
    if card.selectable {
        let marks = if card.variants > 1 && !focused {
            7.0
        } else {
            0.0
        };
        let word = short(&card.title);
        let rows = slab::stack(word, if word.chars().count() > 2 { 2 } else { 1 });
        let inner = [x + 4.0, y + 4.0, w - 8.0 - marks, h - 8.0];
        let gap = 1.6;
        let each = (inner[3] - gap * (rows.len() - 1) as f32) / rows.len() as f32;
        for (i, row) in rows.iter().enumerate() {
            let at = inner[1] + i as f32 * (each + gap);
            slab::row(ink, row, [inner[0], at, inner[2], each], inks);
        }
        if marks > 0.0 {
            for i in 0..card.variants.min(5) {
                let at = [x + w - 7.5, y + 4.0 + i as f32 * 5.5, 4.0, 4.0];
                ink.fill(at, ground);
                if i != card.variant {
                    ink.fill([at[0] + 0.75, at[1] + 0.75, 2.5, 2.5], BLACK);
                }
            }
        }
    } else {
        // Will not open: the block is struck out.
        ink.fill([x + 1.5, y + 1.5, w - 3.0, h - 3.0], ground);
        let (cx, cy, arm) = (x + w / 2.0, y + h / 2.0, h * 0.24);
        for side in [arm, -arm] {
            ink.line(&[[cx - arm, cy - side], [cx + arm, cy + side]], 6.0, BLACK);
        }
    }
    let mut line = if card.selectable {
        card.image.clone()
    } else {
        card.title.clone()
    };
    if card.platform_badge {
        line = format!("{} {}", card.platform, card.image);
    }
    ink.small([x, y + h + 2.0], Align::Left, BLACK, &line, w);
}

/// The add button has the focus: its label is the poster, on white paper.
fn add_poster(ink: &mut Ink, label: &str, area: Rect, inks: Inks) {
    let words: Vec<&str> = label.split_whitespace().collect();
    let rows = words.len().clamp(1, 2);
    let half = words.len().div_ceil(rows);
    let lines: Vec<String> = words.chunks(half.max(1)).map(|l| l.join(" ")).collect();
    let [x, y, w, h] = area;
    let each = (h - GAP * (lines.len() - 1) as f32) / lines.len() as f32;
    for (i, line) in lines.iter().enumerate() {
        slab::row(ink, line, [x, y + i as f32 * (each + GAP), w, each], inks);
    }
}

pub(super) fn artwork() -> Vec<DecodedImage> {
    kit::artwork()
}
