//! The RECONNECTING overlay of a network race whose link is silent or gone, and giving up on it.

use oag_ui::frontend::Draw;

use super::Session;

impl Session {
    /// The seconds the RECONNECTING overlay counts down, while it counts.
    pub(crate) fn reconnect_seconds(&self) -> Option<u32> {
        self.net.as_deref()?.reconnect_seconds_left()
    }

    /// The overlay while `NetPlay` is dialling for its seat, or has heard nothing from its
    /// server for a while; empty otherwise.
    pub(crate) fn reconnect_screen(&self, grid: (f32, f32)) -> Vec<Draw> {
        let Some(net) = self.net.as_deref() else {
            return Vec::new();
        };
        let seconds = net.reconnect_seconds_left();
        if seconds.is_none() && !net.silent() {
            return Vec::new();
        }
        let say = |id: &str, english: &str| {
            self.shell
                .as_ref()
                .and_then(|shell| shell.strings.get(id))
                .unwrap_or(english)
                .to_string()
        };
        let (id, english) = self.leave_wait_words();
        let hint = say(id, english);
        crate::net_play::reconnect::draw(
            grid,
            &say("OAG_NET_RECONNECTING", "RECONNECTING"),
            seconds.map(|seconds| (seconds, hint.as_str())),
        )
    }

    /// The string id and English of the line that leaves a wait: a phone has no BACK, and the line
    /// itself is what is tapped there.
    pub(super) fn leave_wait_words(&self) -> (&'static str, &'static str) {
        if self.by_touch() {
            ("OAG_NET_RECONNECT_HINT_TOUCH", "TAP HERE TO LEAVE THE RACE")
        } else {
            ("OAG_NET_RECONNECT_HINT", "PRESS BACK TO LEAVE THE RACE")
        }
    }

    /// BACK while reconnecting leaves the race at once; whether it did.
    pub(crate) fn give_up_reconnecting(&mut self) -> bool {
        match self.net.as_deref() {
            Some(net) if net.reconnecting() => {
                net.give_up();
                true
            }
            _ => false,
        }
    }
}
