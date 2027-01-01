//! Pulse's `Track Creation` on a console, drawn by `oag_ui_screens::picker` and filled by
//! `oag_raceplay::ship_select::tracks`, as the desktop's is.
//!
//! The page's own pictures are the menu's sheet grown as the desktop grows it. What belongs to
//! the selected circuit, its slideshow stills, its outline and its length, is read once the
//! cursor rests, so holding a direction stays smooth. The stills are not in the sheet: each is
//! a texture of its own, standing in rows below the sheet's last, which a port's painter adds
//! to its bands ([`Cards`]).

use oag_core::buttons::Input;
use oag_core::math::Mat4;
use oag_display::space::Space;
use oag_race::Mode;
use oag_raceplay::catalogue::Track;
use oag_raceplay::front::Item;
use oag_raceplay::ship_select::show;
use oag_raceplay::ship_select::tracks::TrackPage;
use oag_records::Store;
use oag_title::Title;
use oag_ui::frontend::{Draw, Placed};
use oag_ui::language::StringTable;
use oag_ui_screens::campaign::footer::{
    NavigationLegend, Prompts, TickerLayout, description_draws,
};
use oag_ui_screens::picker::slideshow::{
    CARD_FADE_SECONDS, STEP_FADE_SECONDS, Slideshow, fade_draw,
};
use oag_ui_screens::picker::{Event, Kind, Layout, Picker, distance_text, draw_list};
use oag_ui_screens::shell::selection::{read_selection, selection_layout};

use crate::campaign::Look;
use crate::locks::Locks;
use crate::team_select::{HelpFaces, help_layer};

/// How long the cursor rests before the circuit under it is read. Chosen, not measured.
const REST_SECONDS: f32 = 6.0 * crate::TICK_SECONDS;

/// The rows a card's texture begins on a whole number of, which the PSP's blocks are.
const ROW_ALIGN: u32 = 8;

/// What a frame's presses asked for.
pub enum Outcome {
    Stay,
    Back,
    /// A circuit was confirmed, by its id.
    Picked(String),
}

/// What the page opens with.
pub struct Opening<'a> {
    /// The source the race is read off.
    pub source: &'a str,
    pub title: &'static Title,
    pub layout: &'a crate::shell::Layout,
    pub strings: &'a StringTable,
    pub records: &'a Store,
    pub locks: &'a Locks,
    /// The circuits the port's data holds for this mode, locked ones included.
    pub circuits: &'a [Item],
    pub mode: Mode,
    pub class: &'a str,
    /// The circuit the page opens on, by id.
    pub selected: &'a str,
}

/// The file name a port's converted outline goes by, from its disc entry.
#[must_use]
pub fn outline_pack(entry: &str) -> String {
    let lower = entry.to_ascii_lowercase();
    let short = lower.strip_prefix(r"data\environments\").unwrap_or(&lower);
    let short = short.strip_suffix(".vex").unwrap_or(short);
    format!("map-{}", short.replace('\\', "-"))
}

/// The circuit's outline, and the screen's own camera and pose for it.
pub struct Outline {
    /// The name of the model a port converts this to ([`outline_pack`]).
    pub pack: String,
    pub entry: String,
    pub view_projection: Mat4,
    pub place: Mat4,
}

/// One still, as the disc holds it.
pub struct Card {
    pub texture: oag_texture::texture::Texture,
    /// The rows of the sheet it stands in, below the sheet's own.
    pub placed: Placed,
}

/// The selected circuit's stills. A port uploads each as a texture of its own and gives its
/// painter the rows it stands in.
#[derive(Default)]
pub struct Cards {
    pub cards: Vec<(String, Card)>,
    pub outline: Option<Outline>,
}

/// `stills` as cards in rows below a sheet `height` rows high, one texture each.
pub(crate) fn cards_below(
    stills: Vec<show::Still>,
    height: u32,
    lines: &mut Vec<String>,
) -> Vec<(String, Card)> {
    let mut cards = Vec::new();
    let mut top = height.next_multiple_of(ROW_ALIGN);
    for (src, blob) in stills {
        let texture = match oag_texture::texture::Texture::parse(&blob) {
            Ok(texture) => texture,
            Err(error) => {
                lines.push(format!("{src}: {error} - that card draws nothing"));
                continue;
            }
        };
        let placed = Placed {
            x: 0,
            y: top,
            width: u32::from(texture.width),
            height: u32::from(texture.height),
            quad_extent: None,
            quad_centre: None,
            blend: None,
            scale: [1.0, 1.0],
        };
        top = (top + placed.height).next_multiple_of(ROW_ALIGN);
        cards.push((src, Card { texture, placed }));
    }
    cards
}

pub struct TrackSelect {
    picker: Picker,
    layout: Layout,
    sprites: oag_hud::sprite::Sheet,
    nav_legend: Option<NavigationLegend>,
    ticker: Option<TickerLayout>,
    title: &'static Title,
    zone: bool,
    circuits: Vec<(Track, String)>,
    globals: Vec<(String, String)>,
    /// The circuit [`Self::load`] last read, with its slideshow.
    shown: Option<(usize, Option<Slideshow>)>,
    cards: Cards,
}

impl TrackSelect {
    /// # Errors
    ///
    /// The disc's screen does not read, no circuit is open, or the data holds no circuit
    /// screen (a folder converted before Track Select).
    pub fn open(opening: &Opening<'_>) -> Result<(Self, Vec<String>), String> {
        let Opening {
            source,
            title,
            layout,
            strings,
            records,
            locks,
            circuits,
            mode,
            class,
            selected,
        } = *opening;
        let mut report = Vec::new();
        let base = crate::shell::menu_sheet(source, title, &mut report)?;
        let mut archives =
            oag_assets::Archives::open(source, title).map_err(|e| format!("the disc: {e}"))?;
        let globals: Vec<(&str, &str)> = layout
            .globals
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
            .collect();
        let race_box = title
            .front_end
            .and_then(|front_end| front_end.race_box)
            .ok_or("the title authors no race box")?;
        let race_box = archives
            .read_name(race_box)
            .map_err(|e| format!("Track Select: {race_box}: {e}"))?;
        let mut screen_layout = selection_layout(
            Kind::Track,
            &race_box,
            title,
            strings,
            oag_ui_screens::picker::FaceScales {
                native_default: true,
                ..layout.faces
            },
            layout.grid,
            &globals,
        )
        .map_err(|e| format!("Track Select: {e:#}"))?;
        TrackPage::zone_labels(title, mode, &mut screen_layout, strings);
        let screen = read_selection(
            &mut archives,
            title,
            screen_layout,
            strings,
            &base,
            &globals,
        )
        .map_err(|e| format!("Track Select: {e:#}"))?;
        report.extend(screen.report);

        let (gate, campaign_title) = locks.circuit_gate();
        let page = TrackPage {
            title,
            layout: &screen.layout,
            records,
            gate,
            campaign_title,
            mode,
            class,
            strings,
        };
        let (listed, columns) = page.listed(&locks.circuits(circuits));
        if listed.is_empty() {
            return Err("Track Select offers no circuit".into());
        }
        let mut picker = page.picker(&listed, columns, selected);
        picker.set_help_available(screen.layout.help.is_some());
        picker.hide_playlist_prompt();
        let first = &listed[picker.index()].0;
        if archives
            .locate(&format!(r"{}\screen.xml", first.location))
            .is_none()
        {
            return Err(format!(
                "the data holds no {}\\screen.xml: convert it again for Track Select",
                first.location
            ));
        }
        Ok((
            Self {
                picker,
                layout: screen.layout,
                sprites: screen.sprites,
                nav_legend: screen.nav_legend,
                ticker: screen.ticker,
                title,
                zone: mode == Mode::Zone,
                circuits: listed,
                globals: layout.globals.clone(),
                shown: None,
                cards: Cards::default(),
            },
            report,
        ))
    }

    /// One frame's presses.
    pub fn update(&mut self, input: &mut Input) -> Outcome {
        self.picker.tick(crate::TICK_SECONDS);
        for event in self.picker.update(input) {
            match event {
                Event::Back => return Outcome::Back,
                Event::Confirmed => {
                    if let Some(entry) = self.picker.selected() {
                        return Outcome::Picked(entry.id.clone());
                    }
                }
                Event::Moved | Event::VariantChanged | Event::Help => {}
            }
        }
        Outcome::Stay
    }

    /// The selected circuit's id.
    #[must_use]
    pub fn selected(&self) -> Option<&str> {
        self.picker.selected().map(|entry| entry.id.as_str())
    }

    /// The ids listed, in order.
    pub fn listed(&self) -> impl Iterator<Item = &str> {
        self.circuits.iter().map(|(track, _)| track.id.as_str())
    }

    /// Whether the circuit under the cursor has rested long enough to be read.
    #[must_use]
    pub fn wants_load(&self) -> bool {
        self.picker.since_selection() >= REST_SECONDS
            && self
                .shown
                .as_ref()
                .is_none_or(|(index, _)| *index != self.picker.index())
    }

    /// Whether the cards shown are another circuit's than the one under the cursor.
    #[must_use]
    pub fn outdated(&self) -> bool {
        self.shown
            .as_ref()
            .is_some_and(|(index, _)| *index != self.picker.index())
    }

    /// Lets go of the cards shown. A port whose graphics chip reads them frees its copies
    /// first.
    pub fn drop_cards(&mut self) {
        self.shown = None;
        self.cards = Cards::default();
    }

    /// Reads the circuit under the cursor: its stills, outline and length. What does not read
    /// is left out and said in the lines returned.
    pub fn load(&mut self, archives: &mut oag_assets::Archives, source: &str) -> Vec<String> {
        self.load_at(self.picker.index(), archives, source)
    }

    /// Reads every circuit listed, as a converter recording a page's files does. Returns each
    /// outline's pack name and disc entry, and the loader's lines.
    pub fn load_every(
        &mut self,
        archives: &mut oag_assets::Archives,
        source: &str,
    ) -> (Vec<(String, String)>, Vec<String>) {
        let mut outlines = Vec::new();
        let mut lines = Vec::new();
        for index in 0..self.circuits.len() {
            lines.extend(self.load_at(index, archives, source));
            if let Some(outline) = &self.cards.outline {
                outlines.push((outline.pack.clone(), outline.entry.clone()));
            }
        }
        self.drop_cards();
        (outlines, lines)
    }

    fn load_at(
        &mut self,
        index: usize,
        archives: &mut oag_assets::Archives,
        source: &str,
    ) -> Vec<String> {
        let mut lines = Vec::new();
        self.cards = Cards::default();
        let Some((track, _)) = self.circuits.get(index).cloned() else {
            return lines;
        };
        let globals: Vec<(&str, &str)> = self
            .globals
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
            .collect();
        let strings = StringTable::default();
        let slideshow = match show::slideshow(
            archives,
            &track.location,
            self.zone,
            &globals,
            &strings,
            &mut lines,
        ) {
            Ok((slideshow, stills)) => {
                self.cards.cards = cards_below(stills, self.sprites.height, &mut lines);
                Some(slideshow)
            }
            Err(error) => {
                lines.push(format!("{error:#}"));
                None
            }
        };
        self.cards.outline = self.outline(&track, slideshow.as_ref(), &mut lines);
        match oag_raceplay::authored_length(source, archives, self.title, &track.entry_name()) {
            Some(length) => self.picker.set_track_info(index, 0, distance_text(length)),
            None => lines.push(format!("{}: states no length", track.location)),
        }
        self.shown = Some((index, slideshow));
        lines
    }

    fn outline(
        &self,
        track: &Track,
        slideshow: Option<&Slideshow>,
        lines: &mut Vec<String>,
    ) -> Option<Outline> {
        let front_end = self.title.front_end?;
        let entry = show::track_entry(front_end, &track.location, track.reversed)?;
        let model = self.layout.mode3d_model(slideshow?)?;
        let space = Space::PSP;
        let model = show::placed_mode3d(&model, Kind::Track, space);
        let Some((view_projection, place)) = show::mode3d_view_projection(&model, space) else {
            lines.push(format!("{}: no outline camera", track.location));
            return None;
        };
        Some(Outline {
            pack: outline_pack(&entry),
            entry,
            view_projection,
            place,
        })
    }

    /// Whether `Help` covers the page, the outline with it.
    #[must_use]
    pub fn help_open(&self) -> bool {
        self.picker.help_open()
    }

    /// The stills and outline [`Self::load`] read.
    #[must_use]
    pub fn cards(&self) -> &Cards {
        &self.cards
    }

    /// The menu's sheet with the screen's own pictures, for the port to upload.
    #[must_use]
    pub fn sheet(&self) -> &oag_hud::sprite::Sheet {
        &self.sprites
    }

    /// Where a picture stands: a card below the sheet, or on the sheet itself.
    #[must_use]
    pub fn placed(&self, src: &str) -> Option<Placed> {
        self.cards
            .cards
            .iter()
            .find(|(name, _)| name == src)
            .map(|(_, card)| card.placed)
            .or_else(|| self.sprites.get(src))
    }

    /// The page as it stands. `measure` is the text's ink width and `help` what the `Help`
    /// overlay is set in.
    #[must_use]
    pub fn draw(
        &self,
        look: &Look<'_>,
        measure: &dyn Fn(&str) -> f32,
        help: HelpFaces<'_>,
    ) -> Vec<Draw> {
        let placed = |src: &str| self.placed(src);
        let mut layers = draw_list(
            &self.picker,
            &self.layout,
            look.skin,
            look.frame,
            None,
            false,
            &placed,
            measure,
        );
        if !self.outdated()
            && let Some((_, Some(slideshow))) = &self.shown
        {
            let seconds = self.picker.since_selection();
            let alpha = (seconds / CARD_FADE_SECONDS).clamp(0.0, 1.0)
                * self.picker.entry_alpha(self.picker.index());
            layers.body.extend(
                slideshow
                    .draws_fading(seconds, STEP_FADE_SECONDS, &placed)
                    .into_iter()
                    .map(|draw| fade_draw(draw, alpha)),
            );
        }
        layers
            .body
            .extend(help_layer(&self.picker, &self.layout, &placed, help));
        let mut list = layers.flatten();
        if let (Some(ticker), Some(line)) = (&self.ticker, self.picker.unavailable()) {
            let measure = |text: &str, scale: f32| measure(text) * scale;
            list.extend(description_draws(ticker, line, None, &measure));
        }
        if let Some(legend) = &self.nav_legend {
            let shown = Prompts::of(self.layout.screen.navigation_buttons, Prompts::back(true));
            list.extend(legend.draw_prompts(&self.layout.faces, shown));
        }
        list.retain(|draw| {
            !matches!(
                draw,
                Draw::GlowStamp { .. } | Draw::GlowText { .. } | Draw::GlowTexel
            )
        });
        list
    }
}
