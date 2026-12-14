//! A full-screen flow over the menus, as an entry of its own on the activity stack
//! (ADR-0104): opening one is a push over the `Stage::Menu` entry, leaving it a pop.
//!
//! A screen owns its own state only. It is drawn and ticked with the menu entry under it, whose
//! renderer, skin, frame, footer and backdrop it shares
//! (`ActivityStack::screen_and_menus_mut`). Screens stack on one another the same way: the
//! window layout screen is pushed over the join screen it follows.

use crate::app::campaign_stage::CampaignStage;
use crate::app::join_stage::JoinStage;
use crate::app::picker_stage::PickerStage;
use crate::app::pure_chain_stage::{PureChainStage, PureRevealStage};

/// A selection screen and, on a source whose split-screen Ship Select is one page for both
/// players (`Team SelectionSplit`, Pulse's PS2 pressing), the second seat's half drawn and ticked
/// beside it. `partner` is `None` on every other screen, where the seats take Ship Select in turn.
pub(crate) struct Pickers {
    pub(crate) picker: PickerStage,
    pub(crate) partner: Option<Box<PickerStage>>,
}

/// One screen over the menus.
#[expect(
    clippy::large_enum_variant,
    reason = "held boxed on the stack (`Stage::Screen`), one at a time per entry"
)]
pub(crate) enum Screen {
    /// The Race Campaign's own screens (`session::campaign`): Campaign, Grid and Cell
    /// Selection, and the campaign editor over them. A prompt over it takes the input first.
    Campaign(CampaignStage),
    /// The race box's Track and Ship Select (`session::picker`).
    Picker(Pickers),
    /// Wipeout Pure's SINGLE PLAYER chain (`crate::app::session::pure_chain`).
    PureChain(PureChainStage),
    /// Wipeout Pure's `Show Unlocks` reveal, on the way out of a race
    /// (`crate::app::session::pure_reveal`).
    PureReveal(PureRevealStage),
    /// LAN's lobby or host list, or an online room or room list (`session::lan`,
    /// `session::online`): the join screen in its other shapes. A prompt over it (the typed
    /// address keyboard) takes the input first. The browser's LAN and online have screens of
    /// their own (`session::lan_web`, `session::online_web`).
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    Lan(oag_ui_screens::join::Join),
    /// LOCAL MULTIPLAYER's join screen (`session::join`).
    Join(JoinStage),
    /// LOCAL MULTIPLAYER's window layout, after the join screen (`session::window_layout`).
    #[cfg_attr(
        any(target_arch = "wasm32", target_os = "android", target_os = "ios"),
        allow(dead_code)
    )]
    WindowLayout(oag_ui_screens::window_layout::Picker),
    /// LOCAL MULTIPLAYER's seat assignment, after the window layout (`session::seat_assign`).
    #[cfg_attr(
        any(target_arch = "wasm32", target_os = "android", target_os = "ios"),
        allow(dead_code)
    )]
    SeatAssign(oag_ui_screens::seat_assign::SeatAssign),
}

impl Screen {
    /// The name `--drive` and the dev log give the screen.
    pub(crate) fn name(&self) -> &'static str {
        match self {
            Self::Campaign(_) => "campaign",
            Self::Picker(_) => "picker",
            Self::PureChain(_) => "pure-chain",
            Self::PureReveal(_) => "pure-reveal",
            Self::Join(_) | Self::Lan(_) => "join",
            Self::WindowLayout(_) => "window-layout",
            Self::SeatAssign(_) => "seat-assign",
        }
    }

    /// The menus' modal prompt, when one is open over this screen, takes its input and its BACK
    /// first: the campaign editor's keyboards.
    pub(crate) fn yields_to_prompt(&self) -> bool {
        matches!(self, Self::Campaign(_) | Self::Lan(_))
    }

    /// One of LOCAL MULTIPLAYER's own steps before the RACE page: join, window layout, seats.
    pub(crate) fn is_multiplayer_step(&self) -> bool {
        matches!(
            self,
            Self::Join(_) | Self::WindowLayout(_) | Self::SeatAssign(_)
        )
    }
}
