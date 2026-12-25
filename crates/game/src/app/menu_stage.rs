//! The menu stage, and the looping picture drawn behind it.

use crate::app::screen_stage::Screen;
use anyhow::Result;
use log::error;
use oag_raceplay::stereo::Side;

use crate::input::Button;
use crate::movie;
use crate::render::{Renderer, letterbox_in};
use oag_raceplay::pilots;
use oag_ui::frontend::{self, Draw};
use oag_ui::{font, menu};
use oag_ui_screens::marquee;

use crate::app::frontend_stage::HeldFrame;
use crate::app::gpu::Gpu;

/// The footer's `Confirm`/`Back` legend and tip ticker.
mod footer;
mod pause_card;
mod scene_blur;
/// What is drawn over the menus rather than as one of their pages: the pause tint
/// and Wipeout Pure's SINGLE PLAYER screens.
mod screens;
pub(crate) mod stereo;

use scene_blur::scene_blur_tick;
pub(crate) use screens::PAUSE_OVERLAY;

/// The pause screen drawn from the disc's own widgets: the screen read for this race's mode and
/// the title's table that says which row each widget is.
pub(crate) struct PauseView {
    pub(crate) screen: oag_ui_screens::pause::PauseScreen,
    /// The screens its rows open as pages of their own (the QUIT and RESTART rows' confirm
    /// screens, the ghost list), where the title authors them.
    pub(crate) opened: Vec<oag_ui_screens::pause::PauseScreen>,
    pub(crate) table: &'static oag_title::PauseMenu,
    /// Where the screen's textures sit on the menus' sprite sheet.
    pub(crate) sprites: Vec<(String, oag_ui::frontend::Placed)>,
    /// The card of the event the race was launched from, drawn on a screen that authors a
    /// `<Callout CurGameMode>`. `None` for a race launched from no card.
    pub(crate) card: Option<oag_ui::frontend::PauseCard>,
}

/// The front end, and everything only it needs.
/// The menus, and a renderer of their own.
///
/// Built from the same font atlas and sprite sheet the front end draws with,
/// rather than taken over from it: the menus have to be openable from somewhere
/// that is not the front end - a pause menu, eventually - and a stage that can
/// only exist downstream of another one cannot be. It costs one pipeline build
/// at a moment already spent loading.
pub(crate) struct MenuStage {
    pub(crate) renderer: Renderer,
    pub(crate) menu: menu::Menu,
    /// Where every row goes and what colour it is. Built once, when the menus
    /// open, from the title's own table and the line height of the face that
    /// will draw the rows - the two halves `menu::Skin` exists to join.
    pub(crate) skin: menu::Skin,
    /// The same face `renderer` draws rows in, kept a second time so a value
    /// column's width can be measured without reaching into the renderer's
    /// own, private atlas. Cheap to hold twice: [`font::Atlas`] is a small
    /// glyph table, not a GPU resource. See [`marquee::apply`].
    pub(crate) text_atlas: font::Atlas,
    /// The `Default`-role face `oag_ui_screens::campaign::footer`'s own prompts and
    /// tips draw through when their own `font` routes there (see
    /// `Draw::in_role`) - kept a second time for the same reason
    /// [`Self::text_atlas`] is: measuring a tip's
    /// width needs the atlas it will actually render in, not
    /// [`Self::text_atlas`]'s `menu`-role one. Not `Option`: every title has
    /// a `Default`-role atlas (`boot::load_font`'s own fallback is the
    /// built-in 5x7 set, never nothing), so this is always something to
    /// measure against, even on a title with no campaign screens at all.
    pub(crate) default_atlas: font::Atlas,
    /// The face a `font="Stats"`/`"scroll"` widget draws in, on a title that has one of its own
    /// ([`oag_title::MenuSkin::stats_font`]); what a description line's wrap measures against.
    pub(crate) stats_atlas: Option<font::Atlas>,
    /// The face a `font="small"` widget draws in, on a title that holds it in a glyph slot
    /// ([`oag_title::MenuSkin::small_font`]); what the footer prompts' widths measure against.
    pub(crate) small_atlas: Option<font::Atlas>,
    /// How the title this stage draws lays its text pens out ([`oag_ui_screens::shell::fonts::pens_of`]).
    pub(crate) pens: font::Pens,
    /// The disc's own frame around every page: what the screen clears to and
    /// the rules it draws. Read once, off the front-end XML this source shipped
    /// - see `menu::read_frame` - and empty for a title whose frame is unread.
    pub(crate) frame: menu::Frame,
    /// The front-end root's own `Confirm`/`Back` legend, carried from
    /// `Shell::nav_legend` - `None` on a source whose root authors no
    /// `NavigationController` this build reads. Drawn on every ordinary
    /// menu page (not the picker, the campaign screens or a frozen race),
    /// `Confirm` unconditionally and `Back` only past the tree's own root -
    /// see [`Self::render`]'s own call site for why that boundary and not
    /// a disc-measured one.
    pub(crate) nav_legend: Option<oag_ui_screens::campaign::footer::NavigationLegend>,
    /// The footer ticker layout, from `Shell::ticker`, and its free-running
    /// clock (advanced by [`Self::tick`]). See `footer::ticker_overlay`.
    pub(crate) ticker: Option<oag_ui_screens::campaign::footer::TickerLayout>,
    pub(crate) ticker_elapsed: f32,
    /// How far between the last two 60 Hz steps the next draw is, `1.0` being the last step
    /// exactly: set by the window per frame, and what every capture draws. The pickers' crafts
    /// and the campaign's cards are blended by it (`docs/rendering/between-ticks.md`, "The
    /// front end").
    pub(crate) draw_alpha: f32,
    /// The stereo eye this frame is drawn for and the depth setting's share, `None` in mono.
    /// The second (right) eye shows the movie frame the first one took.
    pub(crate) eye: Option<(Side, f32)>,
    /// The title's depth for a page change ([`oag_title::StereoLaw::page_change`]).
    pub(crate) page_depth: Option<f32>,
    /// The tint a title's own pause screen draws over the parked race, `None` on every other
    /// menu: the screen authors it and no footer ticker (`oag_title::PauseMenu`).
    pub(crate) pause_scrim: Option<[f32; 4]>,
    /// The pause screen as the disc lays it out, when the title has it and the tree opened on
    /// the pause page: drawn in place of the front end's list on that page.
    pub(crate) pause_view: Option<PauseView>,
    /// How far the blur over the parked race has come in (`a`, 0 to 1), while the pause screen
    /// blurs it ([`oag_ui_screens::pause::PauseScreen::blurs_scene`]); stepped by [`Self::tick`].
    pub(crate) scene_blur: f32,
    /// Whether the pad, not a pointer, spoke last: a pause screen of tiles shows its cursor then.
    pub(crate) pad_cursor: bool,
    /// The value marquee's clock: which row it is timing, and for how long.
    pub(crate) marquee: marquee::Timer,
    /// The modal prompt on screen, if one is: an on-screen keyboard or a
    /// yes/no. See [`crate::app::overlay`].
    ///
    /// **On the stage rather than on `Session`, and carrying its own
    /// purpose.** It is part of what is drawn, the same argument
    /// [`Self::backdrop`] makes one paragraph up - and while it is `Some` the
    /// menus behind it take no input at all, which is a fact about this
    /// stage's tick rather than about the session.
    pub(crate) prompt: Option<crate::app::overlay::Prompt>,
    /// The page change in flight, if one is.
    ///
    /// **The page the player left is kept as a finished draw list, not as a
    /// `Menu` to re-draw.** The transition only ever scales and fades what was
    /// already on screen, so a snapshot is both cheaper and more honest than a
    /// second model that would keep answering input.
    pub(crate) change: Option<PageChange>,
    /// The change that finished on the last step, kept for the one step a draw between steps
    /// still blends it into the page that arrived. Not a change in flight: nothing but that
    /// draw reads it, and the next step drops it.
    pub(crate) change_tail: Option<PageChange>,
    /// The seconds of the last step, which a draw between steps blends over.
    pub(crate) step_dt: f32,
    /// Where the disc's looping backdrop has got to, and where it goes on
    /// screen. `None` when this source has no backdrop, and then the rows are
    /// drawn on black exactly as they were before it existed.
    ///
    /// The player lives here rather than in `Session` because it is part of what
    /// is on screen: a stage that is not running should not be advancing a
    /// movie, and putting it here makes that structural instead of remembered.
    /// **It is usually not this stage's own player**: coming out of the boot
    /// sequence it is the one `Show Logo` was running, moved across rather than
    /// rebuilt, so the loop never restarts on the handoff. See
    /// [`menu_playhead`].
    pub(crate) backdrop: Option<Backdrop>,
    /// The style's animated backdrop, when this source has one - the model,
    /// ticked here off the same fixed step the movie is; its GPU side is in
    /// [`Self::renderer`]. `None` on every other source, and then the rows sit
    /// on the movie or on the page's clear.
    pub(crate) styled: Option<crate::boot::backdrop::Live>,
    /// Whether this title's front end blooms over the glow mask its widgets stamp
    /// ([`oag_title::Campaign::frontend_glow`]); the picker's stamps are dropped otherwise.
    pub(crate) frontend_glow: bool,
}

/// A page change part-way through.
///
/// Held for as long as the tween runs and then dropped. See
/// [`menu::Layers::zoomed`] for the effect and `docs/ui/menus-original.md` for
/// the capture it came off.
pub(crate) struct PageChange {
    /// The page being left, as it looked on its last frame.
    leaving: menu::Layers,
    /// The clock both halves share.
    tween: oag_ui::anim::Tween,
    /// How far each half travels.
    shape: menu::Transition,
}

/// The looping menu picture: a player, where it goes, and which frame is up.
pub(crate) struct Backdrop {
    pub(crate) player: frontend::Player,
    pub(crate) rect: [f32; 4],
    /// How far behind the screen stereo 3D puts the movie, `None` for a flat one.
    pub(crate) depth: Option<oag_title::MovieShape>,
    /// Which frame is **actually in the renderer's planes**, or `None` while none
    /// is.
    ///
    /// Not "which frame we would like": the decode happens on another thread, so
    /// there can genuinely be no picture yet, and `None` is what stops the video
    /// quad being drawn over zeroed planes - which is a green rectangle, not a
    /// black one. It is also what the draw list reports, so the list names the
    /// frame on screen rather than one that may not have arrived. See
    /// [`MenuStage::render`].
    ///
    /// **Coming out of the boot sequence this starts `Some`**, seeded by
    /// `Session::open_menus` from the picture the front end had on screen. It
    /// used to start `None` on every path, and the one to three frames of
    /// menu-on-black that produced were the flicker on the START press. **It
    /// also starts `Some` on the `escape` -> menus path now**: the playhead
    /// still restarts there deliberately - see [`menu_playhead`], which is
    /// where that judgement call is argued - but the picture does not have to,
    /// and carrying it is what [`Backdrop::held`] is for.
    pub(crate) shown: Option<usize>,
    /// The picture behind [`Self::shown`], kept past the moment it was taken
    /// from the feed - the same reason `FrontendStage::held_backdrop` exists,
    /// and for the same handoff, one stage later. `take_upto` pops, so without
    /// this the frame the menus were last drawing would already be gone from
    /// the ring by the time a race ends and `Session::open_menus` wants to seed
    /// the next `MenuStage` with it.
    pub(crate) held: Option<HeldFrame>,
}

/// The playhead the menus open on: the one already running, when there is one.
///
/// # Coming out of the boot sequence, there always is
///
/// `Show Logo` and the menus are two screens in front of **one** playback of
/// `Data\Movies\Backdrop`, not two playbacks of it: `Show Logo` is a child of
/// the `FE Screen` that owns the movie, so on hardware pressing START changes
/// which widgets are drawn over a loop that never stops. Building a
/// [`frontend::Player`] here instead put the picture back at frame zero on that
/// press, which is the jump a player who has run the original reported. So the
/// front end hands its playhead over - see
/// [`frontend::Frontend::take_backdrop`] - and this passes it straight through,
/// unmodified and un-rewound. There is one [`movie::Feed`] for the whole
/// session already, so nothing else has to move.
///
/// # Leaving a race goes on where it stopped
///
/// A race replaces the menu stage, and nothing advances the movie or takes a
/// frame from the feed while it is on screen or parked under the pause menu
/// ([`MenuStage::tick`], [`MenuStage::render`]). So the playhead is put aside
/// with the picture it was drawing ([`Session::keep_menu_backdrop`]) and the
/// next menu stage goes on from the same frame, without restarting the feed.
/// What the original does with the loop's phase across a race is not measured.
pub(crate) fn menu_playhead(
    carried: Option<frontend::Player>,
    frames: usize,
    frame_rate: (u64, u64),
) -> frontend::Player {
    carried.unwrap_or_else(|| {
        // `repeat`, which is the whole difference between this movie and the
        // intro: `FE Screen` sits under it for as long as a player is in the
        // menus, so it wraps rather than finishing on its last frame. See
        // `frontend::Player`.
        frontend::Player::new(frames, true, frame_rate)
    })
}

impl MenuStage {
    /// Whether the page on screen is the pause page of a tree that opened on it, or the page one of
    /// its rows asks on, drawn from the disc's own screen.
    pub(crate) fn on_pause_page(&self) -> bool {
        self.pause_screen_on_page().is_some()
    }

    /// The tint over a parked race behind the page on screen: the pause screen's own, or on a page
    /// opened from it the title's [`oag_title::PauseMenu::page_scrim_argb`] where it has one.
    fn frozen_scrim(&self) -> [f32; 4] {
        let page_tint = self
            .pause_view
            .as_ref()
            .filter(|_| self.pause_screen_on_page().is_none())
            .and_then(|view| view.table.page_scrim_argb)
            .map(oag_ui::screen::argb_to_rgba);
        page_tint.unwrap_or_else(|| self.pause_scrim.unwrap_or(PAUSE_OVERLAY))
    }

    /// The page on screen drawn from the disc's own pause or confirm screen, when it is one.
    pub(crate) fn pause_draw(&self) -> Option<menu::Layers> {
        let (view, screen) = (self.pause_view.as_ref()?, self.pause_screen_on_page()?);
        let card = view.card_draws(screen, Some(&self.text_atlas));
        Some(oag_ui_screens::pause::draw_list_for(
            screen,
            view.table,
            &self.menu,
            &self.skin,
            &self.frame,
            &|src| {
                view.sprites
                    .iter()
                    .find(|(path, _)| path == src)
                    .map(|(_, placed)| *placed)
            },
            oag_ui_screens::pause::TileView {
                pad_cursor: self.pad_cursor,
                card: &card,
            },
        ))
    }

    /// On a pause screen of tiles the pad's LEFT and RIGHT move the cursor to the tile that way
    /// along its row; UP and DOWN stay the menu's, walking every tile in the file's order, which is
    /// what keeps every tile reachable and a drive's `select` working. A press is taken only when a
    /// tile lies that way, so at an edge it stays the menu's.
    pub(crate) fn step_pause_tiles(&mut self, input: &mut oag_core::buttons::Input) {
        use oag_core::buttons::Button;
        use oag_ui::menu::nav::Dir;
        for (button, dir) in [(Button::Left, Dir::Left), (Button::Right, Dir::Right)] {
            if !input.is_pressed(button) {
                continue;
            }
            if let Some(row) = self.tile_toward(dir) {
                input.consume_press(button);
                self.menu.move_to_row(row);
            }
        }
    }

    fn tile_toward(&self, dir: oag_ui::menu::nav::Dir) -> Option<usize> {
        let (view, screen) = (self.pause_view.as_ref()?, self.pause_screen_on_page()?);
        oag_ui_screens::pause::tile_neighbour(screen, view.table, &self.menu, &self.skin, dir)
    }

    /// The disc's screen the page on screen is drawn from: the pause screen, or the confirm screen
    /// the page of one of its rows stands for.
    pub(crate) fn pause_screen_on_page(&self) -> Option<&oag_ui_screens::pause::PauseScreen> {
        let view = self.pause_view.as_ref()?;
        let id = self.menu.page().id.as_str();
        if id == menu::PAUSE_PAGE {
            return Some(&view.screen);
        }
        let name = id.strip_prefix(menu::SCREEN_PAGE_PREFIX)?;
        view.opened.iter().find(|screen| screen.name() == name)
    }

    /// Advances the backdrop by one tick.
    ///
    /// Driven from the same fixed `dt` the simulation is, and for the same
    /// reason the front end's movie is: nothing here reads the wall clock. The
    /// player wraps rather than finishing - it is a loop, which is the whole
    /// difference between this movie and the intro. `bands` is this tick's
    /// snapshot of the audio analysis, which the simulation never sees, and
    /// with music playing the only thing here two runs do not share.
    ///
    /// `backdrop_runs` is `false` on a frame `--drive` spends waiting (`Dev::waiting`), and
    /// while a race is parked under the menus and nothing of the backdrop shows.
    pub(crate) fn tick(
        &mut self,
        dt: f64,
        bands: &[f32; oag_ui::backdrop::BANDS],
        backdrop_runs: bool,
        // The screen over the menus, whose own clocks run off the same tick.
        screen: Option<&mut Screen>,
    ) {
        if let Some(backdrop) = self.backdrop.as_mut().filter(|_| backdrop_runs) {
            backdrop.player.update(dt);
        }
        let blurs = self
            .pause_view
            .as_ref()
            .is_some_and(|view| view.screen.blurs_scene());
        self.scene_blur = scene_blur_tick(self.scene_blur, blurs);
        // One clip frame per tick: the original counts its clip up once per
        // rendered frame at sixty, and the stage's step is the same sixty.
        if let Some(styled) = self.styled.as_mut().filter(|_| backdrop_runs) {
            styled.tick(self.menu.depth() == 1, bands);
        }
        // The same fixed `dt` the backdrop is stepped with, and for the same
        // reason: nothing on this stage reads the wall clock, so two runs of
        // the same `--ticks` produce the same picture. See `oag_ui::anim`.
        self.change_tail = None;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a tick is milliseconds; f32 holds it exactly"
        )]
        {
            self.step_dt = dt as f32;
        }
        if let Some(change) = &mut self.change {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a tick is milliseconds; f32 holds it exactly"
            )]
            change.tween.advance(dt as f32);
            if change.tween.done() {
                self.change_tail = self.change.take();
            }
        }
        // This stage's own footer ticker clock, free-running alongside the marquee's.
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a tick is milliseconds; f32 holds it exactly"
        )]
        {
            let focus = marquee::row_key(&self.menu);
            self.marquee.tick(dt as f32, focus);
            self.ticker_elapsed += dt as f32;
        }
        // The campaign footer's own ticker clock - free-running, the same
        // "no reset on a screen change" choice the marquee's own pulse
        // above is documented making, since nothing measured says the
        // original restarts it either. See `CampaignStage::tick_ticker`.
        let mut screen = screen;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a tick is milliseconds; f32 holds it exactly"
        )]
        if let Some(Screen::Campaign(campaign)) = screen.as_deref_mut() {
            campaign.set_draw_alpha(1.0);
            campaign.tick_ticker(dt as f32);
            campaign.tick_cards(dt as f32);
            if let Some(editor) = campaign.editor.as_mut() {
                editor.pulse.tick(dt as f32);
            }
        }
        // The selected row's own pulse, measured on Pulse - see
        // `oag_title::MenuSkin::selected_pulse_period_secs`. Free-running like
        // the marquee's clock is reset-on-focus-change: unconditional here
        // because nothing measured suggests the original resets phase on a
        // selection change.
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a tick is milliseconds; f32 holds it exactly"
        )]
        self.skin.tick_pulse(dt as f32);
        // The blocks behind HD's entries ease toward their selected width
        // at the executable's own rate, one step per tick - `Menu` keeps the
        // fraction and the skin says what it is worth. A title with no
        // blocks ticks a fraction nothing reads.
        self.menu
            .tick_focus(self.skin.blocks().map_or(1.0, |blocks| blocks.ease));
        // A flicked long page coasts on its own clock - `oag_ui::kinetic`.
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a tick is milliseconds; f32 holds it exactly"
        )]
        self.menu.tick_scroll(dt as f32);
        // And a flicked licence text, over the page.
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a tick is milliseconds; f32 holds it exactly"
        )]
        if let Some(prompt) = self.prompt.as_mut() {
            prompt.tick(dt as f32);
        }
        // The picker's own clock - the turntable - off the same fixed tick, and the
        // craft's depth fit, which the original steps once a frame.
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a tick is milliseconds; f32 holds it exactly"
        )]
        let dt = dt as f32;
        let aspect = self.skin.space().display_aspect;
        let Some(Screen::Picker(open)) = screen else {
            return;
        };
        for picker in [Some(&mut open.picker), open.partner.as_deref_mut()]
            .into_iter()
            .flatten()
        {
            picker.set_draw_alpha(1.0);
            picker.model.tick(dt);
            picker.tick_step(aspect, dt);
            picker.tick_fly_by(dt);
        }
    }

    /// The footer ticker's clock as the next draw shows it: the last step's, less the part of a
    /// step the frame is short of the next one.
    pub(crate) fn drawn_ticker_elapsed(&self) -> f32 {
        (self.ticker_elapsed - (1.0 - self.draw_alpha) * self.step_dt).max(0.0)
    }

    /// Starts a page change, snapshotting the page being left.
    ///
    /// Called after the model has already moved, so `leaving` is passed in
    /// rather than drawn here - the page it holds no longer exists as far as
    /// the model is concerned.
    ///
    /// A transition already in flight is **replaced**, not queued: a player
    /// holding a direction moves faster than half a second a page, and queueing
    /// would run the menus behind the input by however long the player kept
    /// going.
    pub(crate) fn begin_change(&mut self, leaving: menu::Layers) {
        self.change_tail = None;
        self.change = Some(PageChange {
            leaving,
            tween: oag_ui::anim::Tween::new(self.skin.transition_secs()),
            shape: menu::Transition::default(),
        });
    }

    /// Draws the page, uploading whatever backdrop frame the decode thread has
    /// ready.
    ///
    /// # The decode used to be on this thread, and it cost up to 30 ms a frame
    ///
    /// **Measured on the PSP backdrop, release build: `FrameStore::read_frame`
    /// took 0.03 ms to 30 ms for one frame**, depending on where in the movie the
    /// loop had got to - about 5 ms through the quiet half, 12-30 ms through the
    /// busy one, with every other call nearly free because the decoder's frame
    /// delay is 1. The upload was 0.06 ms and never the problem. At 30 frame
    /// changes a second that was **roughly a quarter of every second spent
    /// decoding on the thread that also draws**, which capped a 240-limited loop
    /// near 180 and, unlimited, hid inside an average that looked fine while
    /// individual frames were tens of milliseconds long.
    ///
    /// It is now a [`movie::Feed`]: a worker thread decodes ahead into a small
    /// ring and this asks for the newest frame at or before the playhead. What is
    /// left on this thread is the upload, and only on a frame that changed. See
    /// [ADR-0010](../../docs/architecture/adr/0010-movie-decode-thread.md).
    ///
    /// # A frame that has not arrived is not a frame
    ///
    /// `take_upto` returning `None` is ordinary and means *keep what is on
    /// screen*. It happens for the first frame or two after the menus open, and
    /// it would happen again if the worker ever fell behind. Two rules follow,
    /// and both are load-bearing rather than defensive:
    ///
    /// - **Nothing is uploaded**, so the planes keep the last good picture. A
    ///   frame held one frame longer is invisible at 30 Hz.
    /// - **With no picture at all, the video draw is left out entirely.** Zeroed
    ///   I420 planes are not black - `Y=0, U=0, V=0` is green - so drawing the
    ///   quad before the first frame lands would flash green over the menu. The
    ///   rows draw on black instead, exactly as they do on a source with no
    ///   backdrop.
    #[expect(
        clippy::too_many_arguments,
        reason = "frozen_race is one more fact the caller already has"
    )]
    pub(crate) fn render(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        viewport: (f32, f32, f32, f32),
        feed: Option<&mut movie::Feed>,
        // The **live** table, off `Session::controls` - not
        // `oag_input::keys::bound_keys`'s default one. This stage holds no
        // input state of its own to read it from; see `Session::draw`'s call
        // site for why the closure has to be built there instead.
        bound_keys: &dyn Fn(Button) -> Vec<&'static str>,
        // Whether `ActivityStack::paused_race` holds a parked race, off
        // `Session::draw` - this stage holds no session state of its own to
        // read it from either. Changes two things: the disc's own looping
        // backdrop is left out (see `shown` below - the parked race's own
        // picture is what shows through instead), and this draws with
        // `LoadOp::Load` plus a translucent [`PAUSE_OVERLAY`] rather than
        // clearing to black. `Session::draw` has already resolved the
        // parked race's scene into `view` by the time this runs, past
        // `has_scene`, which is what there is to load rather than clear -
        // and `resolve_scene` clears the *whole* target to black before it
        // draws that scene into its own rect, per `Framebuffer::present`, so
        // the aspect bars outside it are exactly as black as they would be
        // from this stage's own clear on an ordinary frame.
        //
        // **The gap this used to leave is closed**: a `<ScreenClear>`, a
        // `MenuSkin::background` and any mark covering the whole screen are
        // one group in `menu::Frame::backdrops` - everything that sits under
        // the movie - and `race_behind` drops the group rather than filtering
        // its members one at a time. So none of the three can paint over the
        // parked race any more, which the two tests in
        // `menu/tests/frame.rs` pin directly.
        frozen_race: bool,
        // The CONTROLS page's key-capture prompt, already resolved to text
        // and off `Session::awaiting_binding` - `Session::draw`'s call site
        // again, for the same reason `bound_keys` and `frozen_race` both
        // are: this stage holds no session state of its own. `Some` draws
        // `oag_ui_screens::prompt::message_draw` over everything else, last, so a
        // capture reads as the page being frozen rather than broken - the
        // gap `docs/architecture/menus.md`'s Rebinding section names as this
        // project's own, not the disc's.
        binding_prompt: Option<&str>,
        // What the `AXIS` row on the AI PILOTS page currently means, off
        // `Session::draw`'s call site - this stage holds no `StringTable` of
        // its own to read `pilots::axis_preview_for` with. `Some` draws one
        // more line under the rows, in the same slot a warning or a restart
        // note would use; see `oag_ui_screens::prompt::axis_preview_draw`'s own
        // doc for why that is not `message_draw`'s modal shape.
        axis_preview: Option<&str>,
        // The RECORDS page's own per-class table, off `Session::draw`'s call
        // site the same way `axis_preview` is - this stage holds no
        // `oag_records::Store` either. Empty off any page but RECORDS; see
        // `crate::app::records_page::table_for`'s own doc for why this is several
        // lines rather than the single one `axis_preview` occupies, and
        // `oag_ui_screens::prompt::record_row_draw` for how each pair is drawn.
        records_table: &[(String, String)],
        // This source's honest tip rotation - see `crate::records::ticker_tips`.
        ticker_tips: &[String],
        // `view`'s own full size, which a pillarboxed window makes different
        // from `viewport` - the picker's preview pass needs it for its depth
        // attachment, the same reason `RaceStage::draw_hud` takes it.
        target_size: (u32, u32),
        // The screen over the menus, drawn instead of the rows (ADR-0104).
        screen: Option<&mut Screen>,
    ) -> Result<()> {
        // The chrome reaches the edges of a window taller than the grid (`oag_ui::bands`).
        self.skin.set_reach(oag_ui::bands::Reach::new(
            self.skin.space(),
            viewport,
            &self.frame,
        ));
        // A page over a parked race ends its frame in the front end's bloom like any other.
        self.renderer.set_glow_over_scene(frozen_race);
        let depth = self.backdrop.as_ref().and_then(|backdrop| backdrop.depth);
        self.renderer
            .set_movie_warp(stereo::movie_warp(depth, self.eye));
        let shown = match (&mut self.backdrop, feed) {
            (Some(backdrop), Some(feed)) => {
                // Surfaced before the frame it would have been, and once: the
                // feed hands a decode failure over exactly one time.
                if let Some(reason) = feed.take_error() {
                    error!("decoding the menu backdrop: {reason}");
                }
                // None over a parked race, whose picture is what shows. The second eye takes
                // none either: the decoder can land a frame between the two.
                if !frozen_race
                    && !matches!(self.eye, Some((Side::Right, _)))
                    && let Some(frame) = feed.take_upto(backdrop.player.position())
                {
                    log::trace!("menu backdrop: took frame {}", frame.index);
                    self.renderer.upload_frame(&gpu.queue, &frame.picture)?;
                    backdrop.shown = Some(frame.index);
                    backdrop.held = Some(HeldFrame {
                        index: frame.index,
                        picture: frame.picture,
                    });
                }
                // The frame on screen, not the one the playhead names.
                backdrop.shown.map(|frame| menu::Backdrop {
                    rect: stereo::movie_rect(backdrop.rect, backdrop.depth, self.eye),
                    frame,
                    position: backdrop.player.position(),
                })
            }
            // Frames that could not be opened are no backdrop: drawing the empty
            // planes would be a green rectangle rather than a missing picture.
            _ => None,
        };
        // The movie where there is one, else the style's backdrop for this tick
        // - sized to the viewport, for the root (`Main Menu`) or any other page.
        let shown = shown.map(menu::Picture::from).or_else(|| {
            Some(
                self.styled
                    .as_ref()?
                    .picture(viewport, self.menu.depth() == 1),
            )
        });
        // A selection screen replaces the rows outright, in the same frame; its
        // preview goes on last, a 3D pass over the finished picture. No marquee,
        // page tween or prompt applies. A circuit's stills live on a sheet of
        // the screen's own, handed to the renderer once per selection.
        let mut screen = screen;
        let pickers = match screen.as_deref_mut() {
            Some(Screen::Picker(open)) => Some(open),
            _ => None,
        };
        let picker_footer =
            self.picker_footer(pickers.as_deref().map(|open| &open.picker), ticker_tips);
        // The selected entry's description, typed from when the selection last moved, as the
        // chain screens type theirs (`description_overlay`).
        let description = pickers
            .as_deref()
            .map(|open| &open.picker)
            .and_then(|picker| {
                let text = picker.model.description()?;
                Some(self.description_overlay(text, picker.model.since_selection()))
            })
            .filter(|_| !frozen_race)
            .unwrap_or_default();
        if let Some(open) = pickers {
            let picker = &mut open.picker;
            picker.set_draw_alpha(self.draw_alpha);
            if let Some(partner) = open.partner.as_deref_mut() {
                partner.set_draw_alpha(self.draw_alpha);
            }
            let picker = &mut open.picker;
            if let Some(sheet) = picker.take_sheet() {
                self.renderer.set_sprites(&gpu.device, &gpu.queue, sheet);
            }
            let mut layers = oag_ui_screens::picker::draw_list(
                &picker.model,
                &picker.layout,
                &self.skin,
                &self.frame,
                if frozen_race { None } else { shown },
                frozen_race,
                &|src| picker.placed(src),
                &oag_ui_screens::shell::fonts::text_ink(&self.text_atlas, self.pens),
            );
            layers.body.extend(picker.slideshow_draws());
            picker.pump_fly_by(&mut self.renderer, gpu);
            // The other seat's half of a shared Ship Select.
            if let Some(partner) = open.partner.as_mut() {
                let other = oag_ui_screens::picker::draw_list(
                    &partner.model,
                    &partner.layout,
                    &self.skin,
                    &self.frame,
                    None,
                    true,
                    &|src| partner.placed(src),
                    &oag_ui_screens::shell::fonts::text_ink(&self.text_atlas, self.pens),
                );
                layers.chrome.extend(other.chrome);
                layers.body.extend(other.body);
                layers.body.extend(partner.slideshow_draws());
            }
            layers
                .chrome
                .extend(footer::hd_nav(&self.nav_legend, picker));
            let layers = crate::campaign::gate_glow(self.frontend_glow, &self.skin, layers);
            let (mut flat, ticker_clip) = footer::append(layers.flatten(), picker_footer);
            flat.extend(description);
            // The screen's Help goes over the page, its footer and the 3D preview, in a pass of
            // its own after them (below): its dimming covers the craft too.
            let help_draws: Vec<Draw> = match &picker.layout.help {
                Some(help) if picker.model.help_open() => help.draw(
                    &|src| picker.placed(src),
                    &self.text_atlas,
                    small_help_face(&self.skin, self.small_atlas.as_ref(), self.pens),
                    picker.model.help_text(),
                ),
                _ => Vec::new(),
            };
            let partner = open.partner.as_deref();
            let clips = oag_ui_screens::picker::credit::scroll(
                &mut flat,
                usize::from(frozen_race),
                [Some(&*picker), partner].map(|seat| seat.map(|s| (&s.model, &s.layout))),
                &|role, text| self.renderer.text_width(role, text),
            );
            let list: Vec<Draw> = if frozen_race {
                std::iter::once(Draw::Fill {
                    rect: overlay_rect(self.skin.space(), viewport),
                    color: self.frozen_scrim(),
                })
                .chain(flat)
                .collect()
            } else {
                flat
            };
            let load = if frozen_race {
                wgpu::LoadOp::Load
            } else {
                wgpu::LoadOp::Clear(wgpu::Color::BLACK)
            };
            let placing = (self.skin.space(), self.renderer.inset());
            // The craft goes into the scene the Fury backdrop's chain reads, as the original
            // draws it, so its exposure and bloom are the chain's; anything else over the page.
            let scene_frame = self.renderer.fury_scene_frame(&list);
            self.renderer.set_clips(clips);
            let any_craft = picker.craft_in_scene()
                || open
                    .partner
                    .as_ref()
                    .is_some_and(|partner| partner.craft_in_scene());
            let in_scene = any_craft && scene_frame.is_some();
            if let Some(frame) = scene_frame.filter(|_| in_scene) {
                let partner = open.partner.as_deref_mut();
                self.renderer.prepare_fury_scene(
                    (&gpu.device, &gpu.queue, encoder),
                    frame,
                    (viewport.2 as u32, viewport.3 as u32),
                    &mut craft_layer(picker, partner, placing),
                    self.draw_alpha < 1.0,
                );
            }
            self.renderer.render_with(
                load,
                &gpu.device,
                &gpu.queue,
                encoder,
                view,
                &list,
                viewport,
                footer::resolve_clip(None, ticker_clip, frozen_race),
            );
            // A craft built for the scene with no backdrop under it this frame (a parked race
            // behind the page) can go over the page only where the surface shares the layer's
            // format; it is unexposed there.
            let page_takes_scene = gpu.output.config.format == crate::render::SCENE_LAYER_FORMAT;
            let seats = std::iter::once(picker).chain(open.partner.as_deref_mut());
            for seat in
                seats.filter(|seat| !seat.craft_in_scene() || (!in_scene && page_takes_scene))
            {
                seat.draw_preview(
                    (&gpu.device, &gpu.queue),
                    encoder,
                    view,
                    viewport,
                    target_size,
                    placing,
                );
            }
            if !help_draws.is_empty() {
                // A second pass into the same encoder: its quads need a buffer of their own.
                self.renderer.renew_quad_buffer(&gpu.device);
                self.renderer.render_with(
                    wgpu::LoadOp::Load,
                    &gpu.device,
                    &gpu.queue,
                    encoder,
                    view,
                    &help_draws,
                    viewport,
                    None,
                );
            }
            return Ok(());
        }
        if let Some(Screen::PureChain(open)) = screen.as_deref_mut() {
            return self.render_pure_chain(
                open,
                screens::encoding(gpu, encoder, view),
                screens::PageBehind {
                    viewport,
                    shown,
                    frozen_race,
                    ticker_tips,
                },
            );
        }
        if let Some(Screen::PureReveal(open)) = screen.as_deref_mut() {
            let list = open.draws();
            self.renderer.render(
                &gpu.device,
                &gpu.queue,
                encoder,
                view,
                &list,
                viewport,
                None,
            );
            return Ok(());
        }
        if let Some(Screen::Join(open)) = screen.as_deref_mut() {
            return self.render_join(
                open.screen(),
                screens::encoding(gpu, encoder, view),
                screens::PageBehind {
                    viewport,
                    shown,
                    frozen_race,
                    ticker_tips,
                },
            );
        }
        if let Some(Screen::Lan(lan)) = screen.as_deref_mut() {
            return self.render_join(
                lan,
                screens::encoding(gpu, encoder, view),
                screens::PageBehind {
                    viewport,
                    shown,
                    frozen_race,
                    ticker_tips,
                },
            );
        }
        if let Some(Screen::WindowLayout(open)) = screen.as_deref_mut() {
            return self.render_window_layout(
                open,
                screens::encoding(gpu, encoder, view),
                screens::PageBehind {
                    viewport,
                    shown,
                    frozen_race,
                    ticker_tips,
                },
            );
        }
        if let Some(Screen::SeatAssign(open)) = screen.as_deref_mut() {
            return self.render_seat_assign(
                open,
                screens::encoding(gpu, encoder, view),
                screens::PageBehind {
                    viewport,
                    shown,
                    frozen_race,
                    ticker_tips,
                },
            );
        }
        // The Race Campaign's own screens - no preview mesh, no slideshow:
        // both are plain 2D widget draws off `CellMode_Definition.xml`, the
        // same pass a picker's own body uses without the 3D tail.
        if let Some(Screen::Campaign(campaign)) = screen {
            campaign.set_draw_alpha(self.draw_alpha);
            // Set by the non-HD arm below, when this frame draws one at
            // all - what the clip lookup after `flatten` searches for.
            // HD/Fury draws no ticker of its own yet, so this stays `None`
            // on that branch.
            let mut ticker_draw: Option<Draw> = None;
            // Wipeout HD/Fury draws a completely different screen behind the
            // same two names - see `oag_ui_screens::campaign::hd`'s own module doc.
            let layers = if campaign.is_hd() {
                match &campaign.screen {
                    // `Campaign Selection` (HD and Omega) ahead of `Grid
                    // Selection`. See `crate::app::campaign_stage`'s own module
                    // doc. `selection_layout` is `None` only when
                    // `Screen::Selection` itself could never have been
                    // built (`CampaignStage::new`'s own invariant), so the
                    // fallback below is never actually reached - kept
                    // rather than a panic in a render path regardless.
                    crate::app::campaign_stage::Screen::Selection(model) => {
                        match campaign.selection_layout() {
                            Some(layout) => {
                                let gold = campaign.campaign_gold_medals();
                                let footer_overlay = campaign.nav_legend_draw(&layout.faces);
                                oag_ui_screens::campaign::selection::draw_list(
                                    model,
                                    layout,
                                    &self.skin,
                                    &self.frame,
                                    &campaign.strings,
                                    &gold,
                                    0,
                                    if frozen_race { None } else { shown },
                                    frozen_race,
                                    &|src| campaign.sprites.get(src),
                                    &footer_overlay,
                                    !campaign.flyer_shows().is_empty(),
                                )
                            }
                            None => oag_ui::menu::Layers::default(),
                        }
                    }
                    crate::app::campaign_stage::Screen::Grid(model) => {
                        let footer_overlay =
                            campaign.nav_legend_draw(&campaign.grid_layout().faces);
                        oag_ui_screens::campaign::hd::hd_grid_draw_list(
                            model,
                            campaign.grid_layout(),
                            &self.skin,
                            &self.frame,
                            &campaign.strings,
                            if frozen_race { None } else { shown },
                            frozen_race,
                            &|src| campaign.sprites.get(src),
                            &footer_overlay,
                        )
                    }
                    crate::app::campaign_stage::Screen::Cell { model, .. } => {
                        let (grid_index, grid_count, grid_summary, art) =
                            campaign.cell_grid_summary().unwrap_or_else(|| {
                                let empty = oag_ui_screens::campaign::GridSummary::empty();
                                (0, 1, empty, campaign.cell_art(None))
                            });
                        // No ticker: HD's shared `Skin.xml` has no `TextInfoIsAlwaysLast` viewport.
                        let footer_overlay =
                            campaign.nav_legend_draw(&campaign.cell_layout().faces);
                        oag_ui_screens::campaign::hd::hd_cell_draw_list(
                            model,
                            campaign.cell_layout(),
                            &self.skin,
                            &self.frame,
                            &campaign.strings,
                            campaign.circuit_names(),
                            grid_index,
                            grid_count,
                            &grid_summary,
                            &art,
                            if frozen_race { None } else { shown },
                            frozen_race,
                            &|src| campaign.sprites.get(src),
                            &footer_overlay,
                        )
                    }
                }
            } else {
                // The ticker's tips draw in the `Default` role.
                let default_measure =
                    oag_ui_screens::shell::fonts::text_ink(&self.default_atlas, self.pens);
                if let Some(editor) = &campaign.editor {
                    let faces = &campaign.cell_layout().faces;
                    let mut footer_overlay = campaign.nav_legend_draw(faces);
                    let ticker = campaign.ticker_draw(faces, &default_measure);
                    ticker_draw = ticker.clone();
                    footer_overlay.extend(ticker);
                    let shown_rows = editor.shown();
                    oag_ui_screens::campaign::editor::draw_list(
                        &shown_rows.view(&editor.pulse, editor.model.cursor()),
                        campaign.cell_layout(),
                        &self.skin,
                        &self.frame,
                        if frozen_race { None } else { shown },
                        frozen_race,
                        &|src| campaign.sprites.get(src),
                        &footer_overlay,
                    )
                } else {
                    match &campaign.screen {
                        // Never built for a non-HD title - see
                        // `crate::app::campaign_stage::Screen::Selection`'s own doc.
                        crate::app::campaign_stage::Screen::Selection(_) => {
                            oag_ui::menu::Layers::default()
                        }
                        crate::app::campaign_stage::Screen::Grid(model) => {
                            let ticker = campaign
                                .ticker_draw(&campaign.grid_layout().faces, &default_measure);
                            ticker_draw = ticker.clone();
                            let footer_overlay: Vec<Draw> = ticker.into_iter().collect();
                            oag_ui_screens::campaign::grid_draw_list(
                                model,
                                campaign.grid_layout(),
                                &self.skin,
                                &self.frame,
                                &campaign.strings,
                                if frozen_race { None } else { shown },
                                frozen_race,
                                &|src| campaign.sprites.get(src),
                                &footer_overlay,
                            )
                        }
                        crate::app::campaign_stage::Screen::Cell { model, .. } => {
                            let faces = &campaign.cell_layout().faces;
                            let mut footer_overlay = campaign.nav_legend_draw(faces);
                            let ticker = campaign.ticker_draw(faces, &default_measure);
                            ticker_draw = ticker.clone();
                            footer_overlay.extend(ticker);
                            // `Cell Help`'s overlay, over the page and its dimming
                            // backdrop with it: see `cell_help_draw`'s own doc.
                            let help = if model.help_open()
                                && let Some(cell_help) = campaign.cell_help_layout()
                            {
                                oag_ui_screens::campaign::cell_help_draw(
                                    cell_help,
                                    &|src| campaign.sprites.get(src),
                                    &self.text_atlas,
                                    small_help_face(
                                        &self.skin,
                                        self.small_atlas.as_ref(),
                                        self.pens,
                                    ),
                                )
                            } else {
                                Vec::new()
                            };
                            let mut layers = oag_ui_screens::campaign::cell_draw_list(
                                model,
                                campaign.cell_layout(),
                                &self.skin,
                                &self.frame,
                                &campaign.strings,
                                if frozen_race { None } else { shown },
                                frozen_race,
                                &|src| campaign.sprites.get(src),
                                &footer_overlay,
                            );
                            layers.body.extend(help);
                            layers
                        }
                    }
                }
            };
            let layers = crate::campaign::gate_glow(campaign.frontend_glow, &self.skin, layers);
            let split = layers.backdrop.len();
            let flat = layers.flatten();
            // The ticker's own clip: `Renderer::render_with`'s `clip` is
            // keyed on a draw's index in the *flattened* list
            // (`oag_ui_screens::marquee`'s own row-value scroll works the same way),
            // so this finds `ticker_draw`'s value again by equality rather
            // than carrying an index computed before `flatten` reordered
            // nothing - a Fury/HD frame has no ticker at all, and
            // `ticker_draw` is `None` there, so `position` never runs.
            if let Some(draw) = ticker_draw.as_mut() {
                // Where `flatten` put it, if the window is taller than the grid.
                self.skin.reach().chrome(draw);
            }
            let clip = ticker_draw.as_ref().and_then(|draw| {
                let index = flat.iter().position(|d| d == draw)?;
                let (left, right) = campaign.ticker_clip_bounds()?;
                Some((index, left, right))
            });
            let list: Vec<Draw> = if frozen_race {
                std::iter::once(Draw::Fill {
                    rect: overlay_rect(self.skin.space(), viewport),
                    color: self.frozen_scrim(),
                })
                .chain(flat)
                .collect()
            } else {
                flat
            };
            // The campaign editor's name keyboard, over the screen.
            let list: Vec<Draw> = match &self.prompt {
                Some(prompt) => list
                    .into_iter()
                    .chain(self.over_reach(prompt.draw(&self.skin)))
                    .collect(),
                None => list,
            };
            // The pause overlay's `Fill` above shifts every index by one -
            // `clip` was found against the unshifted list, so it has to
            // move with it.
            let clip = clip.map(|(index, left, right)| {
                (if frozen_race { index + 1 } else { index }, left, right)
            });
            let load = if frozen_race {
                wgpu::LoadOp::Load
            } else {
                wgpu::LoadOp::Clear(wgpu::Color::BLACK)
            };
            // The flyer cards go between the backdrop and the widgets -
            // `Grid Selection`'s one, `Campaign Selection`'s two; every other
            // campaign screen has none, which makes this exactly
            // `Renderer::render_with`.
            let shows = campaign.flyer_shows();
            let cards = campaign
                .flyers
                .as_ref()
                .map(|flyers| (flyers, shows.as_slice()));
            crate::flyer::render_list(
                &mut self.renderer,
                load,
                (&gpu.device, &gpu.queue, gpu.output.config.format),
                encoder,
                view,
                (&list, split),
                (viewport, target_size, self.skin.space()),
                cards.filter(|_| !frozen_race),
                clip,
                self.draw_alpha < 1.0,
            );
            return Ok(());
        }
        // Refreshed every frame, off whichever page is current, rather than
        // once when the menus opened: a player can navigate to a page with a
        // different reservation need (AI PILOTS today, see
        // `pilots::page_reserves_axis_preview`) without anything else in the
        // frame loop calling back into `menu::visible_rows` for it. Keeping
        // `self.menu`'s own cached figure in step with the page on screen is
        // what lets `rows::draw` read it straight off `Menu::visible_rows`
        // instead of recomputing a second, possibly-disagreeing answer of
        // its own - see that method's doc.
        let reserve_note = reserves_note(&self.menu);
        self.menu
            .set_visible_rows(menu::visible_rows(&self.skin, &self.frame, reserve_note));
        let mut arriving = menu::draw_list(
            &self.menu,
            &self.skin,
            bound_keys,
            &oag_ui_screens::shell::fonts::text_ink(&self.text_atlas, self.pens),
            // `None` over a parked race: the picture behind the menus is the
            // race's own, not the disc's backdrop movie.
            if frozen_race { None } else { shown },
            &self.frame,
            frozen_race,
        );
        // The pause screen is the disc's own widgets where the title carries them.
        if let Some(drawn) = self.pause_draw() {
            arriving.chrome = drawn.chrome;
            arriving.body = drawn.body;
        }
        // The last step of a change is blended into the page that arrived too, where the draw
        // is between steps; at the step itself the page has arrived and nothing is held.
        let tail = self.change_tail.as_ref().filter(|_| self.draw_alpha < 1.0);
        let back = (1.0 - self.draw_alpha) * self.step_dt;
        let (list, clip, extra_clips) = match self.change.as_ref().or(tail) {
            // The page being left grows and fades out; the one arriving grows
            // into place from smaller and fades in. Both run off one tween, so
            // they cannot drift apart. The backdrop is drawn once, by the page
            // arriving, because it is the same looping movie either way.
            Some(change) => {
                let t = change.tween.eased_back(back);
                let shape = &change.shape;
                let (out, into) = (
                    1.0 + (shape.out_scale - 1.0) * t,
                    shape.in_scale + (1.0 - shape.in_scale) * t,
                );
                let mut going = change.leaving.clone().zoomed(shape.origin, out, 1.0 - t);
                let mut coming = arriving.zoomed(shape.origin, into, t);
                let width = self.skin.space().size.0;
                stereo::page_in_depth(&mut going.body, out, width, self.page_depth, self.eye);
                stereo::page_in_depth(&mut coming.body, into, width, self.page_depth, self.eye);
                let mut list = coming.backdrop.clone();
                list.extend(going.chrome);
                list.extend(going.body);
                list.extend(coming.chrome);
                list.extend(coming.body);
                (list, None, Vec::new())
            }
            // No transition in flight, so this is the picture staying on
            // screen rather than one mid-fade - the only time a marquee runs.
            // A fading, scaling row is not where a player is reading, so
            // `change.is_some()` skips this rather than scrolling a row
            // nobody can make out anyway.
            None => {
                let (list, clips) = marquee::apply_page(
                    arriving.flatten(),
                    &self.menu,
                    &self.skin,
                    &self.frame,
                    &|role, text| self.renderer.text_width(role, text),
                    &oag_ui_screens::shell::fonts::text_ink(&self.text_atlas, self.pens),
                    self.marquee.elapsed(),
                );
                (list, None, clips)
            }
        };
        // The AI PILOTS page's own live line, off `Session::draw`'s call
        // site. Skipped mid-transition (`self.change.is_some()`), the same
        // guard the marquee above uses and for the same reason: the row
        // list it is positioned against is a zoomed, fading picture during a
        // tween, not the still one `oag_ui_screens::prompt::axis_preview_draw`
        // reads `self.menu`'s scroll and visible-row count off.
        let list: Vec<Draw> = match (axis_preview, self.change.is_none()) {
            (Some(text), true) => list
                .into_iter()
                .chain(std::iter::once(oag_ui_screens::prompt::axis_preview_draw(
                    &self.menu, &self.skin, text,
                )))
                .collect(),
            _ => list,
        };
        // The RECORDS page's own per-class table, off `Session::draw`'s call
        // site - see `records_table`'s own doc. Skipped mid-transition for
        // the same reason `axis_preview` above is: the row list it lines up
        // against is a zoomed, fading picture during a tween.
        let list: Vec<Draw> = if self.change.is_none() {
            list.into_iter()
                .chain(
                    records_table
                        .iter()
                        .enumerate()
                        .flat_map(|(index, (label, value))| {
                            let back = crate::scoreboard::lines_are_banded(&self.menu.page().id)
                                .then(|| {
                                    oag_ui_screens::prompt::record_row_back(
                                        &self.menu, &self.skin, index,
                                    )
                                });
                            back.into_iter()
                                .chain(oag_ui_screens::prompt::record_row_draw(
                                    &self.menu, &self.skin, index, label, value,
                                ))
                        }),
                )
                .collect()
        } else {
            list
        };
        // The footer's own draws, skipped mid-transition too - see `footer.rs`. The reset
        // prompt's rect goes back to the menu for the next pointer tick.
        let reset = if self.change.is_none() && !self.on_pause_page() {
            let measure = oag_ui_screens::shell::fonts::prompt_ink(
                &self.default_atlas,
                self.stats_atlas.as_ref(),
                self.small_atlas.as_ref(),
                self.pens,
            );
            crate::prompts::reset_prompt(
                &self.menu,
                self.nav_legend.as_ref(),
                &crate::prompts::footer_faces(&self.skin),
                bound_keys,
                &measure,
                self.skin.space().size.0,
                &self.frame.mark_rects(),
            )
        } else {
            None
        };
        // The reset prompt is a footer prompt: it and its click rect move with the footer.
        let reset = reset.map(|(mut draws, rect)| {
            self.skin.reach().appended(&mut draws);
            (draws, self.skin.reach().moved(rect))
        });
        self.menu
            .set_reset_rect(reset.as_ref().map(|(_, rect)| *rect));
        let (list, ticker_clip) = if self.change.is_none() {
            let (mut list, clip) = self.footer_overlay(list, ticker_tips);
            list.extend(reset.into_iter().flat_map(|(draws, _)| draws));
            (list, clip)
        } else {
            (list, None)
        };
        // The pause overlay, drawn under the rows and over everything else:
        // first in the list, since the list paints back to front. Ahead of
        // `list` rather than pushed onto it, so it sits under the frame's own
        // marks and the transition tween too, not only under the rows -
        // `list` already carries every layer flattened together by this
        // point and there is no later seam to insert behind just the body.
        // See [`overlay_rect`] for why it is not simply `space.size`.
        let (list, extra_clips) = if frozen_race {
            let scrim = Draw::Fill {
                rect: overlay_rect(self.skin.space(), viewport),
                color: self.frozen_scrim(),
            };
            footer::under_scrim(scrim, list, extra_clips)
        } else {
            (list, extra_clips)
        };
        // The prompt last, so it is over everything: its own scrim is what
        // says the rows behind it are not the thing taking input, and a
        // marquee or a page tween running underneath it is still correct -
        // neither is being driven while a prompt is open, so what shows
        // through is a still picture of where the player will land back.
        // A prompt that covers the screen replaces the list, and no clip of it survives.
        let (list, clip, extra_clips, ticker_clip) = match &self.prompt {
            Some(prompt) if prompt.covers_screen() => (
                self.over_reach(prompt.draw(&self.skin)),
                None,
                Vec::new(),
                None,
            ),
            Some(prompt) => (
                list.into_iter()
                    .chain(self.over_reach(prompt.draw(&self.skin)))
                    .collect(),
                clip,
                extra_clips,
                ticker_clip,
            ),
            None => (list, clip, extra_clips, ticker_clip),
        };
        // The key-capture prompt, last of all - even over a page mid-tween or
        // a pilot-editor prompt, neither of which can be open at the same
        // time as a capture in practice (a capture only opens from the
        // CONTROLS page's own confirm, off the raw `Input` `Session::
        // maybe_begin_binding` reads ahead of `Menu::update`), but there is
        // no invariant enforcing that here, so "last" is the same safe
        // default the pilot-editor prompt above picked for itself.
        // `oag_ui_screens::prompt::message_draw` is the shared drawing code -
        // `--menu-page --menu-prompt binding`'s own headless capture calls
        // the same function, off `crate::capture::menu_page::prompt_draws`,
        // so this and that flag cannot draw two different pictures for the
        // same state.
        let list: Vec<Draw> = match binding_prompt {
            Some(text) => list
                .into_iter()
                .chain(self.over_reach(oag_ui_screens::prompt::message_draw(&self.skin, text)))
                .collect(),
            None => list,
        };
        // See [`footer::resolve_clip`] for the marquee/ticker trade-off.
        let clip = footer::resolve_clip(clip, ticker_clip, frozen_race);
        if !extra_clips.is_empty() {
            self.renderer.set_clips(extra_clips);
        }
        // `LoadOp::Load` over a parked race - `Session::draw` already
        // resolved its scene into `view` this frame, and clearing here would
        // erase it. `Renderer::render`'s own black clear is right the rest
        // of the time, when this stage owns the frame outright.
        let load = if frozen_race {
            wgpu::LoadOp::Load
        } else {
            wgpu::LoadOp::Clear(wgpu::Color::BLACK)
        };
        self.renderer.render_with(
            load,
            &gpu.device,
            &gpu.queue,
            encoder,
            view,
            &list,
            viewport,
            clip,
        );
        Ok(())
    }
}

/// A grid-space rectangle for the pause overlay's [`Draw::Fill`], sized so it
/// covers the whole of `viewport` once `Renderer::render_with` letterboxes
/// it - **not** `space.size` itself.
///
/// Every `Draw` this stage emits is fit into `viewport` through the same
/// `letterbox_in` scale the rows are, but the parked race behind the overlay
/// is not: `Framebuffer::resolve_scene` fills the whole viewport rectangle at
/// whatever aspect the player's ASPECT setting picked, with no notion of this
/// title's own `display_aspect` at all. A fill sized to exactly `space.size`
/// would then be letterboxed *again* on top of an already-correct picture,
/// leaving undimmed bands of live race wherever the two aspects disagree -
/// reachable any time ASPECT is not this title's own shape, `Aspect::Free`
/// included, which asks for whatever the window is and so has no bound on
/// how far the two can drift.
///
/// Dividing by the same scale the row layer is about to be shrunk by is what
/// cancels that shrink **exactly**: `a_mismatched_aspect_still_covers_the_
/// whole_viewport` below re-derives `Renderer`'s own clip-space mapping
/// independently and checks the four edges land at exactly `-1.0`/`1.0`,
/// not merely close.
fn overlay_rect(space: oag_display::space::Space, viewport: (f32, f32, f32, f32)) -> [f32; 4] {
    let (width, height) = space.size;
    let [scale_x, scale_y] =
        letterbox_in((viewport.2 as u32, viewport.3 as u32), space.display_aspect);
    let (full_width, full_height) = (width / scale_x, height / scale_y);
    [
        (width - full_width) * 0.5,
        (height - full_height) * 0.5,
        full_width,
        full_height,
    ]
}

/// The `small` face as the help overlays measure their paragraphs in it, on a title whose
/// renderer holds that face in a glyph slot ([`oag_title::MenuSkin::small_font`]).
fn small_help_face<'a>(
    skin: &oag_ui::menu::Skin,
    atlas: Option<&'a font::Atlas>,
    pens: oag_ui::font::Pens,
) -> Option<oag_ui_screens::campaign::HelpFace<'a>> {
    Some(oag_ui_screens::campaign::HelpFace {
        role: skin.small_font()?,
        atlas: atlas?,
        pens,
    })
}

/// Draws the pickers' crafts into the Fury backdrop's scene ([`crate::render::SceneLayer`]),
/// the layer's own viewport and size, as `crate::flyer::Flyers::scene_layer` draws
/// a campaign card there.
fn craft_layer<'a>(
    picker: &'a mut crate::app::picker_stage::PickerStage,
    partner: Option<&'a mut crate::app::picker_stage::PickerStage>,
    placing: (oag_display::space::Space, f32),
) -> impl FnMut(crate::render::SceneLayer<'_>) + 'a {
    let mut seats: Vec<&'a mut crate::app::picker_stage::PickerStage> =
        std::iter::once(picker).chain(partner).collect();
    move |layer: crate::render::SceneLayer<'_>| {
        let (width, height) = layer.viewport;
        for seat in seats.iter_mut().filter(|seat| seat.craft_in_scene()) {
            seat.draw_preview(
                (layer.device, layer.queue),
                layer.encoder,
                layer.view,
                (0.0, 0.0, width as f32, height as f32),
                layer.size,
                placing,
            );
        }
    }
}

/// Whether the page's row window keeps one line under its rows for a note: AI PILOTS' axis
/// preview, the ONLINE page's lobby line, or a row that says why it is unavailable.
pub(crate) fn reserves_note(menu: &oag_ui::menu::Menu) -> bool {
    pilots::page_reserves_axis_preview(menu.page())
        || menu.page().id == "online"
        || menu.reserves_unavailable_note()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `Renderer`'s own clip-space mapping, reimplemented independently of
    /// `crate::render`'s `ui.wgsl`/`to_clip` rather than calling it, so this
    /// cannot pass by sharing a mistake with the code under test.
    fn to_clip_x(x: f32, screen_width: f32, scale_x: f32) -> f32 {
        (2.0 * (x / screen_width) - 1.0) * scale_x
    }

    fn to_clip_y(y: f32, screen_height: f32, scale_y: f32) -> f32 {
        (1.0 - 2.0 * (y / screen_height)) * scale_y
    }

    /// The bug this pins: a fill sized to exactly `space.size` is correct
    /// only when `viewport`'s own aspect happens to match the title's
    /// `display_aspect`. `overlay_rect` has to keep covering the whole
    /// viewport - both of the parked race's picture and the aspect bars
    /// `Framebuffer::resolve_scene` clears to black around it - at any
    /// aspect a player's ASPECT row (`Free` included) can produce.
    #[test]
    fn a_mismatched_aspect_still_covers_the_whole_viewport() {
        let space = oag_display::space::Space::PSP;
        for viewport in [
            // Matched: `viewport`'s own aspect equals the PSP's own.
            (0.0, 0.0, 480.0, 272.0),
            // Pillarboxed: much taller than the PSP's own 480/272 shape.
            (0.0, 0.0, 480.0, 1000.0),
            // Letterboxed the other way: much wider.
            (0.0, 0.0, 3000.0, 272.0),
            // An extreme `Aspect::Free` window with nothing to bound it.
            (0.0, 0.0, 7680.0, 200.0),
        ] {
            let rect = overlay_rect(space, viewport);
            let [scale_x, scale_y] =
                letterbox_in((viewport.2 as u32, viewport.3 as u32), space.display_aspect);
            let left = to_clip_x(rect[0], space.size.0, scale_x);
            let right = to_clip_x(rect[0] + rect[2], space.size.0, scale_x);
            let top = to_clip_y(rect[1], space.size.1, scale_y);
            let bottom = to_clip_y(rect[1] + rect[3], space.size.1, scale_y);
            assert!(
                (left - -1.0).abs() < 1e-4,
                "{viewport:?}: left edge {left}, wanted -1.0 (rect {rect:?})"
            );
            assert!(
                (right - 1.0).abs() < 1e-4,
                "{viewport:?}: right edge {right}, wanted 1.0 (rect {rect:?})"
            );
            assert!(
                (bottom - -1.0).abs() < 1e-4,
                "{viewport:?}: bottom edge {bottom}, wanted -1.0 (rect {rect:?})"
            );
            assert!(
                (top - 1.0).abs() < 1e-4,
                "{viewport:?}: top edge {top}, wanted 1.0 (rect {rect:?})"
            );
        }
    }
}
