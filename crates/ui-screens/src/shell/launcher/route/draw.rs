//! The cards as a route. One line runs across the whole screen, every game is
//! a stop on it, and each stop is a building with an outline of its own cut from half discs and
//! quarters. The stop the focus is at opens up to show its picture in full colour while the rest
//! stay narrow two-ink slices, and the signal travels along the line to it.

use oag_display::space::SCREEN;
use oag_hud::sprite::{DecodedImage, Placed, Sheet};
use oag_ui::frontend::{Align, Draw};

use super::super::depth::{self, Layer};
use super::kit::{self, CHAR, Ink, Rect, Rgba, SMALL, dot, ease, mix, text_width};
use super::{CardHit, CardView, HintLine, Layout, Picture, View, face, luma_key};

pub const MARGIN: f32 = 12.0;
/// How far above the bottom edge the footer's row starts.
const FOOT: f32 = 21.0;
const GAP: f32 = 7.0;
const TRACK: f32 = 7.0;
const NOTE: f32 = 9.0;
/// The narrowest a closed stop gets while there is room.
const SLICE: f32 = 33.0;
/// The scale a closed stop's name is set at where it fits.
const NAME: f32 = 1.125;
/// The title's height, and that of the row it stands in.
pub const TITLE: f32 = 32.5;
/// Where that row starts.
pub const TITLE_TOP: f32 = 22.0;
/// How long the focus takes from stop to stop, in seconds.
pub const TRAVEL: f32 = 0.34;
/// How long a card's picture takes to fade to its next image's.
const FADE: f32 = 0.3;
/// How long the screen takes to fade in once its art has been read.
pub const APPEAR: f32 = 0.35;
/// How long a picked game's picture takes to fill the screen.
pub(super) const GROW: f32 = 0.45;

/// A stop's outline: its height as a share of the tallest, how far its foot stands above the
/// lowest, and its corners `[top left, top right, bottom right, bottom left]`: 1 a round one, as
/// large as fits, [`CUT`] one cut off straight. A closed stop is shaped at one end and in one of
/// the two ways; `open` is what an open one has besides.
struct Outline {
    high: f32,
    foot: f32,
    corners: [f32; 4],
    open: [f32; 4],
}

const CUT: f32 = -1.0;

const OUTLINES: [Outline; 6] = [
    Outline {
        high: 0.74,
        foot: 0.0,
        corners: [CUT, 0.0, 0.0, 0.0],
        open: [0.0, 1.0, 0.0, 0.0],
    },
    Outline {
        high: 1.0,
        foot: 1.0,
        corners: [1.0, 1.0, 0.0, 0.0],
        open: [0.0; 4],
    },
    Outline {
        high: 0.62,
        foot: 0.0,
        corners: [0.0, 0.0, CUT, 0.0],
        open: [1.0, 0.0, 0.0, 0.0],
    },
    Outline {
        high: 0.86,
        foot: 0.0,
        corners: [1.0, 0.0, 0.0, 0.0],
        open: [0.0, CUT, 0.0, 0.0],
    },
    Outline {
        high: 0.7,
        foot: 1.0,
        corners: [0.0, 0.0, 1.0, 1.0],
        open: [CUT, 0.0, 0.0, 0.0],
    },
    Outline {
        high: 0.92,
        foot: 0.0,
        corners: [0.0, CUT, 0.0, 0.0],
        open: [0.0, 0.0, 0.0, 1.0],
    },
];

fn tint(ink: &Ink, card: usize) -> Rgba {
    ink.theme.tints[card % ink.theme.tints.len()]
}

fn outline(card: usize) -> &'static Outline {
    &OUTLINES[card % OUTLINES.len()]
}

/// The heights everything hangs from.
struct Levels {
    title: f32,
    sky: f32,
    ground: f32,
    /// How much higher a raised stop's foot is.
    step: f32,
    labels: f32,
    notes: f32,
}

fn levels(view: &View) -> Levels {
    let (top, bottom) = (-view.extra, view.size.1 + view.extra);
    let foot = bottom - FOOT;
    let notes = foot - 4.0 - view.notes.len() as f32 * NOTE;
    let labels = notes - 21.0;
    let ground = labels - 13.0;
    Levels {
        title: top + TITLE_TOP,
        sky: top + 64.0,
        ground,
        step: 12.0,
        labels,
        notes,
    }
}

/// Every stop's building with `focus` open, before any motion.
fn settled(view: &View, focus: usize) -> Vec<Rect> {
    let levels = levels(view);
    let count = view.cards.len();
    let width = view.size.0 - 2.0 * MARGIN;
    let full = levels.ground - levels.sky;
    let others = count.saturating_sub(1) as f32;
    // The open stop shows the whole picture where the window leaves it room.
    let shape = if count == 1 { 2.35 } else { 16.0 / 9.0 };
    let open_wide = ((full - levels.step) * shape)
        .min(width - others * (GAP + SLICE))
        .max(width * 0.3);
    let slice = ((width - open_wide) / others.max(1.0) - GAP).min(66.0);
    let used = open_wide + others * (slice + GAP);
    let mut x = MARGIN + (width - used) / 2.0;
    (0..count)
        .map(|i| {
            let outline = outline(i);
            let foot = levels.ground - outline.foot * levels.step;
            let (w, h) = if i == focus {
                (open_wide, (open_wide / shape).min(foot - levels.sky))
            } else {
                (slice, (full - levels.step) * outline.high)
            };
            let rect = [x, foot - h, w, h];
            x += w + GAP;
            rect
        })
        .collect()
}

/// The buildings now, on their way from the last focus to this one.
fn stops(view: &View) -> Vec<Rect> {
    let t = ease(view.seconds, TRAVEL);
    let from = settled(view, view.previous.min(view.cards.len().saturating_sub(1)));
    settled(view, view.focus)
        .into_iter()
        .zip(from)
        .map(|(to, from)| std::array::from_fn(|i| mix(from[i], to[i], t)))
        .collect()
}

pub(super) fn layout(view: &View) -> Layout {
    let levels = levels(view);
    let edges = edges(
        view.extra,
        view.pixels,
        view.build_letters,
        view.add.as_deref(),
    );
    let cards = settled(view, view.focus)
        .into_iter()
        .map(|[x, _, w, _]| CardHit {
            // The whole column: up and down go by these, and every stop is on the one line.
            rect: [x, levels.sky, w, levels.ground + TRACK - levels.sky],
            // Images are stepped through by the footer's entry (`cards::card_hints`).
            cycle: None,
        })
        .collect();
    Layout {
        cards,
        footer: edges.footer,
        steam: edges.steam,
        build: edges.build,
        add: edges.add,
        cancel: edges.cancel,
    }
}

/// What every launcher screen has along the window's top and bottom edges.
pub struct Edges {
    pub footer: HintLine,
    pub steam: HintLine,
    pub build: [f32; 4],
    pub add: [f32; 4],
    pub cancel: [f32; 4],
}

/// [`Edges`] on a window with `extra` rows above and below the grid and `pixels` screen pixels
/// a grid unit.
pub fn edges(extra: f32, pixels: f32, build_letters: usize, add: Option<&str>) -> Edges {
    let small = dot(SMALL, pixels);
    let foot = SCREEN.1 + extra - FOOT;
    let add = add.map_or(0.0, |a| text_width(a, small)) + 20.0;
    let build = build_letters as f32 * CHAR * small;
    let right = SCREEN.0 - MARGIN;
    Edges {
        footer: HintLine {
            x: MARGIN,
            y: foot + 4.0,
            align: Align::Left,
            scale: small,
        },
        steam: HintLine {
            x: right - build - 14.0,
            y: 8.0 - extra,
            align: Align::Right,
            scale: small,
        },
        build: [right - build - 3.0, 5.0 - extra, build + 6.0, 14.0],
        add: [right - add, foot, add, 14.0],
        cancel: [right - 74.0, foot, 74.0, 14.0],
    }
}

/// Card `i`'s share of the stereo depth: it passes from the last focus to this one with the
/// focus itself, and goes as the picked picture fills the screen.
fn lift(view: &View, i: usize) -> f32 {
    let on = |card: usize| f32::from(u8::from(i == card));
    let from = view.previous.min(view.cards.len().saturating_sub(1));
    mix(on(from), on(view.focus), ease(view.seconds, TRAVEL)) * lifted(view)
}

/// How much of the depth is drawn at all.
fn lifted(view: &View) -> f32 {
    view.lit * (1.0 - view.leaving.map_or(0.0, |seconds| ease(seconds, GROW))) * depth::CARD
}

pub(super) fn draw(view: &View, layout: &Layout, sheet: &Sheet) -> (Vec<Draw>, Vec<Layer>) {
    let mut layers = Vec::new();
    let mut ink = Ink::new(sheet, view.pixels, view.theme);
    ink.fill(view.visible(), view.theme.background);
    if let Some(seconds) = view.ready_seconds {
        screen(&mut ink, view, layout, &mut layers);
        let shown = ease(seconds, APPEAR);
        if shown < 1.0 {
            let [r, g, b, _] = view.theme.background;
            ink.fill(view.visible(), [r, g, b, 1.0 - shown]);
        }
    }
    header(&mut ink, view, layout);
    let hints = layout.footer;
    ink.text(
        [hints.x, hints.y],
        hints.scale,
        hints.align,
        view.theme.text,
        &view.hints,
    );
    let start = ink.out.len();
    ink.out.extend(cover(view, sheet, 1.0));
    depth::push(&mut layers, start..ink.out.len(), lift(view, view.focus));
    (ink.out, layers)
}

/// The picked game's picture, on its way from its card to the whole screen.
pub(super) fn cover(view: &View, sheet: &Sheet, alpha: f32) -> Vec<Draw> {
    let mut ink = Ink::new(sheet, view.pixels, view.theme);
    let stops = stops(view);
    let (Some(seconds), Some(&from), Some(card)) = (
        view.leaving,
        stops.get(view.focus),
        view.cards.get(view.focus),
    ) else {
        return ink.out;
    };
    let t = ease(seconds, GROW);
    let to = view.visible();
    let rect = std::array::from_fn(|i| mix(from[i], to[i], t));
    let corners = corners(view.focus, from).map(|corner| corner * (1.0 - t));
    if let Picture::Ready { key, logo } = &card.picture
        && let Some(placed) = ink.sheet.get(key)
    {
        poster(&mut ink, (placed, logo), rect, corners, alpha);
    }
    ink.out
}

/// Everything that is drawn from the sheet, which is empty until the art has been read.
fn screen(ink: &mut Ink, view: &View, layout: &Layout, layers: &mut Vec<Layer>) {
    let levels = levels(view);
    let stops = stops(view);
    ink.mark([MARGIN, 8.0 - view.extra], view.theme.text);
    title(ink, view, &levels);

    for (i, (card, &rect)) in view.cards.iter().zip(&stops).enumerate() {
        let start = ink.out.len();
        building(
            ink,
            card,
            i,
            rect,
            i == view.focus && !view.add_focused,
            (view.image_seconds / FADE).min(1.0),
        );
        depth::push(layers, start..ink.out.len(), lift(view, i));
    }
    route(ink, view, &stops, &levels, layers);
    for (i, (card, &rect)) in view.cards.iter().zip(&stops).enumerate() {
        let start = ink.out.len();
        label(
            ink,
            card,
            rect,
            &levels,
            i == view.focus && !view.add_focused,
        );
        depth::push(layers, start..ink.out.len(), lift(view, i));
    }
    for (line, note) in view.notes.iter().enumerate() {
        let y = levels.notes + line as f32 * NOTE;
        ink.tag([MARGIN, y + 0.5, 6.0, 6.0], 2.0, view.theme.line);
        ink.small(
            [MARGIN + 10.0, y + 1.0],
            Align::Left,
            view.theme.text,
            note,
            440.0,
        );
    }

    for (label, rect, on) in [
        (&view.add, layout.add, view.add_focused),
        (&view.cancel, layout.cancel, false),
    ] {
        if let Some(label) = label {
            ink.button(rect, SMALL, label, on);
            if on {
                // The signal has left the line for it.
                ink.signal([rect[0] - 4.0, rect[1] + rect[3] / 2.0], 0.75);
            }
        }
    }
    if let Some(note) = &view.drop_note {
        let y = (levels.sky + levels.ground) / 2.0;
        ink.band([MARGIN, y - 16.0, view.size.0 - 2.0 * MARGIN, 32.0], note);
    }
}

fn header(ink: &mut Ink, view: &View, layout: &Layout) {
    let y = 8.0 - view.extra;
    let color = view.theme.text;
    ink.text([MARGIN + 9.0, y], SMALL, Align::Left, color, view.heading);
    let right = view.size.0 - MARGIN;
    ink.text([right, y], SMALL, Align::Right, color, &view.build);
    if let Some((steam, _)) = &view.steam {
        let line = layout.steam;
        ink.text([line.x, line.y], line.scale, line.align, color, steam);
    }
}

fn title(ink: &mut Ink, view: &View, levels: &Levels) {
    let room = [MARGIN, levels.title, view.size.0 - 2.0 * MARGIN, TITLE];
    let turned = (view.title_seconds / TRAVEL).min(1.0);
    let color = view.theme.text;
    face::turn(ink, &view.title_before, &view.title, room, color, turned);
}

/// The corners of stop `i` on `rect`, as [`Ink::rounded`] takes them.
fn corners(i: usize, [_, _, w, h]: Rect) -> [f32; 4] {
    let outline = outline(i);
    // How far the stop has opened. The open one is shaped less, to keep its picture's lettering.
    let open = ((w - 66.0) / 120.0).clamp(0.0, 1.0);
    let cut = mix((w * 0.5).min(26.0), 18.0, open);
    let round = mix(66.0, 44.0, open);
    let shapes: [f32; 4] = std::array::from_fn(|c| outline.corners[c] + outline.open[c] * open);
    // What the corner at the other end of a side leaves of it.
    let left = |other: f32, side: f32| {
        if other > 0.0 {
            side / (1.0 + other)
        } else {
            side + cut * other
        }
    };
    std::array::from_fn(|c| {
        if shapes[c] <= 0.0 {
            return shapes[c] * cut;
        }
        let across = left(shapes[[1, 0, 3, 2][c]], w);
        let down = left(shapes[[3, 2, 1, 0][c]], h);
        shapes[c] * across.min(down).min(round)
    })
}

/// `faded` is how far the picture has come from [`CardView::before`].
fn building(ink: &mut Ink, card: &CardView, i: usize, rect: Rect, focused: bool, faded: f32) {
    let [x, y, w, h] = rect;
    if !card.selectable {
        let color = ink.theme.text;
        ink.fill(rect, color);
        let inner = [x + 1.5, y + 1.5, w - 3.0, h - 3.0];
        ink.fill(inner, ink.theme.background);
        let (cx, cy, arm) = (x + w / 2.0, y + h / 2.0, w * 0.22);
        for side in [arm, -arm] {
            ink.line(&[[cx - arm, cy - side], [cx + arm, cy + side]], 4.0, color);
        }
        return;
    }
    if !focused {
        ink.rounded(rect, corners(i, rect), None, tint(ink, i));
    }
    match card.before.as_ref().filter(|_| faded < 1.0) {
        Some(before) if focused => {
            facade(ink, before, i, rect, focused, 1.0);
            facade(ink, &card.picture, i, rect, focused, faded);
        }
        // Two figures in ink on one tint: each takes its share.
        Some(before) => {
            facade(ink, before, i, rect, focused, 1.0 - faded);
            facade(ink, &card.picture, i, rect, focused, faded);
        }
        None => facade(ink, &card.picture, i, rect, focused, 1.0),
    }
}

/// One picture on a building's front, `alpha` of it: in full colour on the focused stop.
fn facade(ink: &mut Ink, picture: &Picture, i: usize, rect: Rect, focused: bool, alpha: f32) {
    let [x, y, w, h] = rect;
    let faint = |[r, g, b, a]: Rgba| [r, g, b, a * alpha];
    let picture = match picture {
        Picture::Ready { key, logo } => ink.sheet.get(key).map(|p| (p, key, logo)),
        _ => None,
    };
    if let Some((placed, key, logo)) = picture {
        if focused {
            poster(ink, (placed, logo), rect, corners(i, rect), alpha);
        } else if let Some(mask) = ink.sheet.get(&luma_key(key)) {
            let uv = kit::cover_uv(mask, rect);
            ink.rounded(rect, corners(i, rect), Some(uv), faint(ink.theme.print));
        }
    } else {
        let (back, print, tint) = (ink.theme.picture_back, ink.theme.print, tint(ink, i));
        let front = if focused { back } else { tint };
        ink.rounded(rect, corners(i, rect), None, faint(front));
        let r = w.min(h) * 0.25;
        let centre = [x + w / 2.0, y + h / 2.0];
        let (disc, hole) = if focused { (tint, back) } else { (print, tint) };
        ink.disc(centre, r, faint(disc));
        ink.ring(centre, r * 0.52, faint(hole));
        ink.disc(centre, r * 0.12, faint(hole));
    }
}

/// A picture in full colour, its logo over it.
fn poster(
    ink: &mut Ink,
    (placed, logo): (Placed, &str),
    rect: Rect,
    corners: [f32; 4],
    alpha: f32,
) {
    let [x, y, w, h] = rect;
    if alpha >= 1.0 {
        // Behind a picture with clear parts, and clear of its soft edge: under that it
        // would show as a dark rim.
        let back = [x + 1.0, y + 1.0, w - 2.0, h - 2.0];
        ink.rounded(back, corners, None, ink.theme.picture_back);
    }
    let uv = kit::cover_uv(placed, rect);
    ink.rounded(rect, corners, Some(uv), [1.0, 1.0, 1.0, alpha]);
    if let Some(logo) = ink.sheet.get(logo) {
        let wide = w * super::super::cards::LOGO_WIDTH;
        let high = wide * logo.height as f32 / logo.width as f32;
        ink.out.push(Draw::Sprite {
            rect: [
                x + w * super::super::cards::LOGO_LEFT,
                y + (h - high) / 2.0,
                wide,
                high,
            ],
            uv: kit::whole_uv(logo),
            color: [1.0, 1.0, 1.0, alpha],
        });
    }
}

/// The line under the stops, its stations, and the signal on its way to the focus.
fn route(ink: &mut Ink, view: &View, stops: &[Rect], levels: &Levels, layers: &mut Vec<Layer>) {
    let level = |i: usize| levels.ground - outline(i).foot * levels.step + TRACK / 2.0;
    let centre = |i: usize| stops[i][0] + stops[i][2] / 2.0;
    let [left, _, wide, _] = view.visible();
    // Under a stop the line is level and stands as deep as the stop. In the gap to the next it
    // steps up or down and goes from the one's depth to the other's, and beside the outermost
    // stops it goes back to the screen, whose edge would cut a line in front of it.
    let count = stops.len();
    let mut points: Vec<[f32; 2]> = Vec::new();
    for piece in 0..=count {
        let (before, after) = (piece.checked_sub(1), (piece < count).then_some(piece));
        let from = before.map_or(left - TRACK, centre);
        let to = after.map_or(left + wide + TRACK, centre);
        let a = before.or(after).map_or(levels.ground, level);
        let b = after.or(before).map_or(levels.ground, level);
        let step = match (before, after) {
            (Some(_), Some(after)) => {
                let rise = (a - b).abs();
                // 45 degrees, across the gap between the two.
                let run = if rise > 0.5 { rise } else { GAP };
                let left = stops[after][0] - GAP / 2.0 - run / 2.0;
                [[left, a], [left + run, b]]
            }
            (Some(last), None) => [[stops[last][0] + stops[last][2], a], [left + wide, b]],
            (None, Some(first)) => [[left, a], [stops[first][0], b]],
            (None, None) => [[left, a], [left + wide, b]],
        };
        let deep = |stop: Option<usize>| stop.map_or(0.0, |stop| lift(view, stop));
        let (depth_a, depth_b) = (deep(before), deep(after));
        let ends = [[from - TRACK / 2.0, a], [to + TRACK / 2.0, b]];
        for (stretch, depths) in [
            ([ends[0], step[0]], (depth_a, depth_a)),
            (step, (depth_a, depth_b)),
            ([step[1], ends[1]], (depth_b, depth_b)),
        ] {
            let start = ink.out.len();
            ink.segment(stretch, TRACK, view.theme.line);
            depth::push_slope(layers, start..ink.out.len(), depths.0, depths.1);
        }
        // Only a bend has round joints: a disc on a level bar would soften its edges.
        let bends = step[0][1] != step[1][1];
        for (at, drawn, depth) in [
            (ends[0], true, depth_a),
            (step[0], bends, depth_a),
            (step[1], bends, depth_b),
            (ends[1], true, depth_b),
        ] {
            if drawn {
                let start = ink.out.len();
                ink.disc(at, TRACK / 2.0, view.theme.line);
                depth::push(layers, start..ink.out.len(), depth);
            }
        }
        points.extend(step);
    }
    let points = [
        &[[left - TRACK, points[0][1]]],
        &points[..],
        &[[left + wide + TRACK, points[points.len() - 1][1]]],
    ]
    .concat();

    for (i, card) in view.cards.iter().enumerate() {
        let at = [centre(i), level(i)];
        if card.selectable {
            let start = ink.out.len();
            ink.station(at, 1.0);
            // It overlaps its stop's foot, so it stands with it.
            depth::push(layers, start..ink.out.len(), lift(view, i));
        }
    }
    if !view.add_focused && view.focus < stops.len() {
        let x = signal(view, stops);
        let at = [x, along(&points, x)];
        let start = ink.out.len();
        ink.signal(at, 1.0);
        // At full depth, so in front of both stops while their shares cross over.
        depth::push(layers, start..ink.out.len(), lifted(view));
    }
}

/// Where along the line the signal is.
fn signal(view: &View, stops: &[Rect]) -> f32 {
    let centre = |i: usize| {
        stops
            .get(i)
            .map_or(view.size.0 / 2.0, |s| s[0] + s[2] / 2.0)
    };
    let from = view.previous.min(stops.len().saturating_sub(1));
    mix(centre(from), centre(view.focus), ease(view.seconds, TRAVEL))
}

/// The line's height at `x`.
fn along(points: &[[f32; 2]], x: f32) -> f32 {
    points
        .windows(2)
        .find(|pair| (pair[0][0]..=pair[1][0]).contains(&x))
        .map_or(points[0][1], |pair| {
            let span = (pair[1][0] - pair[0][0]).max(0.01);
            mix(pair[0][1], pair[1][1], (x - pair[0][0]) / span)
        })
}

/// The word a stop is known by: the title without what every game here shares.
fn short(title: &str) -> &str {
    let mut words = title.split_whitespace();
    let first = words.next().unwrap_or("");
    words.next().unwrap_or(first).trim_end_matches(':')
}

fn label(ink: &mut Ink, card: &CardView, [x, _, w, _]: Rect, levels: &Levels, focused: bool) {
    let theme = ink.theme;
    let small = dot(SMALL, ink.pixels);
    let y = levels.labels;
    if focused {
        let mut line = card.image.clone();
        if card.platform_known {
            line = format!("{line}  {}", card.platform);
        }
        if let Some(steam) = &card.in_steam {
            line = format!("{line}  {steam}");
        }
        let line = kit::fit(&line, small, w - 14.0);
        let wide = text_width(&line, small) + 13.0;
        ink.tag([x, y - 2.0, wide, 11.0], 4.0, theme.button);
        let color = theme.button_text;
        ink.small([x + 7.0, y + 0.8], Align::Left, color, &line, w);
        if card.variants > 1 {
            // Which image of how many, as a lap counter: the one, then the many on a pale block.
            let mut at = x + wide + 3.0;
            for (count, block, digits) in [
                (card.variant + 1, theme.button, theme.button_text),
                (card.variants, theme.track, theme.text),
            ] {
                let count = count.to_string();
                let wide = text_width(&count, small) + 6.5;
                ink.fill([at, y - 2.0, wide, 11.0], block);
                ink.small([at + 3.6, y + 0.8], Align::Left, digits, &count, wide);
                at += wide;
            }
        }
    } else {
        let name = if card.selectable && !card.file_title {
            short(&card.title)
        } else {
            &card.title
        };
        let room = w + GAP - 2.0;
        if card.selectable && text_width(name, dot(NAME, ink.pixels)) <= room {
            ink.text([x, y - 1.5], NAME, Align::Left, theme.text, name);
        } else if text_width(name, small) > room && name.contains(' ') {
            // Broken where it still fits, the rest underneath.
            let most = (room / text_width(" ", small)) as usize;
            let cut = name
                .char_indices()
                .take(most + 1)
                .filter(|&(_, c)| c == ' ')
                .last()
                .map_or(0, |(at, _)| at);
            // Too narrow for both halves: the struck-out building says it alone.
            let rest = name[cut..].trim();
            if cut > 0 && text_width(rest, small) <= room {
                ink.small([x, y], Align::Left, theme.text, &name[..cut], room);
                ink.small([x, y + 9.0], Align::Left, theme.text, rest, room);
            }
        } else {
            ink.small([x, y], Align::Left, theme.text, name, room);
        }
    }
    let badge = card.platform_badge && !focused;
    if badge {
        ink.small([x, y + 11.0], Align::Left, theme.text, &card.platform, w);
    }
    if let Some(shared) = &card.shared {
        let below = if badge { 20.0 } else { 11.0 };
        ink.small([x, y + below], Align::Left, theme.quiet_text, shared, w);
    }
}

/// The look's own sheet entries for a screen of `pixels` pixels a grid unit.
pub fn artwork(pixels: f32) -> Vec<DecodedImage> {
    let mut out = kit::artwork(pixels);
    out.extend(face::artwork(pixels));
    out
}
