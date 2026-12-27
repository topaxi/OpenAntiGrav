//! The picture behind `Track Creation`'s hexagonal window: a slideshow of
//! the circuit's own stills, authored per circuit in the circuit's own
//! `screen.xml`.
//!
//! **Where it comes from.** `TrackSelection_ApplySelection` hands the newly
//! selected `PI_Track` definition to `TrackDefinition_EnterScreenState`,
//! which - the first time - loads `<location>\screen.xml` into the
//! definition's own state machine (`screen_zone.xml` in Zone mode on a
//! circuit that is `availableInZone`, `MP_Screen.xml` in split screen) and
//! then transitions to the state named `Info` (`Zone` in Zone mode). See
//! `docs/ghidra/functions/psp-pulse-usa/race-box-screens.md` and
//! `docs/ui/selection-screens.md`.
//!
//! **What the file is.** A chain of named `Screen`s linked by
//! `<Redirect delay="2"><Default goto="..."/></Redirect>`, each nested one
//! level deeper inside an anonymous `Screen` that carries one `Image` - so
//! the deeper the state, the more stills are on screen, stacked with a
//! shadow card under each one after the first:
//!
//! ```text
//! Info -> Info2 -> Info3 -> Info4 -> Info3 Close -> Info2 Close -> Info
//!  1        2        3        4         3              2            1 still
//! ```
//!
//! two seconds a step on the PSP. **The hexagon is the still's own shape**:
//! `image_0N.mip` is a 256x128 render cropped to a hexagon with its white
//! border baked in, and `track_sel_shadow.mip` the dark hexagon drawn under
//! each card but the first. Nothing here is a frame, a mask or a flythrough:
//! the window shows stills, and the "camera moving down the corridor" a
//! two-frames-a-second-apart capture read into it was two different stills.
//!
//! The `Src` values are authored as `%s\FE\image_01.mip`, with the `%s` the
//! circuit's own `location` - the same formatter `%s\FE\%s.vex` goes
//! through for the outline. Substituted at read time here.

use oag_ui::frontend::{Align, Draw, Placed};
use oag_ui::language::StringTable;
use oag_ui::screen::{Fill, Image, Model, Screens, Text, argb_to_rgba, parse};

/// One state of the chain: what is on screen while it holds, and where the
/// chain goes next.
#[derive(Debug, Clone, PartialEq)]
pub struct State {
    /// The `Screen`'s `name`.
    pub name: String,
    /// Every still on screen in this state, ancestors first - which is the
    /// paint order, the deepest card on top.
    pub images: Vec<Image>,
    /// The panel's own bars and rules - colour-only `Image`s with no `src`,
    /// authored above any named `Screen` the same file's stills sit under,
    /// so every state inherits the same set. See [`Self::images`]'s own
    /// sibling gap this closes: `Team Selection`'s `SPEED`/`THRUST`/
    /// `HANDLING`/`SHIELD` bars and `Track Selection`'s stat rules are
    /// authored here, in the entry's own `screen.xml`, not in
    /// `Selection_Definition.xml` where [`crate::picker::body`] looks for
    /// Pulse's named widgets - `docs/formats/race-setup.md`.
    pub fills: Vec<Fill>,
    /// The panel's own labels and values - `idstring="SPEED"` and a literal
    /// `"2/5"` alongside it, both authored the same way and both inherited
    /// the same way [`Self::fills`] is. `idstring`s are resolved against the
    /// title's own string table at read time, the same rule
    /// `picker::Layout::read` applies to `Selection_Definition.xml`'s own
    /// text widgets; an id the table does not carry falls back to itself
    /// rather than drawing nothing, [`StringTable::get_or_id`]'s own rule.
    pub texts: Vec<Text>,
    /// Seconds this state holds before its redirect fires; zero when the
    /// state has no timed redirect, which makes it terminal.
    pub delay: f32,
    /// The state the redirect goes to.
    pub goto: Option<String>,
}

/// What a still state inherits from its enclosing containers: the stills
/// already on screen, plus the panel content sitting above any named
/// `Screen` in the same file - bundled so [`walk`] stays under Rust's
/// default lint threshold for a function's own argument count.
#[derive(Debug, Clone, Default)]
struct Collected {
    images: Vec<Image>,
    fills: Vec<Fill>,
    texts: Vec<Text>,
}

/// A circuit's `screen.xml`, read as the state machine it is.
#[derive(Debug, Clone)]
pub struct Slideshow {
    states: Vec<State>,
    /// The chain from the start state, in order, until it revisits a state
    /// or runs out of redirects.
    path: Vec<usize>,
    /// Where in `path` the revisit lands, when the chain is a cycle.
    cycle_from: Option<usize>,
    /// The file's `Mode3D` model, when it authors one.
    pub model: Option<Model>,
    /// The `Mode3D` models of the states `Info0` and `Info1`, one per half of the shared
    /// two-person ship page.
    seat_models: [Option<Model>; 2],
}

impl Slideshow {
    /// Reads `xml` (already expanded) for the chain starting at `start` -
    /// `Info`, or `Zone` in Zone mode - with `location` substituted for
    /// every `%s`. `None` when the file authors no state of that name.
    ///
    /// `globals` are the front end's own, because a per-entity `screen.xml`
    /// declares none and still refers to them: Pure's stills each carry
    /// `Color="FEGlobals->ShipColor"` / `TrackColor`, and without the table
    /// those resolve to nothing and the still is tinted white - which on
    /// Pure's white front end is not a wrong colour but an invisible
    /// picture. Pulse's stills name no colour and are unaffected.
    ///
    /// `strings` resolves the panel's own `idstring` labels - see
    /// [`State::texts`].
    #[must_use]
    pub fn read(
        xml: &str,
        location: &str,
        start: &str,
        globals: &[(&str, &str)],
        strings: &StringTable,
    ) -> Option<Self> {
        let screens = Screens::from_xml_with_fallback_globals(xml, globals);
        let root = parse(xml);
        let mut states = Vec::new();
        let mut model = None;
        let inherited = Collected::default();
        for child in &root.children {
            walk(
                child,
                &inherited,
                &screens,
                strings,
                location,
                &mut states,
                &mut model,
            );
        }
        // A state that authors its own `Mode3D` (a craft's `Info` against its `MPLobby Info`) places the model, ahead of the first one in the file.
        let model = start_model(&root, start, location).or(model);
        let seat_models = ["Info0", "Info1"].map(|state| start_model(&root, state, location));
        let start = states.iter().position(|state| state.name == start)?;
        let (path, cycle_from) = chain(&states, start);
        Some(Self {
            states,
            path,
            cycle_from,
            model,
            seat_models,
        })
    }

    /// A show of one state holding exactly `images`, which never changes: the
    /// art a screen authors itself rather than in an entry's `screen.xml` (Pure's
    /// `Class Selection` stat graphs), drawn through the same path.
    #[must_use]
    pub fn still(images: Vec<Image>) -> Self {
        Self {
            states: vec![State {
                name: String::new(),
                images,
                fills: Vec::new(),
                texts: Vec::new(),
                delay: 0.0,
                goto: None,
            }],
            path: vec![0],
            cycle_from: None,
            model: None,
            seat_models: [None, None],
        }
    }

    /// Shortens the chain to at most `cards` stills on screen at once, for a source that has
    /// fewer pictures than the file stacks: the states that show more are left out, and the
    /// deepest one kept goes on to the next state down the file's own chain. A state shows
    /// `n` stills over `2n - 1` images, each still after the first on a shadow card. No card
    /// at all leaves the chain's first state with nothing to show.
    pub fn limit_cards(&mut self, cards: usize) {
        if cards == 0 {
            for state in &mut self.states {
                state.images.clear();
                state.goto = None;
            }
        }
        let most = 2 * cards.max(1) - 1;
        let gotos: Vec<Option<String>> = (self.states.iter())
            .map(|state| {
                let shown = state.images.len();
                let mut next = state.goto.clone()?;
                for _ in 0..self.states.len() {
                    let target = self.states.iter().find(|s| s.name == next)?;
                    // A kept state is followed; past the deepest kept one, go down.
                    if target.images.len() <= most && (shown < most || target.images.len() < shown)
                    {
                        return Some(next);
                    }
                    next = target.goto.clone()?;
                }
                None
            })
            .collect();
        for (state, goto) in self.states.iter_mut().zip(gotos) {
            state.goto = goto;
        }
        let (path, cycle_from) = chain(&self.states, self.path[0]);
        self.path = path;
        self.cycle_from = cycle_from;
    }

    /// The `<Mode3D>` model of the state `Info{seat}`, where the file authors one.
    #[must_use]
    pub fn seat_model(&self, seat: usize) -> Option<&Model> {
        self.seat_models.get(seat)?.as_ref()
    }

    /// Replaces the text of every label named `name` (any case), in every state:
    /// the values a screen's own code writes into widgets the file authors with
    /// a placeholder, such as a circuit's `Race Record`.
    pub fn fill(&mut self, name: &str, value: &str) {
        for text in self.states.iter_mut().flat_map(|state| &mut state.texts) {
            if text
                .name
                .as_deref()
                .is_some_and(|n| n.eq_ignore_ascii_case(name))
            {
                text.string = Some(value.to_string());
            }
        }
    }

    /// Every state the file authors, in document order.
    #[must_use]
    pub fn states(&self) -> &[State] {
        &self.states
    }

    /// Every still any state on the chain shows, each once, in first-use
    /// order - what a caller has to load before [`Self::draws`] can draw.
    #[must_use]
    pub fn sources(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for &index in &self.path {
            for image in &self.states[index].images {
                if !out.contains(&image.src) {
                    out.push(image.src.clone());
                }
            }
        }
        out
    }

    /// Draws every still among `srcs` in its own colours: a picture that replaces the disc's and
    /// is already painted.
    pub fn untint(&mut self, srcs: &[&str]) {
        for image in self.states.iter_mut().flat_map(|state| &mut state.images) {
            if srcs.contains(&image.src.as_str()) {
                image.color = u32::MAX;
            }
        }
    }

    /// The state on screen `seconds` after entering the start state.
    ///
    /// A chain that closes on itself repeats from where it closed; one that
    /// ends stays on its last state. A state with no delay is terminal too,
    /// rather than a zero-length step that would spin.
    #[must_use]
    pub fn at(&self, seconds: f32) -> &State {
        &self.states[self.step(seconds).current]
    }

    /// Where the chain is `seconds` in: the state, the one it came from (none in the
    /// first pass through the start state) and the seconds since this one began.
    fn step(&self, seconds: f32) -> Step {
        let mut t = seconds.max(0.0);
        let mut wraps = false;
        if let Some(from) = self.cycle_from {
            let prefix: f32 = self.path[..from]
                .iter()
                .map(|&index| self.states[index].delay)
                .sum();
            let cycle: f32 = self.path[from..]
                .iter()
                .map(|&index| self.states[index].delay)
                .sum();
            if t >= prefix && cycle > 0.0 {
                wraps = t >= prefix + cycle;
                t = prefix + (t - prefix) % cycle;
            }
        }
        let mut current = self.path[0];
        let mut previous = None;
        let mut landed = 0;
        for (at, &index) in self.path.iter().enumerate() {
            current = index;
            landed = at;
            previous = at.checked_sub(1).map(|before| self.path[before]);
            let delay = self.states[index].delay;
            if delay <= 0.0 || t < delay {
                break;
            }
            t -= delay;
        }
        // Back at the top of the cycle: it came from the end of the path.
        if wraps && self.cycle_from == Some(landed) {
            previous = self.path.last().copied();
        }
        Step {
            current,
            previous,
            since: t,
        }
    }

    /// The panel's bars and labels plus the stills, all on screen `seconds`
    /// in, in the file's own paint order - the bars sit above any named
    /// `Screen` in the XML, so they draw first. A still the sheet does not
    /// hold is left out, the same rule every other image on the screen
    /// follows; a label with no resolved string draws nothing rather than a
    /// blank.
    #[must_use]
    pub fn draws(&self, seconds: f32, sprites: &dyn Fn(&str) -> Option<Placed>) -> Vec<Draw> {
        self.draws_fading(seconds, 0.0, sprites)
    }

    /// [`Self::draws`] with each step between two states a linear crossfade of
    /// `fade` seconds: the stills the new state adds fade in, the ones it drops fade
    /// out on top. `0.0` steps at once. Pulse's own steps measured this way (0.70 s, see
    /// [`STEP_FADE_SECONDS`]).
    #[must_use]
    pub fn draws_fading(
        &self,
        seconds: f32,
        fade: f32,
        sprites: &dyn Fn(&str) -> Option<Placed>,
    ) -> Vec<Draw> {
        let step = self.step(seconds);
        let state = &self.states[step.current];
        let alpha = if fade > 0.0 {
            (step.since / fade).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let before = step
            .previous
            .filter(|_| alpha < 1.0)
            .map(|i| &self.states[i]);
        let same = |a: &Image, b: &Image| a.src == b.src && a.x == b.x && a.y == b.y;
        let sprite = |image: &Image, alpha: f32| {
            let placed = sprites(&image.src)?;
            let mut color = argb_to_rgba(image.color);
            color[3] *= alpha;
            Some(Draw::Sprite {
                rect: [
                    image.x,
                    image.y,
                    image.width.unwrap_or(placed.width as f32),
                    image.height.unwrap_or(placed.height as f32),
                ],
                uv: super::image_uv(image, placed),
                color,
            })
        };
        let mut out: Vec<Draw> = state.fills.iter().map(super::fill_draw).collect();
        out.extend(state.texts.iter().filter_map(label_draw));
        out.extend(state.images.iter().filter_map(|image| {
            let arriving = before.is_some_and(|b| !b.images.iter().any(|old| same(old, image)));
            sprite(image, if arriving { alpha } else { 1.0 })
        }));
        if let Some(before) = before {
            out.extend(
                before
                    .images
                    .iter()
                    .filter(|old| !state.images.iter().any(|image| same(old, image)))
                    .filter_map(|old| sprite(old, 1.0 - alpha)),
            );
        }
        out
    }
}

/// Seconds a step between two states takes to cross-fade on Pulse PSP: a linear ramp over
/// 0.70 s, fitted to the photo window of a PPSSPP capture (17 frames across the first card and
/// three steps, the entry clock read off the game's own animation clock, residual 0.08 summed
/// squares), and measured the same on the first card and on each step. The step itself is at
/// every 2 s of the redirect `delay`. Confidence 70: the ramp's end is read off frames 0.17 s
/// apart.
pub const STEP_FADE_SECONDS: f32 = 0.7;

/// Seconds the hexagonal window's own stills take to fade in on a fresh
/// selection: the same linear ramp every later step of the slideshow takes,
/// [`STEP_FADE_SECONDS`] (0.70 s, measured on Pulse
/// PSP's Track Select; Pure and the PS2 pressing inherit it unmeasured). The circuit's
/// own `screen.xml` authors no `transition` for them.
pub const CARD_FADE_SECONDS: f32 = STEP_FADE_SECONDS;

/// `draw` with every colour it carries multiplied by `alpha` - [`CARD_FADE_SECONDS`]'s
/// own arrival fade, applied after [`Slideshow::draws`] since that method
/// reads no fade of its own. Shared by every host that draws the cards, so none draws them differently.
#[must_use]
pub fn fade_draw(draw: oag_ui::frontend::Draw, alpha: f32) -> oag_ui::frontend::Draw {
    use oag_ui::frontend::Draw;
    if alpha >= 1.0 {
        return draw;
    }
    let scale = |c: [f32; 4]| [c[0], c[1], c[2], c[3] * alpha];
    match draw {
        Draw::Sprite { rect, uv, color } => Draw::Sprite {
            rect,
            uv,
            color: scale(color),
        },
        Draw::Fill { rect, color } => Draw::Fill {
            rect,
            color: scale(color),
        },
        Draw::Text {
            x,
            y,
            scale: text_scale,
            color,
            border,
            align,
            text,
            wrap_width,
        } => Draw::Text {
            x,
            y,
            scale: text_scale,
            color: scale(color),
            border,
            align,
            text,
            wrap_width,
        },
        other => other,
    }
}

/// What [`Slideshow::step`] found.
struct Step {
    current: usize,
    previous: Option<usize>,
    since: f32,
}

/// Follows the redirects from `start`: the states visited in order, and
/// where the walk closed on itself if it did.
fn chain(states: &[State], start: usize) -> (Vec<usize>, Option<usize>) {
    let mut path = vec![start];
    let mut current = start;
    loop {
        let Some(goto) = states[current].goto.as_deref() else {
            return (path, None);
        };
        let Some(next) = states.iter().position(|state| state.name == goto) else {
            return (path, None);
        };
        if let Some(at) = path.iter().position(|&index| index == next) {
            return (path, Some(at));
        }
        path.push(next);
        current = next;
    }
}

/// Collects the states under `node`, each with the stills and panel content
/// of every screen enclosing it. A named `Screen`'s own widgets are on
/// screen with it too.
fn walk(
    node: &oag_ui::screen::Node,
    inherited: &Collected,
    screens: &Screens,
    strings: &StringTable,
    location: &str,
    out: &mut Vec<State>,
    model: &mut Option<Model>,
) {
    if !node.name.eq_ignore_ascii_case("Screen") {
        // A container (`Viewport`, `Mode3D`) between two screens: walk
        // through it, the way `Screens::collect` does.
        if node.name.eq_ignore_ascii_case("Mode3D") && model.is_none() {
            *model = model_from(node, location);
        }
        for child in &node.children {
            walk(child, inherited, screens, strings, location, out, model);
        }
        return;
    }
    let mut collected = inherited.clone();
    collect_widgets(node, screens, strings, location, &mut collected);
    if let Some(name) = node.attr("name") {
        let redirect = node.children_named("Redirect").next();
        out.push(State {
            name: name.to_string(),
            images: collected.images.clone(),
            fills: collected.fills.clone(),
            texts: collected.texts.clone(),
            delay: redirect
                .and_then(|r| r.value("delay"))
                .and_then(|d| d.trim().parse().ok())
                .unwrap_or(0.0),
            goto: redirect.and_then(|r| {
                r.children_named("Default")
                    .find_map(|d| d.attr("goto"))
                    .map(str::to_string)
            }),
        });
    }
    for child in &node.children {
        walk(child, &collected, screens, strings, location, out, model);
    }
}

/// The `Image`, colour-only-`Image` and `Text` widgets directly on `node`,
/// through any container that is not itself a `Screen` - a nested screen's
/// own widgets are its own. This is the panel content a per-entity
/// `screen.xml` authors above any named `Screen`: the stat bars and their
/// labels, inherited into every state the same way a still is.
fn collect_widgets(
    node: &oag_ui::screen::Node,
    screens: &Screens,
    strings: &StringTable,
    location: &str,
    out: &mut Collected,
) {
    for child in &node.children {
        let name = child.name.to_ascii_lowercase();
        match name.as_str() {
            "screen" | "redirect" | "values" | "mode3d" => {}
            "image" => match child.value("src") {
                Some(src) => {
                    let mut image = screens.image_from_node(child, src, (0.0, 0.0));
                    image.src = substitute(&image.src, location);
                    out.images.push(image);
                }
                // No `src`: a colour bar, like `Team Selection`'s own
                // `TabBackColor`/`TabFrontColor` rects - a [`Fill`], not a
                // still.
                None => {
                    if let Some(fill) = screens.fill_from_node(child, (0.0, 0.0)) {
                        out.fills.push(fill);
                    }
                }
            },
            "text" => {
                let mut text = screens.text_from_node(child, None, (0.0, 0.0));
                if let Some(id) = text.idstring.as_deref() {
                    text.string = Some(strings.get_or_id(id).to_string());
                }
                out.texts.push(text);
            }
            _ => collect_widgets(child, screens, strings, location, out),
        }
    }
}

/// A panel label as a draw, when it resolved to a string - an `idstring`
/// with no match in the table still falls back to the id itself
/// ([`StringTable::get_or_id`]), so this is only `None` for a widget that
/// authors neither an `idstring` nor a literal `String`.
///
/// No [`crate::picker::Layout`] face-scale lookup here, unlike
/// [`crate::picker::body`]'s own text draws: every widget this module reads
/// carries `font="Stats"`, a role `Layout::face_scale` does not recognise
/// and falls through to `1.0` for, so applying it would be a no-op dressed
/// up as a dependency. It is drawn in the `Stats` glyph role, which a title
/// with a `Stats` face of its own loads (Pure's `LTe50325.fnt`) and every other
/// draws in the menu face.
fn label_draw(text: &Text) -> Option<Draw> {
    let content = text.string.clone()?;
    let (x, y, scale) = (text.x, text.y, text.scale);
    let color = argb_to_rgba(text.color);
    let align = match text.align.to_ascii_lowercase().as_str() {
        "right" => Align::Right,
        "centre" | "center" => Align::Centre,
        _ => Align::Left,
    };
    Some(match crate::picker::stats_role(&text.font) {
        Some(role) => Draw::FacedText {
            role,
            x,
            y,
            scale,
            color,
            border: None,
            align,
            text: content,
            wrap_width: text.wrap_width,
        },
        None => Draw::Text {
            x,
            y,
            scale,
            color,
            border: None,
            align,
            text: content,
            wrap_width: text.wrap_width,
        },
    })
}

/// The `Mode3D` model directly under the `Screen` named `start`, anywhere in the tree.
fn start_model(node: &oag_ui::screen::Node, start: &str, location: &str) -> Option<Model> {
    if node.name.eq_ignore_ascii_case("Screen")
        && node.attr("name") == Some(start)
        && let Some(model) = node
            .children_named("Mode3D")
            .find_map(|mode3d| model_from(mode3d, location))
    {
        return Some(model);
    }
    node.children
        .iter()
        .find_map(|child| start_model(child, start, location))
}

fn model_from(node: &oag_ui::screen::Node, location: &str) -> Option<Model> {
    let number = |n: &oag_ui::screen::Node, key: &str| -> f32 {
        n.value(key)
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(0.0)
    };
    let model = node.children_named("Model").next()?;
    let src = model.value("src")?;
    Some(Model {
        src: substitute(src, location),
        position: [number(model, "x"), number(model, "y"), number(model, "z")],
        rotation: [number(model, "RotX"), number(model, "RotY")],
        origin: [number(node, "OriginX"), number(node, "OriginY")],
        // `Mode3D_ReadValues`' own defaults where the file authors none: a craft's `Info` gives `nearZ` alone.
        depth: [
            node.value("nearZ")
                .and_then(|v| v.trim().parse().ok())
                .unwrap_or(oag_ui::screen::DEFAULT_NEAR_Z),
            node.value("farZ")
                .and_then(|v| v.trim().parse().ok())
                .unwrap_or(oag_ui::screen::DEFAULT_FAR_Z),
        ],
    })
}

/// `%s` is the circuit's `location`, the way the executable's own
/// `sprintf` fills it.
fn substitute(src: &str, location: &str) -> String {
    src.replace("%s", location)
}

#[cfg(test)]
mod tests;
