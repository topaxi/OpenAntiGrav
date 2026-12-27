//! The pause pages of a race on a console: the disc's pause screen and the OPTIONS pages its
//! GAME OPTIONS row opens, over the parked race.

use oag_core::buttons::{Button, Input};
use oag_display::display::CameraView;
use oag_raceplay::front::options::{Options, Unwritten};
use oag_title::Title;
use oag_ui::language::StringTable;
use oag_ui::menu::{Action, Menu, MenuEvent, Value};

use crate::naming::Naming;
use oag_ui_screens::player::entry::Field;
use oag_ui_screens::shell::pause::RaceScreens;

/// What one tick's presses asked of the host.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Asked {
    pub restart: bool,
    pub quit: bool,
    pub resume: bool,
    /// A row of the options changed: the sound is mixed again.
    pub changed: bool,
    /// The page of a changed row was left: the options are written.
    pub write: bool,
}

pub struct Pause {
    menu: Menu,
    unwritten: Unwritten,
    screens: Option<RaceScreens>,
}

impl Pause {
    /// `menu` is [`crate::shell::pause_menu`]'s; its rows are put on what `options` holds, after
    /// the view the race is on `now` is taken over where SELECT changed it. `true` where it was,
    /// for the caller to write.
    #[must_use]
    pub fn open(
        mut menu: Menu,
        options: &mut Options,
        view: &mut ViewPick,
        now: CameraView,
        title: &Title,
    ) -> (Self, bool) {
        crate::menu::supply_screen(&mut menu, title);
        let taken = view.taken(now).map(|view| options.graphics.camera_view = view);
        options.seed(&mut menu, title);
        menu.settle();
        let pause = Self {
            menu,
            unwritten: Unwritten::default(),
            screens: None,
        };
        (pause, taken.is_some())
    }

    /// The disc's authored screens of the race held ([`oag_ui_screens::shell::pause`]).
    #[must_use]
    pub fn with_screens(mut self, screens: Option<RaceScreens>) -> Self {
        self.screens = screens;
        self
    }

    /// The page and the disc's screens it is drawn from, for the painter.
    pub fn drawn(&mut self) -> (&mut Menu, Option<&RaceScreens>) {
        (&mut self.menu, self.screens.as_ref())
    }

    #[must_use]
    pub fn menu(&self) -> &Menu {
        &self.menu
    }

    pub fn menu_mut(&mut self) -> &mut Menu {
        &mut self.menu
    }

    /// One tick's presses. `start` is START pressed, which is all the tick then says: it resumes
    /// from the pause page, confirms elsewhere and accepts an open name or tag prompt. A changed
    /// row stands in `options` at once.
    pub fn update(
        &mut self,
        input: &mut Input,
        start: bool,
        naming: &mut Naming,
        options: &mut Options,
        title: &Title,
        strings: &StringTable,
    ) -> Asked {
        let mut asked = Asked::default();
        let mut accept = Input::default();
        accept.begin_frame(Button::Start.bit());
        let input = if start { &mut accept } else { input };
        if naming.is_open() {
            naming.update(input, title, strings);
            return asked;
        }
        for event in self.menu.update(input) {
            match event {
                MenuEvent::Changed {
                    setting,
                    value: Value::Text(value),
                } => {
                    if options.change(&setting, &value) {
                        asked.changed = true;
                        self.unwritten.changed(&self.menu.page().id);
                    }
                }
                MenuEvent::Fired(Action::RestartRace) => asked.restart = true,
                MenuEvent::Fired(Action::QuitRace) => asked.quit = true,
                MenuEvent::Fired(Action::EditPlayerName) => {
                    naming.edit(Field::Name, title, strings);
                }
                MenuEvent::Fired(Action::EditPlayerTag) => {
                    naming.edit(Field::Tag, title, strings);
                }
                MenuEvent::Closed => asked.resume = true,
                _ => {}
            }
        }
        asked.write = self.unwritten.left(&self.menu.page().id);
        asked
    }

    /// Whether a changed row is still unwritten as the pages close; once.
    pub fn take_unwritten(&mut self) -> bool {
        self.unwritten.take()
    }
}

/// The view SELECT left the race on, against the last one seen: only a change of the race's own
/// view is a pick to keep, so that the CAMERA VIEW row of the pause is not written over by the
/// view the parked race still has.
#[derive(Debug, Clone, Copy)]
pub struct ViewPick(CameraView);

impl ViewPick {
    #[must_use]
    pub fn new(started_on: CameraView) -> Self {
        Self(started_on)
    }

    /// The race's view, where it is not the one seen last.
    pub fn taken(&mut self, now: CameraView) -> Option<CameraView> {
        (now != self.0).then(|| {
            self.0 = now;
            now
        })
    }
}
