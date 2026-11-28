//! A full-screen flow over the menus, as an entry of its own on the activity stack
//! (ADR-0104): opening one is a push over the `Stage::Menu` entry, leaving it a pop.
//!
//! A screen owns its own state only. It is drawn and ticked with the menu entry under it, whose
//! renderer, skin, frame, footer and backdrop it shares
//! (`ActivityStack::screen_and_menus_mut`). Screens stack on one another the same way: the
//! window layout screen is pushed over the join screen it follows.

use crate::app::pure_chain_stage::PureChainStage;
use crate::app::window_layout_stage::WindowLayoutStage;

/// One screen over the menus.
pub(crate) enum Screen {
    /// Wipeout Pure's SINGLE PLAYER chain (`crate::app::session::pure_chain`).
    PureChain(PureChainStage),
    /// LOCAL MULTIPLAYER's window layout, after the join screen (`session::window_layout`).
    #[cfg_attr(
        any(target_arch = "wasm32", target_os = "android", target_os = "ios"),
        allow(dead_code)
    )]
    WindowLayout(WindowLayoutStage),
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
            Self::PureChain(_) => "pure-chain",
            Self::WindowLayout(_) => "window-layout",
            Self::SeatAssign(_) => "seat-assign",
        }
    }

    /// One of LOCAL MULTIPLAYER's own steps before the RACE page: join, window layout, seats.
    pub(crate) fn is_multiplayer_step(&self) -> bool {
        matches!(self, Self::WindowLayout(_) | Self::SeatAssign(_))
    }
}
