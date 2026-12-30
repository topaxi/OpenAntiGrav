//! The LICENCES screen: what the build links or carries, and under which terms
//! (`docs/tools/licences.md`).
//!
//! The data is `assets/ui/licences.toml`, written by `scripts/gen-licences.py`; a console
//! program carries its port's list as compressed records baked from that port's file by
//! `build.rs`, so it links no TOML reader for it. Two things read it here: [`rows`] makes one menu row per component of this build for the LICENCES list
//! page (`oag_ui::menu`'s `items.rs`), and [`Reader`] is the scrolling text a row opens, with
//! the component's copyright lines and its whole licence text. The list page's own scrolling,
//! pointer and back come from the menus; [`Reader`] scrolls with [`oag_ui::kinetic`], the way
//! every other drag-scrolled view does.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use oag_gameplay::input::{Button, Input};
use oag_ui::font::{self, Atlas, Pens};
use oag_ui::frontend::{Align, Draw};
use oag_ui::kinetic::{Extent, Kinetic};
use oag_ui::language::StringTable;
use oag_ui::language::roles::DEFAULT as BODY_FACE;
use oag_ui::menu::nav::{Dir, Nav};
use oag_ui::menu::{Choice, Definition, RowItem, Skin, ValueSource};
use oag_ui::pointer::{Pointer, contains};
use oag_ui::roles::Roles;
#[cfg(not(any(target_os = "psp", target_os = "horizon")))]
use serde::Deserialize;

use crate::prompt::{NavLog, Outcome};

/// The generated list, read at build time so the binary carries what it is bound to show.
/// A console port links other crates than the desktop's builds, so it carries its own.
#[cfg(not(any(target_os = "psp", target_os = "horizon")))]
const DATA: &str = include_str!("../../../assets/ui/licences.toml");
#[cfg(target_os = "psp")]
const DATA: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/licences-psp.bin"));
#[cfg(target_os = "horizon")]
const DATA: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/licences-3ds.bin"));

#[cfg(any(test, target_os = "psp", target_os = "horizon"))]
#[allow(dead_code)] // `build.rs` writes with the other half of it
mod records;

/// The id of the list page in `assets/ui/menu.toml`.
pub const PAGE: &str = "licences";
/// The setting of its template row, which each row's own extends: nothing stores it.
pub const ITEM: &str = "licences.row";

/// Longest label and value a list row draws before it is cut with `...`: the reader shows
/// them whole. What fits beside each other in Pulse's menu face on a 480-wide page.
const NAME_CHARS: usize = 19;
const LICENSE_CHARS: usize = 15;
const DETAIL_CHARS: usize = 60;

/// One thing linked into or carried by a build.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    not(any(target_os = "psp", target_os = "horizon")),
    derive(Deserialize)
)]
pub struct Component {
    pub name: String,
    /// Empty for what is not a crate.
    #[cfg_attr(not(any(target_os = "psp", target_os = "horizon")), serde(default))]
    pub version: String,
    /// The SPDX expression.
    pub license: String,
    /// The package's own copyright lines, its authors where it has none, its repository where
    /// it names neither.
    #[cfg_attr(not(any(target_os = "psp", target_os = "horizon")), serde(default))]
    pub copyright: Vec<String>,
    /// Where its source is.
    #[cfg_attr(not(any(target_os = "psp", target_os = "horizon")), serde(default))]
    pub source: String,
    /// Keys of the texts in [`Document::text`] to show: an SPDX id, or `<file>#<digest>` for
    /// a file of the component's own.
    #[cfg_attr(not(any(target_os = "psp", target_os = "horizon")), serde(default))]
    pub texts: Vec<String>,
    /// The builds that carry it; empty for the project itself, which every build is.
    #[cfg_attr(not(any(target_os = "psp", target_os = "horizon")), serde(default))]
    pub targets: Vec<String>,
    /// Text of its own, shown whole.
    #[cfg_attr(not(any(target_os = "psp", target_os = "horizon")), serde(default))]
    pub notice: Option<String>,
}

/// The whole of `assets/ui/licences.toml`.
#[derive(Debug, Clone)]
#[cfg_attr(
    not(any(target_os = "psp", target_os = "horizon")),
    derive(Deserialize)
)]
pub struct Document {
    #[cfg(not(any(target_os = "psp", target_os = "horizon")))]
    #[cfg_attr(
        not(any(target_os = "psp", target_os = "horizon")),
        serde(rename = "toml-schema")
    )]
    header: Option<oag_schema::Header>,
    /// Every build label the file speaks of.
    pub targets: Vec<String>,
    /// This project itself.
    pub project: Component,
    /// Everything else.
    #[cfg_attr(
        not(any(target_os = "psp", target_os = "horizon")),
        serde(rename = "component")
    )]
    pub components: Vec<Component>,
    /// Each licence text, by SPDX id or `<file>#<digest>`.
    pub text: BTreeMap<String, String>,
}

impl Document {
    /// Reads the file, refusing one of another kind or version.
    ///
    /// # Errors
    ///
    /// A TOML error, or a `[toml-schema]` header that is not this kind's.
    #[cfg(not(any(target_os = "psp", target_os = "horizon")))]
    pub fn parse(text: &str) -> Result<Self, String> {
        let document: Self = toml::from_str(text).map_err(|error| error.to_string())?;
        oag_schema::check(document.header.as_ref(), "licences", 1).map_err(|e| e.to_string())?;
        Ok(document)
    }

    /// The embedded file read anew, for a host that keeps none of it between two looks
    /// (`docs/tools/licences.md`, "On the consoles").
    ///
    /// # Panics
    ///
    /// As [`Self::embedded`].
    #[must_use]
    pub fn this_builds() -> Self {
        #[cfg(not(any(target_os = "psp", target_os = "horizon")))]
        let document = Self::parse(DATA).unwrap_or_else(|e| panic!("licences.toml: {e}"));
        #[cfg(any(target_os = "psp", target_os = "horizon"))]
        let document = Self::unpack(DATA).expect("the licence records `build.rs` baked");
        document
    }

    /// The document `build.rs` baked from one port's file; `None` for data it did not write.
    #[cfg(any(test, target_os = "psp", target_os = "horizon"))]
    fn unpack(packed: &[u8]) -> Option<Self> {
        let mut bytes = Vec::new();
        std::io::Read::read_to_end(&mut flate2::read::ZlibDecoder::new(packed), &mut bytes).ok()?;
        let mut read = records::Read(&bytes);
        let targets = read.strings()?;
        let mut components = Vec::new();
        for _ in 0..read.count()? {
            components.push(Component {
                name: read.string()?,
                version: read.string()?,
                license: read.string()?,
                copyright: read.strings()?,
                source: read.string()?,
                texts: read.strings()?,
                targets: read.strings()?,
                notice: Some(read.string()?).filter(|notice| !notice.is_empty()),
            });
        }
        let mut text = BTreeMap::new();
        for _ in 0..read.count()? {
            text.insert(read.string()?, read.string()?);
        }
        let project = components.first()?.clone();
        Some(Self {
            #[cfg(not(any(target_os = "psp", target_os = "horizon")))]
            header: None,
            targets,
            project,
            components: components.split_off(1),
            text,
        })
    }

    /// The embedded file.
    ///
    /// # Panics
    ///
    /// If the committed file does not parse, which `every_component_has_its_texts` refuses.
    #[must_use]
    pub fn embedded() -> &'static Self {
        static DOCUMENT: OnceLock<Document> = OnceLock::new();
        DOCUMENT.get_or_init(Self::this_builds)
    }

    /// What a build labelled `target` carries: the project first, then each component, in the
    /// file's order.
    #[must_use]
    pub fn shipped(&self, target: &str) -> Vec<&Component> {
        std::iter::once(&self.project)
            .chain(
                self.components
                    .iter()
                    .filter(|c| c.targets.iter().any(|t| t == target)),
            )
            .collect()
    }
}

/// This build's label in [`Document::targets`].
#[must_use]
pub const fn this_build() -> &'static str {
    if cfg!(target_os = "psp") {
        "psp"
    } else if cfg!(target_os = "horizon") {
        "3ds"
    } else if cfg!(target_arch = "wasm32") {
        "web"
    } else if cfg!(target_os = "android") {
        "android"
    } else if cfg!(target_os = "ios") {
        "ios"
    } else if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    }
}

fn cut(text: &str, chars: usize) -> String {
    if text.chars().count() <= chars {
        return text.to_string();
    }
    let mut out: String = text.chars().take(chars - 3).collect();
    out.push_str("...");
    out
}

/// An expression as short as a list column holds it: alternatives joined with a comma, an
/// exception marked `+LLVM`. The reader shows it as declared.
fn short_license(expression: &str) -> String {
    cut(
        &expression
            .replace(" WITH LLVM-exception", "+LLVM")
            .replace("-or-later", "+")
            .replace(" OR ", ", ")
            .replace(" AND ", " + ")
            .replace('/', ", "),
        LICENSE_CHARS,
    )
}

/// A component's name with its version.
#[must_use]
pub fn heading(component: &Component) -> String {
    format!("{} {}", component.name, component.version)
        .trim_end()
        .to_string()
}

/// One list row per component of this build. The row's id is the component's place in
/// [`Document::shipped`], which is what [`component_of`] reads back.
#[must_use]
pub fn rows() -> Vec<RowItem> {
    rows_of(Document::embedded(), this_build())
}

/// [`rows`] of `document`, for the build labelled `target`.
#[must_use]
pub fn rows_of(document: &Document, target: &str) -> Vec<RowItem> {
    let shipped = document.shipped(target);
    let mut named: BTreeMap<&str, usize> = BTreeMap::new();
    for component in &shipped {
        *named.entry(component.name.as_str()).or_default() += 1;
    }
    shipped
        .iter()
        .enumerate()
        .map(|(place, component)| RowItem {
            id: place.to_string(),
            label: label_of(component, named[component.name.as_str()] > 1),
            detail: Some(cut(&detail(component), DETAIL_CHARS)),
            values: vec![Choice::labelled("read", short_license(&component.license))],
            current: "read".to_string(),
        })
        .collect()
}

/// A row's name, cut to the column. Two versions of one crate are two rows, so those carry
/// the version, the name giving way to it.
fn label_of(component: &Component, twice: bool) -> String {
    if !twice {
        return cut_middle(&component.name, NAME_CHARS);
    }
    let version = &component.version;
    let room = NAME_CHARS.saturating_sub(version.chars().count() + 1);
    format!("{} {version}", cut_middle(&component.name, room.max(8)))
}

/// [`cut`] keeping the end of the name too: families of crates share their start.
fn cut_middle(name: &str, chars: usize) -> String {
    let count = name.chars().count();
    if count <= chars {
        return name.to_string();
    }
    let head = (chars - 3) / 2;
    let tail = chars - 3 - head;
    let start: String = name.chars().take(head).collect();
    let end: String = name.chars().skip(count - tail).collect();
    format!("{start}...{end}")
}

/// The line under the selected row: the version, then the first holder.
fn detail(component: &Component) -> String {
    let holder = component.copyright.first().map_or("", String::as_str);
    if component.version.is_empty() {
        holder.to_string()
    } else {
        format!("{} - {holder}", component.version)
    }
}

/// Replaces the list page's template row with [`rows`].
pub fn expand(definition: &mut Definition) {
    expand_from(definition, Document::embedded());
}

/// [`expand`] with `document`'s rows, which the definition copies.
pub fn expand_from(definition: &mut Definition, document: &Document) {
    definition.expand_rows(ValueSource::LicenceList, &rows_of(document, this_build()));
}

/// The component of the row `id` that [`rows`] made.
#[must_use]
pub fn component_of(id: &str) -> Option<&'static Component> {
    component_in(Document::embedded(), id)
}

/// [`component_of`] in `document`.
#[must_use]
pub fn component_in<'a>(document: &'a Document, id: &str) -> Option<&'a Component> {
    let place: usize = id.parse().ok()?;
    document.shipped(this_build()).get(place).copied()
}

/// The words the reader draws, already in the player's language.
#[derive(Debug, Clone)]
pub struct Labels {
    /// Before the SPDX expression.
    pub license: String,
    /// Before the source address.
    pub source: String,
    /// The way out, a click target.
    pub back: String,
}

impl Labels {
    /// The words in `strings`' language, English where it has none.
    #[must_use]
    pub fn read(strings: &StringTable) -> Self {
        let say = |id: &str, english: &str| strings.get_or_fallback(id, english).to_string();
        Self {
            license: say("OAG_LICENCES_LICENCE", "LICENCE:"),
            source: say("OAG_LICENCES_SOURCE", "SOURCE:"),
            back: say("OAG_MENU_BACK", "BACK"),
        }
    }
}

/// One line of the reader.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Line {
    text: String,
    heading: bool,
}

/// The lines a licence text or notice reads as on a screen `width` wide: paragraphs of the
/// source's hard-wrapped lines are rejoined and wrapped again, a list item or copyright line
/// keeping a line of its own.
fn reflow(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut paragraph = String::new();
    let flush = |paragraph: &mut String, out: &mut Vec<String>| {
        if !paragraph.is_empty() {
            out.push(std::mem::take(paragraph));
        }
    };
    for raw in text.lines() {
        let line = raw.trim();
        let rule = !line.is_empty() && line.chars().all(|c| matches!(c, '-' | '=' | '*' | '_'));
        if line.is_empty() {
            flush(&mut paragraph, &mut out);
            if out.last().is_some_and(|last| !last.is_empty()) {
                out.push(String::new());
            }
            continue;
        }
        if rule {
            flush(&mut paragraph, &mut out);
            continue;
        }
        let starts_item = line.starts_with("* ")
            || line.starts_with("- ")
            || line.starts_with('(')
            || line.starts_with("Copyright")
            || line.starts_with('#')
            || line
                .split_once(['.', ')'])
                .is_some_and(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
        if starts_item {
            flush(&mut paragraph, &mut out);
        }
        if !paragraph.is_empty() {
            paragraph.push(' ');
        }
        paragraph.push_str(line.trim_start_matches('#').trim_start());
    }
    flush(&mut paragraph, &mut out);
    while out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    out
}

/// Cuts a word that is wider than a line (an address) into pieces that fit.
fn fit_words(atlas: &Atlas, text: &str, scale: f32, width: f32, pens: Pens) -> String {
    let fits = |word: &str| font::run_width(atlas, word, scale, pens) <= width;
    let mut words = Vec::new();
    for word in text.split_whitespace() {
        let mut rest = word;
        while !fits(rest) && rest.chars().count() > 1 {
            let mut end = 0;
            for (at, c) in rest.char_indices() {
                if !fits(&rest[..at + c.len_utf8()]) {
                    break;
                }
                end = at + c.len_utf8();
            }
            let end = end.max(rest.chars().next().map_or(1, char::len_utf8));
            words.push(rest[..end].to_string());
            rest = &rest[end..];
        }
        words.push(rest.to_string());
    }
    words.join(" ")
}

/// Body lines on a screen, in the `Default` face: small enough that a licence's paragraph is
/// not a few words a line, large enough to read on a handheld.
const BODY_LINES: f32 = 21.0;
/// The name and the BACK words against the body text.
const TITLE_SIZE: f32 = 1.4;
/// Space between body lines, in body line heights.
const LEADING: f32 = 1.1;
/// The screen's side margin, of its width.
const MARGIN: f32 = 0.06;
/// Lines a wheel detent moves.
const WHEEL_LINES: f32 = 3.0;

/// Where the reader's parts go, in the screen's grid, fixed when it opens.
#[derive(Debug, Clone, Copy)]
struct Layout {
    left: f32,
    width: f32,
    title_y: f32,
    body_y: f32,
    pitch: f32,
    visible: usize,
    footer_y: f32,
    /// The BACK words' click target.
    back: [f32; 4],
    body_scale: f32,
}

impl Layout {
    fn of(skin: &Skin, body: &Atlas) -> Self {
        let (width, height) = skin.space().size;
        let left = width * MARGIN;
        let body_line = height / BODY_LINES;
        let body_scale = body_line / body.line_height;
        let pitch = body_line * LEADING;
        let line = body_line * TITLE_SIZE;
        let title_y = height * 0.05;
        let body_y = title_y + line * 1.3;
        let footer_y = height - line * 1.5;
        let visible = ((footer_y - body_y - pitch * 0.5) / pitch).floor().max(1.0) as usize;
        Self {
            left,
            width: width - left * 2.0,
            title_y,
            body_y,
            pitch,
            visible,
            footer_y,
            back: [left, footer_y, width * 0.25, line * 1.2],
            body_scale,
        }
    }
}

/// The scrolling text of one component.
#[derive(Debug, Clone)]
pub struct Reader {
    layout: Layout,
    title: String,
    lines: Vec<Line>,
    back_label: String,
    roles: Roles,
    kinetic: Kinetic,
    navs: NavLog,
}

impl Reader {
    /// The reader of `component`, wrapped for the skin's screen in `atlas`, the face the
    /// `Default` role draws in.
    #[must_use]
    pub fn new(component: &Component, labels: &Labels, skin: &Skin, atlas: &Atlas) -> Self {
        Self::of(Document::embedded(), component, labels, skin, atlas)
    }

    /// [`Self::new`] for a component of `document`, whose texts it copies.
    #[must_use]
    pub fn of(
        document: &Document,
        component: &Component,
        labels: &Labels,
        skin: &Skin,
        atlas: &Atlas,
    ) -> Self {
        let layout = Layout::of(skin, atlas);
        let pens = skin.pens();
        let scale = layout.body_scale;
        // Room for the scroll bar on the right.
        let width = layout.width - layout.pitch;
        let mut lines = Vec::new();
        let mut push = |text: &str, heading: bool| {
            if text.is_empty() {
                lines.push(Line {
                    text: String::new(),
                    heading,
                });
                return;
            }
            let fitted = fit_words(atlas, text, scale, width, pens);
            for part in font::wrap_pens(atlas, &fitted, scale, width, pens) {
                lines.push(Line {
                    text: part,
                    heading,
                });
            }
        };
        push(&format!("{} {}", labels.license, component.license), true);
        for line in &component.copyright {
            push(line, false);
        }
        if !component.source.is_empty() {
            push(&format!("{} {}", labels.source, component.source), false);
        }
        if let Some(notice) = &component.notice {
            push("", false);
            for line in reflow(notice) {
                push(&line, false);
            }
        }
        for id in &component.texts {
            let Some(text) = document.text.get(id) else {
                continue;
            };
            push("", false);
            push(id.split('#').next().unwrap_or(id), true);
            for line in reflow(text) {
                push(&line, false);
            }
        }
        Self {
            layout,
            title: heading(component),
            lines,
            back_label: labels.back.clone(),
            roles: Roles::default(),
            kinetic: Kinetic::new(0.0),
            navs: NavLog::default(),
        }
    }

    /// The buttons this screen backs out on, from `oag_title::Title::menu_buttons`.
    pub fn set_roles(&mut self, roles: Roles) {
        self.roles = roles;
    }

    /// The navigation sounds called for since the last call, oldest first.
    #[must_use]
    pub fn take_nav(&mut self) -> Vec<Nav> {
        self.navs.take()
    }

    /// The first line on screen.
    #[must_use]
    pub fn top(&self) -> usize {
        self.kinetic.offset().round().max(0.0) as usize
    }

    /// The component's name and version, over the text.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// How many lines the whole text wraps to.
    #[must_use]
    pub fn len(&self) -> usize {
        self.lines.len()
    }

    /// Whether there is no text, which no component has.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// The furthest the first line can go.
    fn last(&self) -> usize {
        self.len().saturating_sub(self.layout.visible)
    }

    fn extent(&self) -> Extent {
        Extent::rows(self.last() as f32)
    }

    fn step(&mut self, by: f32, dir: Dir) {
        let last = self.last() as f32;
        let at = self.kinetic.offset().round();
        let to = (at + by).clamp(0.0, last);
        if to != at {
            self.kinetic.set(to);
            self.navs.push(Nav::Moved(Some(dir)));
        }
    }

    /// One tick of the pad: up and down scroll a line, the shoulders, left, right and cross a
    /// screen; the back button leaves.
    pub fn update(&mut self, input: &mut Input) -> Outcome {
        if self.roles.take_back(input) {
            self.navs.push(Nav::Decline);
            return Outcome::Cancelled;
        }
        let page = self.layout.visible.saturating_sub(1).max(1) as f32;
        for (button, by, dir) in [
            (Button::Up, -1.0, Dir::Up),
            (Button::Down, 1.0, Dir::Down),
            (Button::L, -page, Dir::Up),
            (Button::R, page, Dir::Down),
            (Button::Left, -page, Dir::Up),
            (Button::Right, page, Dir::Down),
            (Button::Cross, page, Dir::Down),
        ] {
            if input.take(button) {
                self.step(by, dir);
            }
        }
        Outcome::Pending
    }

    /// One tick of the pointer: the wheel and a finger's drag scroll, the secondary button and
    /// a click on BACK leave.
    pub fn pointer(&mut self, pointer: &Pointer) -> Outcome {
        let layout = self.layout;
        if pointer.back {
            self.navs.push(Nav::Decline);
            return Outcome::Cancelled;
        }
        if pointer.scroll != 0 {
            let dir = if pointer.scroll > 0 {
                Dir::Down
            } else {
                Dir::Up
            };
            self.step(pointer.scroll as f32 * WHEEL_LINES, dir);
        }
        let extent = self.extent();
        let seen = self
            .kinetic
            .gesture(pointer, -pointer.drag.1 / layout.pitch, &extent);
        if seen.clicked
            && let Some(at) = seen.at
            && contains(layout.back, at)
        {
            self.navs.push(Nav::Decline);
            return Outcome::Cancelled;
        }
        Outcome::Pending
    }

    /// Lets a flicked text coast on for `dt` seconds.
    pub fn tick(&mut self, dt: f32) {
        let extent = self.extent();
        self.kinetic.tick(dt, &extent);
    }

    /// The screen: an opaque backing, the component's name, the lines in view, where the view
    /// is in the text and the way out.
    #[must_use]
    pub fn draw(&self) -> Vec<Draw> {
        let layout = self.layout;
        let sized = |x: f32, y: f32, size: f32, color: [f32; 4], align: Align, text: &str| {
            Draw::in_role(
                Some(BODY_FACE),
                x,
                y,
                layout.body_scale * size,
                color,
                align,
                text.to_string(),
            )
        };
        let body = |x: f32, y: f32, color: [f32; 4], align: Align, text: &str| {
            sized(x, y, 1.0, color, align, text)
        };
        let mut out = vec![
            // Past the screen's edges so no live menu shows in a letterbox bar.
            Draw::Fill {
                rect: [-4000.0, -4000.0, 8000.0, 8000.0],
                color: BACKING,
            },
            sized(
                layout.left,
                layout.title_y,
                TITLE_SIZE,
                HEADING,
                Align::Left,
                &self.title,
            ),
        ];
        let top = self.top().min(self.last());
        for (row, line) in self.lines.iter().skip(top).take(layout.visible).enumerate() {
            if line.text.is_empty() {
                continue;
            }
            out.push(body(
                layout.left,
                layout.body_y + row as f32 * layout.pitch,
                if line.heading { HEADING } else { BODY },
                Align::Left,
                &line.text,
            ));
        }
        if self.len() > layout.visible {
            let track = layout.pitch * layout.visible as f32;
            let size = track * layout.visible as f32 / self.len() as f32;
            let at = (track - size) * top as f32 / self.last() as f32;
            let x = layout.left + layout.width - layout.pitch * 0.25;
            out.push(Draw::Fill {
                rect: [x, layout.body_y, layout.pitch * 0.25, track],
                color: [1.0, 1.0, 1.0, 0.15],
            });
            out.push(Draw::Fill {
                rect: [
                    x,
                    layout.body_y + at,
                    layout.pitch * 0.25,
                    size.max(layout.pitch * 0.5),
                ],
                color: [1.0, 1.0, 1.0, 0.6],
            });
        }
        out.push(sized(
            layout.left,
            layout.footer_y,
            TITLE_SIZE,
            BODY,
            Align::Left,
            &self.back_label,
        ));
        out.push(body(
            layout.left + layout.width,
            layout.footer_y,
            BODY,
            Align::Right,
            &format!(
                "{}-{} / {}",
                top + 1,
                (top + layout.visible).min(self.len()),
                self.len()
            ),
        ));
        out
    }
}

const BACKING: [f32; 4] = [0.02, 0.02, 0.03, 1.0];
const BODY: [f32; 4] = [0.9, 0.9, 0.92, 1.0];
const HEADING: [f32; 4] = [1.0, 0.75, 0.3, 1.0];

#[cfg(test)]
mod tests;
