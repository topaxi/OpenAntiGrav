//! The front end's individual screens, built on [`oag_ui`]'s vocabulary:
//! the campaign map and its flyer, the end-of-race screens, the garage and
//! track pickers, the name-entry and confirm prompts, the ticker marquee, the
//! track panel and the LICENCES screen. [`shell`] reads what the menus draw with
//! off the disc, for the desktop and for a port.
//!
//! `oag-ui` holds the lower core a screen is made of (the `Frontend` draw
//! list, `menu`, `screen`, `language`, `pointer`, `font`); nothing in it
//! reaches up into this crate. Like `oag-ui` this crate draws nothing itself
//! and is classified in `NOT_TITLE_PACKAGES` in
//! `scripts/check-dependency-rules.py`: no gameplay crate may depend on it.

pub mod campaign;
pub mod endrace;
pub mod join;
pub mod licences;
pub mod list_window;
pub mod loading;
pub mod marquee;
pub mod news;
pub mod options_hub;
pub mod pause;
pub mod picker;
pub mod player;
pub mod prompt;
pub mod pure_chain;
pub mod records;
pub mod save_picture;
pub mod seat_assign;
pub mod shell;
pub mod tag_entry;
mod touch_back;
pub mod track_panel;
pub mod window_layout;
