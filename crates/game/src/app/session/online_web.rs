//! Online play has no transport in the browser (`oag_net::wt` is native only): the ONLINE row
//! declines and nothing here runs. The native half is `online.rs`.

use crate::app::overlay::OnlineField;

use super::Session;

/// Never built on the web.
pub(crate) struct Online;

impl Session {
    pub(crate) fn open_online(&mut self) {}

    pub(crate) fn open_online_create(&mut self) {}

    pub(crate) fn open_online_host(&mut self) {}

    pub(crate) fn host_notice_answered(&mut self, _yes: bool) {}

    pub(crate) fn open_online_join(&mut self) {}

    pub(crate) fn open_online_lobby(&mut self) {}

    pub(crate) fn online_page_line(&self) -> Option<String> {
        None
    }

    pub(crate) fn online_creating(&self) -> bool {
        false
    }

    pub(crate) fn online_room_flies(&self) -> Vec<String> {
        Vec::new()
    }

    pub(crate) fn online_picking_ship(&self) -> bool {
        false
    }

    pub(crate) fn open_online_room_from_settings(&mut self) {}

    pub(crate) fn online_ship_picked(&mut self) {}

    pub(crate) fn kick_answered(&mut self, _name: &str, _yes: bool) {}

    pub(crate) fn sync_online(&mut self) {}

    pub(crate) fn poll_online(&mut self) {}

    pub(crate) fn tick_online(&mut self, _pointer: &oag_ui::pointer::Pointer) {}

    pub(crate) fn escape_online(&mut self) {}

    pub(crate) fn online_menus_opened(&mut self, _left: Option<Box<crate::net_play::NetPlay>>) {}

    pub(crate) fn race_is_a_players(&self) -> bool {
        false
    }

    pub(crate) fn online_race_ended(&mut self, _said: &str) -> bool {
        false
    }

    pub(crate) fn online_rematch(&mut self) {}

    pub(crate) fn online_field_entered(&mut self, _field: OnlineField, _text: &str) {}

    pub(crate) fn rejoin_answered(&mut self, _yes: bool) {}
}
