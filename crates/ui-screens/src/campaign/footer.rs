//! The front-end root's own footer fixtures: the `NavigationController`'s
//! `Confirm`/`Back` prompts and the scrolling tip ticker, both authored once
//! on the shared `FE Screen` (`Data\Plugins\PI001\GUI\Skin.xml` on Pulse,
//! `Data\Plugins\Frontend\Gui\Skin.xml` on Wipeout HD/Fury and Omega -
//! `Top FE Screen -> FE Screen -> BodgeScreenContainingNavigationController`
//! on the latter two, that literal wrapper name being the disc's own)
//! rather than on any individual navigable screen's own definition file.
//! Neither shape is one [`oag_ui::screen::Screens::collect_widgets`]
//! recognises at all - `NavigationController` and `TextInfo` fall through
//! its match to the catch-all arm, children and all.
//!
//! Read directly off the raw parsed tree (`oag_tables::fexml::parse`'s
//! `Node`) instead of through that model, because the model has no way to
//! express either idiom even if the tag were recognised: a
//! `NavigationController` picks *per screen* which prompts to show, which
//! is not a fact any named `Screen` carries; and the ticker's own `TextInfo
//! type="bar"` is two alternating text buffers sharing one clip viewport,
//! not a single positioned widget with a string.
//!
//! **Where this build shows `Confirm`/`Back`, and on what evidence.**
//! `Cell Selection` (both Pulse's own screen and Wipeout HD/Fury's and
//! Omega's) shows both unconditionally - the one screen a PPSSPP capture
//! measured wanting them (`docs/ui/campaign-screens.md`'s 2026-09-14
//! pass), and neither title's own campaign screen file authors a
//! per-screen gate to read instead. Every ordinary menu page
//! (`crate::app::menu_stage::MenuStage::render` in `oag-game`) shows
//! `Confirm` always and `Back` only past this build's own tree root
//! (`Menu::depth() > 1`) - **chosen** for this build's own tree, which no
//! disc screen names, but corroborated rather than picked for symmetry:
//! see `docs/architecture/menus.md`'s "A mouse and a finger" section for
//! the `NavigationButtons` census and the two real RPCS3 captures that
//! measure the identical root/non-root split on the real title. HD/Fury's
//! own `EndRace Results`/`Menu`/`Rewards` each author their own *local*
//! `NavigationController` instead of using the shared one, with no `Back`
//! `Text` at all - read the same way, through
//! `oag_ui_screens::endrace::hd::hd_results_draw_list` and its siblings, not
//! through this module.
//!
//! **HD/Fury's own icon glyph draws, 2026-09-25, through its own atlas**
//! (Omega very likely too - unverified this pass, see
//! `oag_ui::language::roles::BUTTONS`'s own doc). Their
//! `ControlTextConfirmButton`/`BackButton` author
//! `font="buttons"` (`ps_buttons.fnt`/`PS_BUTTONS.fnt`) - a role this build
//! now loads through `oag_ui::language::roles::BUTTONS`
//! (`crate::shell::fonts::load_buttons_font`) the same way `Default` is,
//! into its own third GPU-side slot (`crate::render::Renderer::set_buttons_atlas`)
//! rather than the one `face_atlas_slot` already spends on `Title`/`Default`.
//! Used to be excluded here entirely, on the reasoning that a Greek-letter
//! fallback through the *wrong* atlas is worse than nothing per `CLAUDE.md`'s
//! "never invent" rule - which still holds, and is exactly why this reads a
//! dedicated atlas rather than routing through `Default`/`Title`. See
//! [`face_role`]'s own doc for the verification this rests on.
//!
//! # The ticker's own content is not authored at all
//!
//! `NewsItemBarText1`/`NewsItemBarText2` (the two alternating buffers) and
//! `NewsItemTagText` (a third, smaller label to their left) carry no
//! `idstring` and no literal `string` anywhere in `Skin.xml` - they are
//! filled at runtime, by a mechanism this build does not have. Per
//! `CLAUDE.md`'s "never invent what the assets already author": nothing
//! here invents a value for `NewsItemTagText` at all (it draws nothing, see
//! [`TickerLayout`]'s own doc), and [`ticker_draw`] only ever rotates
//! through disc strings the caller resolved honestly - see
//! `crate::app::campaign_stage::CampaignStage::ticker_tips` in `oag-game`
//! for the rule.

use std::collections::HashMap;

use oag_tables::fexml::Node;

use crate::picker::FaceScales;
use oag_ui::frontend::{Align, Draw};
use oag_ui::screen::{argb_to_rgba, parse_argb};

use flow::Flow;

/// Which of the legend's prompts a screen shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Prompts {
    pub confirm: bool,
    pub back: bool,
}

impl Prompts {
    pub const BOTH: Self = Self::back(true);

    /// `Confirm` always, `Back` as `back`: a screen that authors no mask.
    #[must_use]
    pub const fn back(back: bool) -> Self {
        Self {
            confirm: true,
            back,
        }
    }

    /// A screen's `NavigationButtons` mask (bit 0 `Confirm`, bit 1 `Back`), else `unauthored`.
    /// Pulse PS2's `Team SelectionSplit` authors `2` and shows `Back` alone on the original
    /// (`docs/ui/selection-screens.md`, "The original on two pads").
    #[must_use]
    pub fn of(mask: Option<u8>, unauthored: Self) -> Self {
        mask.map_or(unauthored, |mask| Self {
            confirm: mask & 1 != 0,
            back: mask & 2 != 0,
        })
    }

    fn shows(self, kind: PromptKind) -> bool {
        match kind {
            PromptKind::Confirm => self.confirm,
            PromptKind::Back => self.back,
            PromptKind::Navigation => true,
        }
    }
}

fn resolve<'a>(globals: &'a HashMap<String, String>, value: &'a str) -> Option<&'a str> {
    if value.is_empty() {
        return None;
    }
    match value.strip_prefix("FEGlobals->") {
        Some(key) => globals.get(key.trim()).map(String::as_str),
        None => Some(value),
    }
}

fn color_of(globals: &HashMap<String, String>, node: &Node) -> [f32; 4] {
    node.value("color")
        .and_then(|value| resolve(globals, value))
        .and_then(parse_argb)
        .map(argb_to_rgba)
        .unwrap_or([1.0, 1.0, 1.0, 1.0])
}

fn number(globals: &HashMap<String, String>, node: &Node, name: &str) -> Option<f32> {
    resolve(globals, node.value(name)?)?.trim().parse().ok()
}

fn face_scale(faces: &FaceScales, font: &str) -> f32 {
    match font.to_ascii_lowercase().as_str() {
        // `1.0`, not `faces.default` (a ratio against the `menu` role,
        // 13/22): a `"default"`-labelled prompt now draws through its own
        // `Default`-role atlas at that face's own native size, the same
        // fix `oag_title::HelpText::scale`'s own doc gives for the
        // identical shape one widget over - see [`face_role`].
        "default" => 1.0,
        "small" if faces.small_role.is_some() => 1.0,
        "small" => faces.small,
        _ => 1.0,
    }
}

/// [`face_role`], except that a `small` text draws in the glyph slot that holds the `small`
/// face when the title has one ([`FaceScales::small_role`]), at the face's own size
/// ([`face_scale`]).
pub(super) fn face_role_in(faces: &FaceScales, font: &str) -> Option<&'static str> {
    if font.eq_ignore_ascii_case("small")
        && let Some(role) = faces.small_role
    {
        return Some(role);
    }
    face_role(font)
}

/// The role a `font` value routes a [`Draw::in_role`] call to - `Default`
/// and `Buttons`, so far.
///
/// **`Default`**: it is the one Pulse face this build ever loads a second,
/// real atlas for (see `crates/ui-screens/src/shell/fonts.rs`'s `face_atlas_slot`),
/// because it is the one Pulse face with real lowercase glyph art -
/// `Pulse_20.fnt`/`Pulse_14.fnt` (`menu`/`small`) give every lowercase
/// codepoint the identical box its uppercase twin has, measured off both
/// pressings. A `"small"`-labelled prompt gains no lowercase from `Pulse_14`,
/// but its button glyphs are that face's own 17 px art: they draw through the
/// glyph slot that holds it ([`face_role_in`], `FaceScales::small_role`) and
/// not as `Pulse_20`'s 22 px glyph minified - see `docs/ui/menus-original.md`'s
/// "Two faces, not one swapped for the other" and "The footer's button glyphs are
/// Pulse_14's" sections.
///
/// **`Buttons`**: Wipeout HD/Fury's own `font="buttons"`,
/// `ps_buttons.fnt`/`PS_BUTTONS.fnt` (Omega very likely, unverified this
/// pass - see `oag_ui::language::roles::BUTTONS`'s own doc), a genuine second atlas
/// `crate::shell::fonts::load_buttons_font` loads through
/// `oag_ui::language::roles::BUTTONS` the same way `Default` is, into a
/// *third* GPU-side face slot (`crate::render::Renderer::set_buttons_atlas`)
/// rather than the one `face_atlas_slot` already spends on `Title`/`Default`,
/// because the two are needed in the same frame (a screen title and this
/// screen's own footer) and one slot cannot serve both. Verified against the
/// disc: a one-off read decodes real
/// circled-glyph art at the codepoints `FE_CONFIRM_BUTTON`/`FE_BACK_BUTTON`/
/// `DifficultyButtonIcon` resolve to (`ε`/`γ`/`δ`), a cross, a circle and a
/// square, matching the RPCS3 captures shape for shape (compared by eye, not a pixel
/// diff). **Not Pulse**: Pulse's own
/// `ControlTextConfirmButton`/`BackButton` author `font="small"`, not
/// `"buttons"` (`docs/ui/campaign-screens.md`'s "measured on RPCS3"
/// sections), so this never changes what Pulse draws.
///
/// `pub(super)`, not private: [`super::draw::text_draw`] routes `Grid
/// Selection`/`Cell Selection`'s own body text through the identical check,
/// once lane 7's own `Default`-role atlas made that mean something (see
/// `docs/ui/campaign-screens.md`'s "Every label on this screen still
/// renders upper-case" note, closed by that atlas landing) - which is also
/// what makes `Cell Selection`'s own `DifficultyButtonIcon` (`font="buttons"`,
/// a plain nested `Text` under `DifficultyButton`, no part of
/// `NavigationController` at all) draw through this same mapping with no
/// change to `draw.rs` itself.
pub(super) fn face_role(font: &str) -> Option<&'static str> {
    if font.eq_ignore_ascii_case("default") {
        return Some(oag_ui::language::roles::DEFAULT);
    }
    if font.eq_ignore_ascii_case("buttons") {
        return Some(oag_ui::language::roles::BUTTONS);
    }
    // Pure's `Scroll` and `Stats` roles resolve to the one file, `LTe50325.fnt`
    // (`oag_ui::language::roles`' table), so the one `Stats` glyph slot serves both.
    // A title with no such slot draws the text in the primary face, as before.
    if oag_ui::language::roles::names_stats(font) {
        return Some(oag_ui::language::roles::STATS);
    }
    None
}

/// Depth-first search for the first descendant (or `node` itself) named
/// `tag`, case-insensitively - `Node` carries no parent pointer and no
/// indexed lookup, so this is the plain way to reach a tag
/// `collect_widgets` never visits.
fn find_first<'a>(node: &'a Node, tag: &str) -> Option<&'a Node> {
    if node.name.eq_ignore_ascii_case(tag) {
        return Some(node);
    }
    node.children
        .iter()
        .find_map(|child| find_first(child, tag))
}

/// The first `<MiniText>` under `node` whose `idstring` is `id`.
fn find_minitext<'a>(node: &'a Node, id: &str) -> Option<&'a Node> {
    if node.name.eq_ignore_ascii_case("MiniText") && node.value("idstring") == Some(id) {
        return Some(node);
    }
    node.children
        .iter()
        .find_map(|child| find_minitext(child, id))
}

/// [`find_first`], also requiring the node's own `name` attribute - for
/// `Viewport name="TextInfoIsAlwaysLast"`, the one of several `Viewport`s on
/// `FE Screen` that clips the ticker's bar text.
fn find_named<'a>(node: &'a Node, tag: &str, name: &str) -> Option<&'a Node> {
    if node.name.eq_ignore_ascii_case(tag) && node.attr("name") == Some(name) {
        return Some(node);
    }
    node.children
        .iter()
        .find_map(|child| find_named(child, tag, name))
}

/// Which half of a `NavigationController` a [`Prompt`] belongs to - the
/// axis [`NavigationLegend::draw_gated`] filters on. Not carried by every
/// caller: [`NavigationLegend::draw`] draws every prompt regardless, the
/// same unconditional behaviour this module has always had.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PromptKind {
    Confirm,
    Back,
    /// HD's `NAVIGATION` entry: the d-pad glyph and its word, authored beside
    /// the controller rather than in it.
    Navigation,
}

/// How far above the legend's own row [`NavigationLegend::notice`] sits, in
/// the screen's own grid units. Chosen, not measured.
const NOTICE_LIFT: f32 = 56.0;

/// How tall [`NavigationLegend::reset_prompt`]'s tap target is, in grid units. Chosen, not
/// measured.
const RESET_HEIGHT: f32 = 20.0;

/// One `NavigationController` prompt - an icon glyph and its label, both
/// resolved through the string table already.
#[derive(Debug, Clone)]
struct Prompt {
    text: String,
    font: String,
    x: f32,
    y: f32,
    color: [f32; 4],
    kind: PromptKind,
    /// The widget's own authored `scale`, `1.0` when it names none - Pulse's
    /// four `Text`s never do, but Wipeout HD/Fury's own word half
    /// (`ControlTextConfirm`/`Back`) authors `scale="0.8"` on both the
    /// shared Bodge controller and every `EndRace_Definition.xml` copy,
    /// which was previously read and silently dropped: [`face_scale`] only
    /// ever answered from the widget's `font`, never its own `scale`.
    /// Multiplied into [`NavigationLegend::draw_prompt`]'s own scale rather
    /// than replacing it, so Pulse's font-keyed answer is unchanged (`1.0`
    /// there, a no-op) and HD's own authored shrink applies on top of it.
    scale: f32,
    /// Whether this is the button glyph half of a `Confirm`/`Back` pair, not its word.
    glyph: bool,
    /// The prompt's measured width, set by [`NavigationLegend::with_flow`]; `0.0` before.
    ink: f32,
}

/// `Confirm`/`Back`, off a `<NavigationController name="NavigationController">`
/// anywhere in `root`: two `Text` children carrying either half,
/// `ControlTextConfirmButton`/`ControlTextConfirm` or
/// `ControlTextBackButton`/`ControlTextBack`, each an idstring -
/// `FE_CONFIRM_BUTTON`/`FE_BACK_BUTTON` resolve to `"ε"`/`"γ"`, the
/// small-font glyphs for the cross/circle buttons, the same private-glyph
/// idiom `Cell Selection`'s own `HELP`/`CHANGE DIFFICULTY` row already draws
/// (there with a literal `β`/`δ` baked into the XML instead of an idstring -
/// the disc is not consistent about which). `FE_CONFIRM`/`FE_BACK` resolve
/// to the plain words `"Confirm"`/`"Back"`.
///
/// **Not Pulse-only.** Originally read only off Pulse's own `Skin.xml`
/// (`Data\Plugins\PI001\GUI\Skin.xml`'s `FE Screen`), this reads the
/// identical shape off Wipeout HD/Fury's own shared front-end root
/// (`Data\Plugins\Frontend\Gui\Skin.xml`) too - `Top FE Screen -> FE Screen
/// -> BodgeScreenContainingNavigationController` (that literal name is the
/// disc's own), six `Text` children rather than four: the same
/// `ControlTextConfirmButton`/`Confirm`/`BackButton`/`Back` plus
/// `ControlTextInviteButton`/`ControlTextInvite`, an online multiplayer
/// invite prompt (`StartEnabled="false"` on the disc, and irrelevant here
/// regardless - multiplayer is out of scope). [`Self::read`] filters by the
/// widget's own `name` attribute to exactly the four `ControlText*` names
/// above, not "any `Text` with an idstring" - without that filter, HD's
/// `EndRace Results` screen would also pull in its own
/// `RecordsCycleButton`/`RecordsCycle` (a leaderboard-cycle button, same
/// online-only shape, sitting in that screen's own *local*
/// `NavigationController` beside its Confirm prompt - see
/// `oag_ui_screens::endrace::hd::hd_results_draw_list`'s own doc for where that
/// pair is excluded a second time, by name, in the ordinary text-widget
/// path once `oag_ui::screen::Screens::collect_widgets` started walking
/// `NavigationController` at all).
#[derive(Debug, Clone, Default)]
pub struct NavigationLegend {
    prompts: Vec<Prompt>,
    /// How the prompts are laid out, when the title flows them ([`Self::with_flow`]); `None`
    /// draws every prompt at the x the skin authors.
    flow: Option<Flow>,
    /// The root's own `FE_SCREEN_TITLE` caption over the page title, where the
    /// file authors one - HD's. Drawn the way `Team Selection`'s headings are.
    caption: Option<crate::picker::hd::MiniText>,
    /// The footer tag's glow-mask stamp, where the root authors a `RealGlow` on it: Pulse's
    /// `NewsItemTagText` (`RealGlow="64"`). See [`TagGlow`].
    tag_glow: Option<TagGlow>,
    /// Where and how the player's tag is written, `<TextInfo type="tag">`.
    tag_text: Option<TagText>,
    /// The player's tag, drawn at [`Self::tag_text`]; empty draws nothing.
    tag: String,
}

/// The footer tag's authored place: `<TextInfo type="tag" x y scale color>`. The string is the
/// player's profile tag (`Self::set_tag`), as the original fills it at run time.
#[derive(Debug, Clone, Copy, PartialEq)]
struct TagText {
    x: f32,
    y: f32,
    scale: f32,
    color: [f32; 4],
}

/// The glow-mask stamp of the footer's tag, `<TextInfo type="tag">` over `NewsItemTagText`.
///
/// The value is authored (`RealGlow`); the box is not: the original fills the tag with a string at
/// run time and stamps that string's glyph quads, and ours has no string to draw there. The box is
/// what an EDRAM readout of Grid Selection measured, the same 392 pixels (28x14, one pixel up and
/// left of the authored `x`, `y`) on every Pulse screen it was read on (**measured**, confidence
/// 75: one string's extent, `docs/ui/campaign-screens.md`).
#[derive(Debug, Clone, Copy, PartialEq)]
struct TagGlow {
    rect: [f32; 4],
    value: u8,
}

/// The measured tag stamp's size and its offset from the authored position.
const TAG_GLOW_SIZE: [f32; 2] = [28.0, 14.0];
const TAG_GLOW_OFFSET: [f32; 2] = [-1.0, -1.0];

fn read_tag_text(root: &Node, globals: &HashMap<String, String>) -> Option<TagText> {
    fn tag_info(node: &Node) -> Option<&Node> {
        if node.name.eq_ignore_ascii_case("TextInfo") && node.value("type") == Some("tag") {
            return Some(node);
        }
        node.children.iter().find_map(tag_info)
    }
    let info = tag_info(root)?;
    Some(TagText {
        x: number(globals, info, "x")?,
        y: number(globals, info, "y")?,
        scale: number(globals, info, "scale").unwrap_or(1.0),
        color: color_of(globals, info),
    })
}

fn read_tag_glow(root: &Node, globals: &HashMap<String, String>) -> Option<TagGlow> {
    fn tag_info(node: &Node) -> Option<(&Node, &Node)> {
        let text = node
            .children_named("Text")
            .find(|text| text.attr("name") == Some("NewsItemTagText"));
        if let Some(text) = text
            && node.name.eq_ignore_ascii_case("TextInfo")
        {
            return Some((node, text));
        }
        node.children.iter().find_map(tag_info)
    }
    let (info, text) = tag_info(root)?;
    let value = number(globals, text, "RealGlow")?.clamp(0.0, 255.0) as u8;
    if value == 0 {
        return None;
    }
    let x = number(globals, info, "x").unwrap_or(0.0);
    let y = number(globals, info, "y").unwrap_or(0.0);
    Some(TagGlow {
        rect: [
            x + TAG_GLOW_OFFSET[0],
            y + TAG_GLOW_OFFSET[1],
            TAG_GLOW_SIZE[0],
            TAG_GLOW_SIZE[1],
        ],
        value,
    })
}

impl NavigationLegend {
    /// `root` is `oag_tables::fexml::parse`'s return over the front-end
    /// root's own *expanded* text (`oag_tables::fexml::text` on Pulse;
    /// plain UTF-8 on Wipeout HD/Fury and Omega, the same divergence
    /// `crate::campaign::load_hd`'s own doc gives for every other screen
    /// file) - not `oag_ui::screen::Screens::from_xml`, which never keeps the
    /// raw tree this needs. `globals` is that same parse's `FEGlobals`
    /// declarations - `oag_ui::screen::Screens::from_xml(xml).globals` reads
    /// them without needing this module to duplicate that collection pass.
    /// `None` when the file authors no `NavigationController` at all, or
    /// authors one with neither half this reads.
    #[must_use]
    pub fn read(
        root: &Node,
        globals: &HashMap<String, String>,
        strings: &oag_ui::language::StringTable,
    ) -> Option<Self> {
        let controller = find_first(root, "NavigationController")?;
        let mut prompts: Vec<(String, Prompt)> = Vec::new();
        for text in controller.children_named("Text") {
            let Some(idstring) = text.value("idstring") else {
                continue;
            };
            // The four known `Confirm`/`Back` widgets, by their own `name`
            // attribute - not every `Text` with an idstring. See
            // [`NavigationLegend`]'s own doc for the widget this excludes
            // that would otherwise leak through (`RecordsCycle`), and the
            // one `StartEnabled="false"` on disc regardless (`Invite`).
            let Some(kind) = text.attr("name").and_then(|name| match name {
                "ControlTextConfirmButton" | "ControlTextConfirm" => Some(PromptKind::Confirm),
                "ControlTextBackButton" | "ControlTextBack" => Some(PromptKind::Back),
                _ => None,
            }) else {
                continue;
            };
            // **Wipeout HD/Fury's own icon half draws now, through its own
            // atlas.** `ControlTextConfirmButton`/`BackButton` author
            // `font="buttons"` there (`ps_buttons.fnt`, confirmed present in
            // `DATA02` - `crates/ui-screens/src/shell/fonts.rs`'s own module doc);
            // [`face_role`] maps that to [`oag_ui::language::roles::BUTTONS`],
            // a real third atlas `crate::shell::fonts::load_buttons_font`
            // loads (see [`face_role`]'s own doc for the read this rests on: the
            // codepoints these two widgets and `Cell Selection`'s own
            // `DifficultyButtonIcon` resolve to - `"ε"`/`"γ"`/`"δ"` - decode
            // to real circled cross/circle/square glyph art, not empty boxes).
            // Used to be excluded here entirely, on the reasoning that a
            // Greek-letter fallback through the *wrong* atlas is worse than
            // nothing per `CLAUDE.md`'s "never invent" rule - which still
            // holds, and is exactly why this reads a dedicated atlas rather
            // than routing through `Default`/`Title`.
            prompts.push((
                idstring.to_string(),
                Prompt {
                    // Pure's skin says `Back button` where its table's key is
                    // `Back Button` (the `Confirm button` pair agrees): the
                    // original resolves it to the triangle glyph, so an exact
                    // miss is retried with the case folded before the id is
                    // shown.
                    text: strings
                        .get(idstring)
                        .or_else(|| strings.find_ignoring_case(idstring))
                        .unwrap_or(idstring)
                        .to_string(),
                    // `ControlTextConfirmButton`/`BackButton` author
                    // `font="small"` themselves; `ControlTextConfirm`/`Back`
                    // (the words) author no `font` at all. `"default"` is
                    // the smaller of this build's two available scales
                    // (`docs/ui/menus-original.md`: `default` 13px, `small`
                    // 17px against a 22px face) - picked over `"small"`
                    // because it measurably reduces the overlap below, not
                    // because it is authored anywhere.
                    font: text.value("font").unwrap_or("default").to_string(),
                    x: number(globals, text, "x").unwrap_or(0.0),
                    y: number(globals, text, "y").unwrap_or(0.0),
                    color: color_of(globals, text),
                    kind,
                    scale: number(globals, text, "scale").unwrap_or(1.0),
                    glyph: text
                        .attr("name")
                        .is_some_and(|name| name.ends_with("Button")),
                    ink: 0.0,
                },
            ));
        }
        // The d-pad glyph and `FE_NAVIGATION`, two `Text`s the root authors as
        // siblings of the controller (`ControlTextNavigationButton`,
        // `ControlTextNavigation`), not children: RPCS3 draws them first in
        // the footer on every screen (`NAVIGATION` at authored `x=260`). Only a
        // file that authors them gets them, which is HD's.
        let navigation = [
            ("ControlTextNavigationButton", "FE_NAVIGATION_BUTTON"),
            ("ControlTextNavigation", "FE_NAVIGATION"),
        ];
        if !prompts.is_empty() {
            for (name, key) in navigation {
                let Some(text) = find_named(root, "Text", name) else {
                    continue;
                };
                let word = match text.value("idstring") {
                    Some(id) => strings.get_or_id(id).to_string(),
                    None => text.value("string").unwrap_or_default().to_string(),
                };
                prompts.push((
                    key.to_string(),
                    Prompt {
                        text: word,
                        font: text.value("font").unwrap_or("default").to_string(),
                        x: number(globals, text, "x").unwrap_or(0.0),
                        y: number(globals, text, "y").unwrap_or(0.0),
                        color: color_of(globals, text),
                        kind: PromptKind::Navigation,
                        scale: number(globals, text, "scale").unwrap_or(1.0),
                        glyph: key.ends_with("_BUTTON"),
                        ink: 0.0,
                    },
                ));
            }
        }
        if prompts.is_empty() {
            return None;
        }
        // The `<MiniText idstring="FE_SCREEN_TITLE">` the root authors at
        // `(160, 48)`: RPCS3 draws the string itself, `SCREEN TITLE`, a
        // placeholder the shipped game never replaced, over every page's
        // title, so it is drawn as authored.
        let caption =
            find_minitext(root, "FE_SCREEN_TITLE").map(|text| crate::picker::hd::MiniText {
                x: number(globals, text, "x").unwrap_or(0.0),
                y: number(globals, text, "y").unwrap_or(0.0),
                text: strings.get_or_id("FE_SCREEN_TITLE").to_string(),
                color: text
                    .value("color")
                    .and_then(|value| resolve(globals, value))
                    .and_then(parse_argb)
                    .unwrap_or(0xFFFF_FFFF),
            });
        Some(Self {
            prompts: prompts.into_iter().map(|(_, prompt)| prompt).collect(),
            flow: None,
            caption,
            tag_glow: read_tag_glow(root, globals),
            tag_text: read_tag_text(root, globals),
            tag: String::new(),
        })
    }

    /// Sets the player's tag, the text the footer's `type="tag"` `TextInfo` draws. Empty draws
    /// nothing. A legend whose root authors no such `TextInfo` (every title but Pulse) ignores it.
    pub fn set_tag(&mut self, tag: &str) {
        self.tag = tag.to_string();
    }

    /// The legend with [`Self::set_tag`] applied.
    #[must_use]
    pub fn with_tag(mut self, tag: &str) -> Self {
        self.set_tag(tag);
        self
    }

    fn tag_draw(&self) -> Option<Draw> {
        let layout = self.tag_text.filter(|_| !self.tag.is_empty())?;
        Some(Draw::in_role(
            face_role("default"),
            layout.x,
            layout.y,
            layout.scale,
            layout.color,
            Align::Left,
            self.tag.clone(),
        ))
    }

    /// This legend's own draw list, at its disc-authored position -
    /// unconditional, not gated on anything; see the module doc for why.
    /// `measure` is a face's own text-width function at scale `1.0` - the
    /// same indirection `crate::marquee::apply`'s own `measure` argument
    /// is, so this module never has to know what a font atlas is either.
    #[must_use]
    pub fn draw(&self, faces: &FaceScales) -> Vec<Draw> {
        self.draw_gated(faces, true)
    }

    fn tag_stamp(&self) -> Option<Draw> {
        self.tag_glow.map(|glow| Draw::GlowStamp {
            rect: glow.rect,
            value: glow.value,
        })
    }

    fn draw_caption(&self, out: &mut Vec<Draw>) {
        if let Some(caption) = &self.caption {
            crate::picker::hd::draw_labels(std::slice::from_ref(caption), out);
        }
    }

    /// [`Self::draw`], with [`PromptKind::Back`] left out when `show_back`
    /// is `false`. [`PromptKind::Confirm`] is not gated here: every menu page
    /// this build draws has something a `Confirm` press can act on. A screen
    /// that authors its own mask takes [`Self::draw_prompts`].
    #[must_use]
    pub fn draw_gated(&self, faces: &FaceScales, show_back: bool) -> Vec<Draw> {
        self.draw_prompts(faces, Prompts::back(show_back))
    }

    /// The legend with only the prompts `shown` names. A prompt that stays keeps its place.
    #[must_use]
    pub fn draw_prompts(&self, faces: &FaceScales, shown: Prompts) -> Vec<Draw> {
        let mut out: Vec<Draw> = self
            .laid_out(shown.back)
            .0
            .iter()
            .filter(|prompt| shown.shows(prompt.kind))
            .map(|prompt| Self::draw_prompt(prompt, faces))
            .collect();
        self.draw_caption(&mut out);
        out.extend(self.tag_draw());
        out.extend(self.tag_stamp());
        out
    }

    fn draw_prompt(prompt: &Prompt, faces: &FaceScales) -> Draw {
        let scale = face_scale(faces, &prompt.font) * prompt.scale;
        Draw::in_role(
            face_role_in(faces, &prompt.font),
            prompt.x,
            prompt.y,
            scale,
            prompt.color,
            Align::Left,
            prompt.text.clone(),
        )
    }

    /// Whether [`Self::reset_prompt`] has a `Confirm` glyph and word to model itself on.
    #[must_use]
    pub fn can_model_reset_prompt(&self) -> bool {
        let has = |glyph: bool| {
            self.prompts
                .iter()
                .any(|prompt| prompt.kind == PromptKind::Confirm && prompt.glyph == glyph)
        };
        has(true) && has(false)
    }

    /// The span each authored prompt covers on the footer row, `(start, end)` in grid units,
    /// every kind included and `Back` too whether or not the page shows it. A glyph is as wide
    /// as the distance to its word, which is all this has to go on: `measure` reads the word
    /// face, not the button face (`font`, the text, the scale: the width it draws at).
    fn prompt_spans(
        prompts: &[Prompt],
        faces: &FaceScales,
        measure: &dyn Fn(&str, &str, f32) -> f32,
        glyph_width: f32,
    ) -> Vec<(f32, f32)> {
        prompts
            .iter()
            .map(|prompt| {
                if prompt.glyph {
                    return (prompt.x, prompt.x + glyph_width);
                }
                let width = measure(
                    &prompt.font,
                    &prompt.text,
                    face_scale(faces, &prompt.font) * prompt.scale,
                );
                (prompt.x, prompt.x + width)
            })
            .collect()
    }

    /// One more prompt on the footer's own row, in the legend's manner: `glyph` (a title's
    /// stand-in codepoint for the button, which the prompt system redraws for the device in
    /// use) and `word`, on `Confirm`'s baseline with the legend's own spacing. With the rect
    /// it occupies, for a tap. `width` is the page's grid width. `None` when the legend has no
    /// `Confirm` to take its faces and colours from.
    ///
    /// **Where it goes is chosen, not measured**, the disc authors no such prompt. It follows
    /// the originals' order (`Confirm`, then `Back`) and goes after the last authored prompt
    /// when it fits before the right margin, else before the first. It lies against every
    /// authored prompt, `Back` included although a root page does not draw it, so it never
    /// takes `Back`'s place and does not move when a page gains one. `blocked` is what else
    /// the page draws near the footer, so the prompt keeps clear of it. Where neither side of
    /// the row has a gap that holds it, it takes the line above.
    #[must_use]
    pub fn reset_prompt(
        &self,
        glyph: Option<char>,
        word: &str,
        faces: &FaceScales,
        measure: &dyn Fn(&str, &str, f32) -> f32,
        width: f32,
        blocked: &[[f32; 4]],
    ) -> Option<(Vec<Draw>, [f32; 4])> {
        let laid = self.laid_out(true).0;
        let find = |glyph: bool| {
            laid.iter()
                .find(|prompt| prompt.kind == PromptKind::Confirm && prompt.glyph == glyph)
        };
        let (button, label) = (find(true)?, find(false)?);
        let gap = (label.x - button.x).max(0.0);
        let spans = Self::prompt_spans(&laid, faces, measure, gap);
        let first = spans.iter().map(|span| span.0).fold(f32::MAX, f32::min);
        let last = spans.iter().map(|span| span.1).fold(f32::MIN, f32::max);
        let margin = first.min(width - last).max(0.0);
        // The spacing between two of the legend's own prompts: from `Confirm`'s word to
        // whatever starts after it, else from what ends before its glyph.
        let confirm_end = label.x
            + measure(
                &label.font,
                &label.text,
                face_scale(faces, &label.font) * label.scale,
            );
        let spacing = spans
            .iter()
            .map(|span| span.0 - confirm_end)
            .filter(|space| *space > 0.0)
            .fold(f32::MAX, f32::min);
        let spacing = if spacing < f32::MAX {
            spacing
        } else {
            spans
                .iter()
                .map(|span| button.x - span.1)
                .filter(|space| *space > 0.0)
                .fold(f32::MAX, f32::min)
        };
        let spacing = if spacing < f32::MAX { spacing } else { 12.0 };
        let word_scale = face_scale(faces, &label.font) * label.scale;
        let word_width = measure(&label.font, word, word_scale);
        let lead = if glyph.is_some() { gap } else { 0.0 };
        let total = lead + word_width;
        let y = button.y.min(label.y);
        // What else the page draws on this row (Pure's `W:P` mark sits beside its `Confirm`)
        // closes the gaps it covers: the free run after the last prompt ends at the first
        // such mark, the one before the first prompt starts at the last.
        let row: Vec<&[f32; 4]> = blocked
            .iter()
            .filter(|rect| {
                // Only what is beside the legend: a strip behind it is its own backdrop.
                rect[1] < y + RESET_HEIGHT
                    && rect[1] + rect[3] > y
                    && (rect[0] + rect[2] <= first || rect[0] >= last)
            })
            .collect();
        let after = last + spacing;
        let end = row
            .iter()
            .filter(|rect| rect[0] >= last)
            .map(|rect| rect[0] - spacing)
            .fold(width - margin, f32::min);
        let start = row
            .iter()
            .filter(|rect| rect[0] + rect[2] <= first)
            .map(|rect| rect[0] + rect[2] + spacing)
            .fold(margin, f32::max);
        let (left, lift) = if end - after >= total {
            (after, 0.0)
        } else if first - spacing - start >= total {
            (first - spacing - total, 0.0)
        } else {
            // No gap on the row holds it (Pure's is full): one line up, from the first
            // prompt's x, where the frame draws nothing.
            (first, RESET_HEIGHT)
        };
        let mut out = Vec::new();
        if let Some(glyph) = glyph {
            out.push(Self::draw_prompt(
                &Prompt {
                    text: glyph.to_string(),
                    x: left,
                    y: button.y - lift,
                    ..button.clone()
                },
                faces,
            ));
        }
        out.push(Self::draw_prompt(
            &Prompt {
                text: word.to_string(),
                x: left + lead,
                y: label.y - lift,
                ..label.clone()
            },
            faces,
        ));
        Some((out, [left, y - lift, total, RESET_HEIGHT]))
    }

    /// `text` as one line in the legend's own word face (not its button glyphs) and colour, a row above the
    /// prompts and starting where the leftmost of them does - what
    /// `Cell Selection` says when a confirmed cell cannot launch. `None` when
    /// the legend has no prompt to take its face from.
    ///
    /// **The row and the left edge are chosen, not measured**: the disc authors
    /// no line for this.
    #[must_use]
    pub fn notice(&self, text: &str, faces: &FaceScales) -> Option<Draw> {
        let laid = self.laid_out(true).0;
        let base = laid.iter().find(|prompt| {
            prompt.kind == PromptKind::Confirm && prompt.font.eq_ignore_ascii_case("default")
        })?;
        let left = laid
            .iter()
            .filter(|prompt| prompt.kind != PromptKind::Navigation)
            .map(|prompt| prompt.x)
            .fold(base.x, f32::min);
        let prompt = Prompt {
            text: text.to_string(),
            x: left,
            y: base.y - NOTICE_LIFT,
            ..base.clone()
        };
        Some(Self::draw_prompt(&prompt, faces))
    }

    /// One line saying which halves this legend actually has to draw - for
    /// a boot report, the same idiom `oag_ui::menu::Frame::describe` and
    /// `oag_ui::backdrop::Fury::describe` already use, so a source whose
    /// icon glyph was left out (see [`Self::read`]'s own doc) says so
    /// without a screenshot.
    #[must_use]
    pub fn describe(&self) -> String {
        let has = |kind: PromptKind| self.prompts.iter().any(|prompt| prompt.kind == kind);
        let prompts = match (has(PromptKind::Confirm), has(PromptKind::Back)) {
            (true, true) => "Confirm+Back",
            (true, false) => "Confirm only",
            (false, true) => "Back only",
            // Unreachable in practice - `Self::read` returns `None` rather
            // than a legend with no prompts at all - kept exhaustive rather
            // than a `_` so a future prompt kind cannot silently fall here.
            (false, false) => "no prompts",
        };
        match self.tag_glow {
            Some(glow) => format!("{prompts}, tag glow {}", glow.value),
            None => prompts.to_string(),
        }
    }
}

/// The scrolling tip ticker's own clip rect and style, off `Skin.xml`'s
/// `<TextInfo type="bar">` inside `<Viewport name="TextInfoIsAlwaysLast">`.
///
/// **Carries no content.** The sibling `TextInfo type="tag"`
/// (`NewsItemTagText`, drawn to the ticker's own left at a fixed `(30,
/// 235)`) is not represented here at all - it authors no `idstring` and no
/// literal `string` either, so drawing it would mean inventing whatever
/// short label the original fills in at runtime. Left undrawn, honestly,
/// rather than guessed.
#[derive(Debug, Clone, Default)]
pub struct TickerLayout {
    /// `[x, y, width, height]`, PSP-native pixels - not enforced as a hard
    /// clip by [`ticker_draw`] (see its own doc), just where the text lands.
    pub viewport: [f32; 4],
    font: String,
    color: [f32; 4],
    /// The `TextInfo`'s own `scale` and `NumLines` where the file resolves
    /// them (Pure's name `FEGlobals` entries that its `FEGlobals` does not
    /// declare, so neither resolves there: see [`DESCRIPTION_SCALE`]);
    /// `description_draws` reads them.
    text_scale: f32,
    text_lines: usize,
    /// How far apart the description's lines sit, in pixels: the `TextInfo`'s `gap` where the
    /// file resolves it, [`DESCRIPTION_LINE_GAP`] where it does not.
    text_gap: f32,
    /// The `TextInfo`'s own `font` name, as authored (Pure: `scroll`).
    text_font: String,
    /// The messages the ticker draws among, the title's `PI_News` rows
    /// ([`oag_title::FrontEnd::news`]); empty where the title authors none or the file did not
    /// read. Set by the loader, since the layout's own XML does not carry them.
    pub news: crate::news::Feed,
    /// Capture only: draw this one message at this position instead of the rotation.
    pub pin: Option<TickerPin>,
}

/// A still's ticker state: the message of one item, its head `head_x` pixels from the viewport's
/// left edge (the original's own coordinate, `+0x10c` of the ticker's text record: a message
/// enters at the viewport's width and moves left one pixel a frame).
#[derive(Debug, Clone, PartialEq)]
pub struct TickerPin {
    pub item: String,
    pub head_x: f32,
}

impl TickerLayout {
    /// `root`/`globals` are [`NavigationLegend::read`]'s own. `None` when
    /// the file authors no `TextInfoIsAlwaysLast` viewport - every title
    /// but Pulse today.
    #[must_use]
    pub fn read(root: &Node, globals: &HashMap<String, String>) -> Option<Self> {
        let viewport = find_named(root, "Viewport", "TextInfoIsAlwaysLast")?;
        let x = number(globals, viewport, "OffsetX").unwrap_or(0.0);
        let y = number(globals, viewport, "OffsetY").unwrap_or(0.0);
        let width = number(globals, viewport, "width").unwrap_or(0.0);
        let height = number(globals, viewport, "height").unwrap_or(0.0);
        // The `type="bar"` `TextInfo` nested inside this viewport - the
        // sibling `type="tag"` one sits outside it (a `LeftLayer`
        // ancestor's own child), so this search cannot cross into it.
        let bar = find_first(viewport, "TextInfo");
        let color = bar.map_or([1.0, 1.0, 1.0, 1.0], |bar| color_of(globals, bar));
        Some(Self {
            viewport: [x, y, width, height],
            // Neither `TextInfo` nor either `Text` child states a `font`.
            // **Chosen, corrected 2026-10-08 against a PPSSPP capture**
            // (`docs/ui/menus-original.md`, "What still differs, ranked"):
            // the ticker's tip is real lowercase in the same face as `Help`/
            // `Confirm`/`AI difficulty` beside it, which only `Default`
            // (`pulse_text.fnt`) has - the earlier `"small"` drew it in
            // `Pulse_14`-scaled capitals. Not a traced binding either.
            font: "default".to_string(),
            color,
            text_scale: bar
                .and_then(|bar| number(globals, bar, "scale"))
                .unwrap_or(DESCRIPTION_SCALE),
            // `NumLines` unresolved: the `Text` children the `TextInfo`
            // authors are its lines (Pure: `Text0`, `Text1`, `Text2`).
            text_lines: bar
                .and_then(|bar| number(globals, bar, "NumLines"))
                .map_or_else(
                    || {
                        bar.map_or(1, |bar| bar.children_named("Text").count())
                            .max(1)
                    },
                    |lines| lines.max(1.0) as usize,
                ),
            text_gap: bar
                .and_then(|bar| number(globals, bar, "gap"))
                .unwrap_or(DESCRIPTION_LINE_GAP),
            text_font: bar
                .and_then(|bar| bar.value("font"))
                .unwrap_or("default")
                .to_string(),
            news: crate::news::Feed::default(),
            pin: None,
        })
    }

    /// The messages the ticker plays, in order: [`crate::news::sequence`] of this layout's items
    /// over `stats`, drawn with `seed`. Empty when no item has anything to say.
    #[must_use]
    pub fn tips(
        &self,
        strings: &oag_ui::language::StringTable,
        stats: &dyn oag_records::Statistics,
        seed: u64,
    ) -> Vec<String> {
        if let Some(pin) = &self.pin {
            return crate::news::message_for(&self.news.items, &pin.item, strings, stats)
                .into_iter()
                .collect();
        }
        crate::news::sequence(
            &self.news.items,
            strings,
            stats,
            &mut oag_core::Rng::new(seed),
            TIPS_PLAYED,
        )
    }
}

/// How many messages [`TickerLayout::tips`] lays out before the rotation repeats.
const TIPS_PLAYED: usize = 24;

/// The scale of a `TextInfo` whose `scale` does not resolve. Pure's `TextInfo` names
/// `FEGlobals->TextInfoScale`, which its `FEGlobals` never declares, so the original's value
/// lives in its code. **0.8** is what the pen of the description line in the `menu-sr-track`
/// PPSSPP pair says: its 46 glyphs fall on the snapped pen at 0.78 to 0.80 with 0.04 px mean
/// residual, where 0.7 puts the line 20 % short (`docs/ui/menus-original.md`, "Pure's text pens
/// step up to whole pixels"). Confidence 75: the pen fixes the advance, and the glyph height at
/// 0.8 is compared in the same section.
pub const DESCRIPTION_SCALE: f32 = 0.8;

/// How far below the viewport's top the description's first line is drawn, in pixels. **Measured,
/// not read**: on the five Pure pairs that type a description (`menu-sr-track`, `menu-sr-class`,
/// `menu-sr-league`, `menu-t-class`, `menu-t-sel`) the original's ink is rows 222 to 228 where the
/// viewport's 217 plus the `TextInfo`'s `y="1"` puts ours at 221 to 227; `TextInfoGap` is the
/// undeclared name that likely carries it (`docs/ui/selection-screens.md`, "The description line").
/// Confidence 70: one offset, five pairs, no authored number.
pub const DESCRIPTION_TOP: f32 = 1.0;

/// How far apart the description's lines are, in pixels, where the `TextInfo`'s `gap` does not
/// resolve: Pure's names `FEGlobals->TextInfoGap`, which its `FEGlobals` never declares. **Measured,
/// not read**: the original's three lines of `menu-team` and of `menu-t-sel` have their ink rows
/// 222 to 228, 232 to 238 and 242 to 248, a steady 10 px, where the viewport's 32 px shared among
/// its three lines put ours 10.67 apart (222, 233, 243). Confidence 75: two pairs, three lines each,
/// one value (`docs/ui/selection-screens.md`, "The description line").
pub const DESCRIPTION_LINE_GAP: f32 = 10.0;

/// `text` wrapped into the viewport of `layout`, one [`Draw`] a line, in the
/// `TextInfo`'s own colour and scale ([`DESCRIPTION_SCALE`] where it names
/// none), at most its line count (the rest is cut: the original's box holds
/// that many), [`DESCRIPTION_LINE_GAP`] apart down the viewport. The description
/// Wipeout Pure types along a selection screen's bottom.
///
/// `since` is the seconds since the screen appeared: the line is wrapped whole and then
/// shown as far as [`typein::typed`] says, with its cursor. `None` draws it settled, no
/// cursor. Empty for an empty `text` or a viewport with no width. `measure` is the width of a
/// text in the face it draws in at a scale (not linear in the scale: Pure's pens step to whole
/// pixels, `oag_ui::font::pen_step`).
#[must_use]
pub fn description_draws(
    layout: &TickerLayout,
    text: &str,
    since: Option<f32>,
    measure: &dyn Fn(&str, f32) -> f32,
) -> Vec<Draw> {
    let [x, y, width, _] = layout.viewport;
    // No line to lay the text on: nothing to draw, and the pitch below would divide by zero.
    if text.trim().is_empty() || width <= 0.0 || layout.text_lines == 0 {
        return Vec::new();
    }
    let scale = layout.text_scale;
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let candidate = if line.is_empty() {
            word.to_string()
        } else {
            format!("{line} {word}")
        };
        // The type-in cursor is drawn after the line's last glyph, so it is reserved in the width.
        if !line.is_empty() && measure(&format!("{candidate}_"), scale) > width {
            lines.push(std::mem::take(&mut line));
            line = word.to_string();
        } else {
            line = candidate;
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines.truncate(layout.text_lines);
    let total: usize = lines
        .iter()
        .map(|line| line.chars().count() + 1)
        .sum::<usize>()
        - 1;
    let shown = since.map(|since| typein::typed(total, since));
    let mut left = shown.map_or(total, |shown| shown.chars);
    let pitch = layout.text_gap;
    let mut draws = Vec::new();
    for (index, line) in lines.into_iter().enumerate() {
        let length = line.chars().count();
        let cut = left.min(length);
        // A line's wrap space is typed too, so a line that is whole may still be
        // waiting on it before the next begins.
        let last = left <= length;
        left = left.saturating_sub(length + 1);
        let cursor = last && shown.is_some_and(|shown| shown.cursor);
        if cut == 0 && !cursor {
            break;
        }
        let mut visible: String = line.chars().take(cut).collect();
        if cursor {
            visible.push('_');
        }
        draws.push(Draw::in_role(
            face_role(&layout.text_font),
            x,
            y + DESCRIPTION_TOP + pitch * index as f32,
            scale,
            layout.color,
            Align::Left,
            visible,
        ));
        if last {
            break;
        }
    }
    draws
}

/// How fast the ticker travels, in pixels a second: the original moves a message one pixel a
/// frame (`widget + 0x330` is `1.0`, subtracted from each message's position once per update,
/// `docs/ghidra/functions/psp-pulse-usa/race-box-screens.md`, "The footer ticker's message
/// choice"), which at 60 frames a second is [`oag_ui::anim::MARQUEE_SPEED`].
pub const TICKER_SPEED: f32 = oag_ui::anim::MARQUEE_SPEED;

/// Where a message's first glyph sits right of its record's `head_x`, in pixels: two PPSSPP grabs
/// of the Team Selection footer put the text 2 pixels right of the head the text record held at
/// the CPU stop (89 and 90 read; ours matched to the pixel at 91 and, with the one frame the
/// presented picture lags the stop, 93), `docs/tools/compare-page.md`, "`menu-team`".
pub const TICKER_TEXT_ORIGIN: f32 = 2.0;

/// The gap between one message's tail and the next one's head: the next message enters at the
/// viewport's right edge once the last one's tail has come in to three quarters of its width
/// (`widget + 0xb4` is `(int)(width - width * 0.25)`), so the gap is what is left of it.
fn gap(viewport_width: f32) -> f32 {
    viewport_width - (viewport_width * 0.75).floor()
}

/// The ticker's own draw at `elapsed` seconds since it started, cycling through `tips`
/// (already-resolved disc strings - see the module doc) at [`TICKER_SPEED`]: a message enters at
/// the viewport's right edge, leaves at its left, and the next enters [`gap`] pixels behind its
/// tail. `None` when there is nothing to show - no tips, no viewport, or the moment no message
/// is inside it. A pinned layout ([`TickerPin`]) draws its one message where the pin says.
///
/// **Exactly one `Draw::Text` at a time, on purpose.** The original keeps two messages in
/// flight and shows both while one's tail and the next one's head overlap the viewport; this
/// draws the earlier of them, because the caller clips this single draw to
/// [`TickerLayout::viewport`] the same way `crate::marquee`'s row-value scroll clips itself
/// (`Renderer::render_with`'s `clip: Option<(usize, f32, f32)>`, keyed on the draw's own index
/// in the flattened list). That mechanism clips one index, not several. See
/// `crate::app::campaign_stage::CampaignStage::ticker_draw` in `oag-game` for where the index is
/// found.
#[must_use]
pub fn ticker_draw(
    layout: &TickerLayout,
    elapsed: f32,
    tips: &[String],
    faces: &FaceScales,
    measure: &dyn Fn(&str) -> f32,
) -> Option<Draw> {
    if tips.is_empty() || layout.viewport[2] <= 0.0 {
        return None;
    }
    let scale = face_scale(faces, &layout.font);
    let [vx, vy, vw, _] = layout.viewport;
    let gap = gap(vw);
    let widths: Vec<f32> = tips.iter().map(|tip| measure(tip) * scale).collect();
    let total: f32 = widths.iter().sum::<f32>() + gap * tips.len() as f32;
    if total <= 0.0 {
        return None;
    }
    let travelled = match &layout.pin {
        Some(pin) => vw - pin.head_x,
        None => (elapsed.max(0.0) * TICKER_SPEED) % total,
    };
    // The message furthest along that is inside the viewport: when a tail and the next head both
    // are, the tail.
    let mut cursor = 0.0;
    let mut shown: Option<(f32, &String)> = None;
    for (tip, width) in tips.iter().zip(&widths) {
        for lap in [0.0, total] {
            let x = vx + TICKER_TEXT_ORIGIN + vw + cursor + lap - travelled;
            if x + width >= vx
                && x <= vx + vw + TICKER_TEXT_ORIGIN
                && shown.is_none_or(|(at, _)| x < at)
            {
                shown = Some((x, tip));
            }
        }
        cursor += width + gap;
    }
    let (x, tip) = shown?;
    Some(Draw::in_role(
        face_role(&layout.font),
        x,
        vy,
        scale,
        layout.color,
        Align::Left,
        tip.clone(),
    ))
}

pub mod flow;
pub mod typein;

#[cfg(test)]
mod tests;
