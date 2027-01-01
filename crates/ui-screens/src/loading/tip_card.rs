//! The race load's tip: the disc's `<PI_LoadingScreen>` records, which one a race shows, and
//! what that one puts on screen. The layout is the title's own [`TipCard`].
//!
//! `docs/ghidra/functions/psp-pulse-usa/loading-screen.md`, "The tip screen".

use std::sync::{Arc, OnceLock};

use oag_hud::sprite::Sheet;
use oag_tables::fexml;
use oag_title::Platform;
use oag_title::loading::{OwnTip, TipCard, TipRule};
use oag_ui::font::{self, Atlas};
use oag_ui::frontend::{Align, Draw};
use oag_ui::language::StringTable;

use oag_display::space::{SCREEN, Space};

mod edges;

/// The sheet entry the picked tip's picture is stored under.
const PICTURE: &str = "loading tip picture";
/// The entries its two fades are stored under ([`edges`]).
const BELOW: &str = "loading tip below";
const LEFT: &str = "loading tip left";

/// Grid columns of window beside the card below which there is nothing to carry it into:
/// rounding on a window of the grid's own shape.
const NO_SIDE: f32 = 0.05;

/// The picture and words of one `<PI_LoadingScreen>`, the words resolved.
#[derive(Debug, Clone)]
pub struct Tip {
    /// Its `name`, which the speed-class and named rules compare.
    pub name: String,
    /// Its `LoadingGroup`.
    pub group: String,
    /// The resolved title, `None` when the string table has no such id.
    pub title: Option<String>,
    /// The resolved body.
    pub body: Option<String>,
    /// The body's string id, `StringSrc`, which [`reword`] matches on.
    pub body_id: String,
    /// `TitleX`, `TitleY`, where authored.
    pub title_at: [Option<f32>; 2],
    /// `StringX`, `StringY`, where authored.
    pub body_at: [Option<f32>; 2],
    /// `StringLimit` and `StringGap`, where authored.
    pub wrap: Option<f32>,
    /// See [`Self::wrap`].
    pub line_gap: Option<f32>,
    /// `ShowHelp`.
    pub help: bool,
    /// `ImageSrc`, the archive entry the picture is declared under.
    pub image: Option<String>,
}

/// Each tip's picture bytes, in the records' order, filled by the thread that reads them.
#[derive(Debug, Clone, Default)]
pub struct Pictures(Arc<OnceLock<Read>>);

#[derive(Debug)]
struct Read {
    blobs: Vec<Option<Vec<u8>>>,
    /// [`edges::ground`] of the pictures.
    ground: Vec<[u8; 4]>,
}

impl Pictures {
    /// Puts the read bytes in; a second call changes nothing.
    pub fn fill(&self, blobs: Vec<Option<Vec<u8>>>) {
        let ground = ground_of(blobs.iter().flatten().map(Vec::as_slice));
        self.give(blobs, ground);
    }

    /// [`Self::fill`] with the ground [`ground_of`] worked out before over every picture, for
    /// a reader that holds only the one it shows.
    pub fn give(&self, blobs: Vec<Option<Vec<u8>>>, ground: Vec<[u8; 4]>) {
        let _ = self.0.set(Read { blobs, ground });
    }

    /// Waits for the reads. For a capture or a test, never a frame.
    pub fn wait(&self) {
        self.0.wait();
    }

    /// The bytes of the tip at `at`, `None` while unread or when it did not open.
    fn get(&self, at: usize) -> Option<&Vec<u8>> {
        self.0.get()?.blobs.get(at)?.as_ref()
    }

    fn ground(&self) -> &[[u8; 4]] {
        self.0.get().map_or(&[], |read| &read.ground)
    }

    fn pending(&self) -> bool {
        self.0.get().is_none()
    }
}

/// The ground the card dissolves into below, one colour a column: what the pictures share at
/// their bottom edge. Empty where none decodes.
#[must_use]
pub fn ground_of<'a>(blobs: impl IntoIterator<Item = &'a [u8]>) -> Vec<[u8; 4]> {
    let rows: Vec<_> = blobs
        .into_iter()
        .filter_map(|blob| {
            let sheet = picture_sheet(blob, Vec::new(), &mut Vec::new());
            Some(edges::Texels::of(&sheet, PICTURE)?.last_row())
        })
        .collect();
    edges::ground(&rows)
}

/// Every tip a source ships, with the two words around them.
#[derive(Debug, Clone)]
pub struct TipSet {
    /// The title's layout and rules.
    pub card: TipCard,
    /// The records, in the file's order.
    pub tips: Vec<Tip>,
    /// The grid the source authors in.
    pub grid: Space,
    /// The help line, `None` where the platform draws none or the table has none.
    pub help: Option<String>,
    /// The word over the screen.
    pub loading: Option<String>,
    /// The tips' pictures.
    pub pictures: Pictures,
}

/// What a race load is for, which is what the tip rules look at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TipRace {
    /// The mode lays no weapon pads (Time Trial, Speed Lap, Zone).
    pub weaponless: bool,
    /// The kind of game it is.
    pub game: GameKind,
    /// The speed class the race runs at, as the disc spells it.
    pub class: String,
}

/// Where a race comes from, in [`TipRule::GameType`]'s order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameKind {
    /// A campaign event.
    Campaign,
    /// A race the player set up, split screen included.
    Racebox,
    /// A LAN race.
    Lan,
    /// An internet race.
    Online,
}

impl GameKind {
    fn network(self) -> bool {
        matches!(self, Self::Lan | Self::Online)
    }
}

impl TipRace {
    /// The tip rules' view of a race of `game` in `mode` at speed `class`.
    #[must_use]
    pub fn of(mode: oag_race::Mode, game: GameKind, class: &str) -> Self {
        Self {
            weaponless: Self::weaponless_mode(mode),
            game,
            class: class.to_string(),
        }
    }

    /// Whether `mode` lays no weapon pads.
    #[must_use]
    pub fn weaponless_mode(mode: oag_race::Mode) -> bool {
        use oag_race::Mode;
        matches!(mode, Mode::TimeTrial | Mode::SpeedLap | Mode::Zone)
    }
}

/// The tip file's text.
///
/// # Errors
///
/// A file the archives do not hold, or one that does not expand.
pub fn read_xml(archives: &mut oag_assets::Archives, path: &str) -> Result<String, String> {
    archives
        .read_name(path)
        .map_err(|e| e.to_string())
        // `text` rather than `expand`: shortening is per file, and the PS2 leaves several of
        // these plain.
        .and_then(|blob| fexml::text(&blob).map_err(|e| e.to_string()))
}

/// The tips of the file `xml` under `card` for `platform`, their pictures unread.
#[must_use]
pub fn set(xml: &str, card: TipCard, platform: Platform, strings: &StringTable) -> TipSet {
    let mut tips = parse(xml, strings);
    reword(&mut tips, card.own, strings);
    TipSet {
        card,
        grid: Space::of(platform),
        help: strings
            .get(card.help.0)
            .filter(|_| card.help_on.contains(&platform))
            .map(str::to_string),
        loading: strings.get(card.loading.0).map(str::to_string),
        tips,
        pictures: Pictures::default(),
    }
}

/// The picture of the tip `name`, `None` for one that does not open, which is logged.
pub fn read_picture(
    archives: &mut oag_assets::Archives,
    name: &str,
    entry: &str,
) -> Option<Vec<u8>> {
    // `read_texture`: the PS2 keeps a `.mip` name's picture under `.pct`.
    match archives.read_texture(entry) {
        Ok((_, blob)) => Some(blob),
        Err(why) => {
            log::warn!("loading tip {name}: {entry}: {why}; drawn without it");
            None
        }
    }
}

/// Every `<PI_LoadingScreen>` in `xml`, words resolved through `strings`, pictures unread.
#[must_use]
pub fn parse(xml: &str, strings: &StringTable) -> Vec<Tip> {
    let mut found = Vec::new();
    collect(&fexml::parse(xml), strings, &mut found);
    found
}

fn collect(node: &fexml::Node, strings: &StringTable, out: &mut Vec<Tip>) {
    for child in &node.children {
        if !child.name.eq_ignore_ascii_case("PI_LoadingScreen") {
            collect(child, strings, out);
            continue;
        }
        let child_of = |name: &str| {
            child
                .children
                .iter()
                .find(|node| node.name.eq_ignore_ascii_case(name))
        };
        let values = child_of("Values");
        let title = child_of("Title");
        let text = child_of("Text");
        let number = |node: Option<&fexml::Node>, name: &str| {
            node.and_then(|node| node.attr(name))
                .and_then(|value| value.trim().parse::<f32>().ok())
        };
        let word = |node: Option<&fexml::Node>, name: &str| {
            node.and_then(|node| node.attr(name))
                .and_then(|id| strings.get(id))
                .map(str::to_string)
        };
        out.push(Tip {
            name: child.attr("name").unwrap_or_default().to_string(),
            group: values
                .and_then(|node| node.attr("LoadingGroup"))
                .unwrap_or_default()
                .to_string(),
            title: word(title, "TitleSrc"),
            body: word(text, "StringSrc"),
            body_id: text
                .and_then(|node| node.attr("StringSrc"))
                .unwrap_or_default()
                .to_string(),
            title_at: [number(title, "TitleX"), number(title, "TitleY")],
            body_at: [number(text, "StringX"), number(text, "StringY")],
            wrap: number(text, "StringLimit"),
            line_gap: number(text, "StringGap"),
            help: values
                .and_then(|node| node.attr("ShowHelp"))
                .is_some_and(|value| value.eq_ignore_ascii_case("true")),
            image: values
                .and_then(|node| node.attr("ImageSrc"))
                .map(str::to_string),
        });
    }
}

/// Puts `own`'s words in place of the tips' they replace, in the language of `strings`, or
/// in English for a language this build has no file of.
pub fn reword(tips: &mut [Tip], own: &[OwnTip], strings: &StringTable) {
    let english = oag_ui::strings::project_table(None);
    let word = |id: &str| {
        strings
            .get(id)
            .or_else(|| english.get(id))
            .map(str::to_string)
    };
    for tip in tips {
        let Some(own) = own.iter().find(|own| own.replaces == tip.body_id) else {
            continue;
        };
        tip.body = word(own.body);
        if let Some(title) = own.title {
            tip.title = word(title);
        }
    }
}

impl TipSet {
    /// Whether `race` may show `tip`.
    #[must_use]
    pub fn eligible(&self, tip: &Tip, race: &TipRace) -> bool {
        let named = |name: &str| tip.name.eq_ignore_ascii_case(name);
        self.card
            .groups
            .iter()
            .filter(|(group, _)| tip.group.eq_ignore_ascii_case(group))
            .all(|(_, rule)| match *rule {
                TipRule::WeaponlessOnly(only) => !race.weaponless || named(only),
                TipRule::WeaponlessRefuses(refused) => !race.weaponless || !named(refused),
                TipRule::GameType(types) => types
                    .iter()
                    .position(|name| named(name))
                    .is_none_or(|at| at == race.game as usize),
                TipRule::NetworkRefuses(refused) => !race.game.network() || !named(refused),
                TipRule::SpeedClass => named(&race.class),
            })
    }

    /// The tip a race shows: the original's draw, a random record and then the next accepted
    /// one after it. `draw` seeds it, as the feature draw of a title with features.
    #[must_use]
    pub fn pick(&self, race: &TipRace, draw: u64) -> Option<usize> {
        let count = self.tips.len();
        if count == 0 {
            return None;
        }
        let start = oag_core::rng::Rng::new(draw).next_u32() as usize % count;
        (0..count)
            .map(|step| (start + step) % count)
            .find(|&at| self.eligible(&self.tips[at], race))
    }
}

/// One picked tip, ready to draw.
#[derive(Debug)]
pub struct ShownTip {
    card: TipCard,
    grid: Space,
    name: String,
    title: Option<String>,
    title_at: [f32; 2],
    body: Vec<String>,
    body_at: [f32; 2],
    help: Vec<String>,
    loading: Option<String>,
    line_gap: f32,
    picture: Option<edges::Placed>,
}

impl ShownTip {
    /// The tip picked for `race`, and the sheet its picture is in. The sheet is `None` when
    /// the tip authors no picture or it does not decode, which is logged and draws nothing.
    ///
    /// `body_face` wraps the body and `title_face` the help line, as the original picks them.
    #[must_use]
    pub fn new(
        set: &TipSet,
        race: &TipRace,
        draw: u64,
        body_face: &Atlas,
        title_face: &Atlas,
    ) -> Option<(Self, Option<Sheet>)> {
        let at = set.pick(race, draw)?;
        Self::of(set, at, race, body_face, title_face)
    }

    /// [`Self::new`] for the tip at `at`, whether or not `race` would pick it.
    #[must_use]
    pub fn of(
        set: &TipSet,
        at: usize,
        race: &TipRace,
        body_face: &Atlas,
        title_face: &Atlas,
    ) -> Option<(Self, Option<Sheet>)> {
        let tip = set.tips.get(at)?;
        let card = set.card;
        if set.pictures.pending() {
            log::warn!(
                "loading tip {}: its picture is not read yet; none drawn",
                tip.name
            );
        }
        let (sheet, picture) = set
            .pictures
            .get(at)
            .and_then(|blob| placed(blob, set.pictures.ground(), &tip.name))
            .unzip();
        let (sx, sy) = factor(set.grid);
        let place = |[x, y]: [f32; 2]| [x * sx, y * sy];
        let at = |own: [Option<f32>; 2], default: [f32; 2]| {
            place([own[0].unwrap_or(default[0]), own[1].unwrap_or(default[1])])
        };
        let wrap = |face: &Atlas, text: Option<&String>, width: f32| {
            text.map_or_else(Vec::new, |text| wrap(face, text, 1.0, width * sx))
        };
        let width = tip.wrap.unwrap_or(card.wrap);
        let help = set
            .help
            .as_ref()
            .filter(|_| tip.help && !race.game.network());
        Some((
            Self {
                card,
                grid: set.grid,
                name: tip.name.clone(),
                title: tip.title.clone(),
                title_at: at(tip.title_at, card.title_at),
                body: wrap(body_face, tip.body.as_ref(), width),
                body_at: at(tip.body_at, card.body_at),
                help: wrap(title_face, help, card.wrap),
                loading: set.loading.clone(),
                line_gap: tip.line_gap.unwrap_or(card.line_gap),
                picture,
            },
            sheet,
        ))
    }

    /// The tip's `name` attribute.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Carries `list`, [`Self::draw_list`]'s, to the edges of a `viewport` of another shape:
    /// see [`edges`].
    pub fn fit(&self, list: &mut Vec<Draw>, viewport: (f32, f32, f32, f32)) {
        // No tolerance: the PSP's grid is narrower than 16:9 by a strip a player sees.
        let side = oag_ui::bands::extra_columns(self.grid, viewport);
        let side = if side > NO_SIDE { side } else { 0.0 };
        let extra = oag_ui::bands::extra_rows(self.grid, viewport);
        if side <= 0.0 && extra <= 0.0 {
            return;
        }
        // The fill behind everything is the window's to grow; the card hangs from its top.
        for draw in list.iter_mut().skip(1) {
            draw.shift_y(-extra);
        }
        if let Some(picture) = self.picture
            && let Some(sprite) = list.get_mut(1)
        {
            let carried = picture.carry(sprite, side, 2.0 * extra);
            list.splice(2..2, carried);
        }
    }

    /// The grid [`Self::draw_list`] is laid out in.
    #[must_use]
    pub fn space(&self) -> Space {
        self.grid
    }

    /// The screen under the wave, faded to `fade`: the picture, then the words. The title, help
    /// line and word draw in the `Title` face, the body in the primary one.
    #[must_use]
    pub fn draw_list(&self, fade: f32) -> Vec<Draw> {
        let (width, height) = self.grid.size;
        let (sx, sy) = factor(self.grid);
        let dim = |colour: [f32; 4]| [colour[0], colour[1], colour[2], colour[3] * fade];
        let mut out = vec![Draw::Fill {
            rect: [0.0, 0.0, width, height],
            color: [0.0, 0.0, 0.0, 1.0],
        }];
        if let Some(picture) = self.picture {
            out.push(Draw::Sprite {
                rect: [
                    0.0,
                    0.0,
                    self.card.picture[0] * sx,
                    self.card.picture[1] * sy,
                ],
                uv: picture.picture,
                color: dim([1.0; 4]),
            });
        }
        for (row, line) in self.body.iter().enumerate() {
            out.push(Draw::Text {
                x: self.body_at[0],
                y: self.body_at[1] + row as f32 * self.line_gap,
                scale: 1.0,
                color: dim([1.0; 4]),
                border: None,
                align: Align::Left,
                text: line.clone(),
                wrap_width: None,
            });
        }
        let faced = |x: f32, y: f32, size: f32, color: [f32; 4], text: &str| Draw::FacedText {
            role: oag_ui::language::roles::TITLE,
            x,
            y,
            scale: size,
            color: dim(color),
            border: None,
            align: Align::Left,
            text: text.to_string(),
            wrap_width: None,
        };
        let (_, help_at) = self.card.help;
        let help_at = [help_at[0] * sx, help_at[1] * sy];
        for (row, line) in self.help.iter().enumerate() {
            out.push(faced(
                help_at[0],
                help_at[1] + row as f32 * self.line_gap,
                1.0,
                [1.0; 4],
                line,
            ));
        }
        if let Some(title) = &self.title {
            out.push(faced(
                self.title_at[0],
                self.title_at[1],
                self.card.title_scale,
                self.card.title_colour,
                title,
            ));
        }
        if let Some(loading) = &self.loading {
            let (_, at) = self.card.loading;
            let at = [at[0] * sx, at[1] * sy];
            // The title's scale is still set when the original draws the word.
            let size = self.card.title_scale;
            out.push(faced(at[0], at[1], size, [0.0, 0.0, 0.0, 1.0], loading));
        }
        out
    }
}

fn picture_sheet(
    blob: &[u8],
    extra: Vec<oag_hud::sprite::DecodedImage>,
    report: &mut Vec<String>,
) -> Sheet {
    Sheet::build_replaced(&[(PICTURE.to_string(), blob.to_vec())], extra, report)
}

/// The sheet of one tip's picture and its two fades, `None` when it does not decode.
fn placed(blob: &[u8], ground: &[[u8; 4]], name: &str) -> Option<(Sheet, edges::Placed)> {
    let mut report = Vec::new();
    let sheet = picture_sheet(blob, Vec::new(), &mut report);
    for line in report.drain(..) {
        log::debug!("loading tip {name}: {line}");
    }
    let Some(texels) = edges::Texels::of(&sheet, PICTURE) else {
        log::warn!("loading tip {name}: its picture does not decode; none drawn");
        return None;
    };
    let image = |src: &str, width: usize, height: usize, rgba| oag_hud::sprite::DecodedImage {
        src: src.to_string(),
        width: width as u32,
        height: height as u32,
        rgba,
        quad_extent: None,
        quad_centre: None,
        blend: None,
    };
    let mut fades = vec![image(
        LEFT,
        texels.left_columns(),
        texels.height,
        edges::left(&texels),
    )];
    if ground.len() == texels.width {
        fades.push(image(
            BELOW,
            texels.width,
            texels.below_rows(),
            edges::below(&texels, ground),
        ));
    }
    // The sheet grows to exactly four times the height the picture alone takes, so a
    // texture coordinate divides out to the same value as without the fades.
    let gutter = (sheet.height as usize).saturating_sub(texels.height);
    let taken: usize = fades.iter().map(|fade| fade.height as usize + gutter).sum();
    if let Some(rows) = (3 * sheet.height as usize).checked_sub(taken + gutter) {
        for (at, rows) in padding(rows, gutter).into_iter().enumerate() {
            let name = format!("loading tip padding {at}");
            fades.push(image(&name, 1, rows, vec![0; rows * 4]));
        }
    }
    let sheet = picture_sheet(blob, fades, &mut report);
    let whole = |name: &str| {
        sheet
            .get(name)
            .map(|at| at.sheet_rect([0.0, 0.0, at.width as f32, at.height as f32]))
    };
    let placed = edges::Placed {
        size: [texels.width as f32, texels.height as f32],
        picture: whole(PICTURE)?,
        below: whole(BELOW),
        left: whole(LEFT)?,
    };
    Some((sheet, placed))
}

/// The tallest piece of the padding: a console's sheet is cut into textures at most this high.
const PADDING_PIECE: usize = 256;

/// The heights of the pictures that fill `rows` rows as one of that height would, each at most
/// [`PADDING_PIECE`] and `gutter` rows apart.
fn padding(mut rows: usize, gutter: usize) -> Vec<usize> {
    let mut pieces = Vec::new();
    while rows > PADDING_PIECE {
        // Never a remainder of the gutter alone, which no picture could fill.
        let piece = if rows - PADDING_PIECE <= gutter {
            PADDING_PIECE - 1
        } else {
            PADDING_PIECE
        };
        pieces.push(piece);
        rows -= piece + gutter;
    }
    pieces.push(rows);
    pieces
}

/// How a PSP-screen position scales onto `grid`.
fn factor(grid: Space) -> (f32, f32) {
    (grid.size.0 / SCREEN.0, grid.size.1 / SCREEN.1)
}

/// The original's line break (`FUN_08919cf8`): a word moves to the next line when the cursor
/// plus the word **and the space after it** passes `limit`. The last word of a paragraph has no
/// space after it.
fn wrap(face: &Atlas, text: &str, scale: f32, limit: f32) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        let mut line = String::new();
        let mut words = paragraph.split(' ').peekable();
        while let Some(word) = words.next() {
            if line.is_empty() {
                line.push_str(word);
                continue;
            }
            let space = if words.peek().is_some() { " " } else { "" };
            let candidate = format!("{line} {word}{space}");
            if font::measure(face, &candidate) * scale > limit {
                lines.push(std::mem::replace(&mut line, word.to_string()));
            } else {
                line.push(' ');
                line.push_str(word);
            }
        }
        lines.push(line);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn padding_pieces_fill_their_rows_and_fit_a_console_texture() {
        for rows in 1..2000 {
            let pieces = padding(rows, 1);
            assert_eq!(
                pieces.iter().sum::<usize>() + pieces.len() - 1,
                rows,
                "{rows}"
            );
            assert!(
                pieces
                    .iter()
                    .all(|piece| (1..=PADDING_PIECE).contains(piece)),
                "{rows}: {pieces:?}"
            );
        }
    }

    /// The break counts the space after a word against the limit, so a line that would fit
    /// its last word without one is broken before it, and the final word is not.
    #[test]
    fn a_word_wraps_on_its_own_width_plus_the_space_after_it() {
        let face = Atlas::build();
        let limit = font::measure(&face, "aa bb");
        assert_eq!(wrap(&face, "aa bb cc", 1.0, limit), ["aa", "bb cc"]);
        assert_eq!(wrap(&face, "aa bb", 1.0, limit), ["aa bb"]);
    }

    #[test]
    fn the_pick_walks_on_from_a_refused_record() {
        let tip = |name: &str, group: &str| Tip {
            name: name.to_string(),
            group: group.to_string(),
            title: None,
            body: None,
            body_id: String::new(),
            title_at: [None; 2],
            body_at: [None; 2],
            wrap: None,
            line_gap: None,
            help: false,
            image: None,
        };
        let set = TipSet {
            card: oag_pulse::loading::TIP_CARD,
            tips: vec![tip("Rocket", "Pickup"), tip("Turbo", "Pickup")],
            grid: Space::PSP,
            help: None,
            loading: None,
            pictures: Pictures::default(),
        };
        let race = TipRace::of(oag_race::Mode::TimeTrial, GameKind::Racebox, "Venom");
        assert!((0..16).all(|draw| set.pick(&race, draw) == Some(1)));
    }
}
