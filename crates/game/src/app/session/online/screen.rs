//! The open online screen: pad, keys and pointer, and what each answer does.

use super::*;

impl Session {
    /// One tick of the open online screen: the pad and keys move and confirm, the pointer
    /// answers the same.
    pub(crate) fn tick_online(&mut self, pointer: &oag_ui::pointer::Pointer) {
        let presses: u32 = self
            .controls
            .device_presses()
            .iter()
            .fold(0, |all, press| all | press.buttons);
        let back = self.roles().back;
        let Some((StackScreen::Lan(screen), stage)) = self.stack.screen_and_menus_mut() else {
            return;
        };
        let skin = &stage.skin;
        let mut events: Vec<Event> = Vec::new();
        if presses & Button::Down.bit() != 0 {
            screen.step(1);
        }
        if presses & Button::Up.bit() != 0 {
            screen.step(-1);
        }
        if presses & Button::Cross.bit() != 0 {
            events.extend(screen.confirm());
        }
        if presses & Button::Left.bit() != 0 {
            events.extend(screen.adjust(-1));
        }
        if presses & Button::Right.bit() != 0 {
            events.extend(screen.adjust(1));
        }
        if presses & Button::Start.bit() != 0 {
            if screen.is_list() {
                events.extend(screen.confirm());
            } else if screen.can_start() {
                events.push(Event::Start);
            }
        }
        if presses & back.bit() != 0 {
            events.push(Event::Back);
        }
        events.extend(screen.pointer(pointer, skin));
        for event in events {
            if !self.stack.lan_screen().is_some() {
                break;
            }
            self.handle_online(event);
        }
    }

    /// Escape on the open online screen is BACK.
    pub(crate) fn escape_online(&mut self) {
        self.handle_online(Event::Back);
    }

    pub(super) fn handle_online(&mut self, event: Event) {
        match event {
            Event::Moved => {}
            Event::Action(row) => {
                self.play_navs(Some(Nav::Accept));
                self.online_chose(Some(row));
            }
            Event::Back => self.online_back(),
            Event::Start => {
                if let Some(online) = &mut self.online
                    && matches!(online.step, Step::Room)
                    && let Some(lobby) = &mut online.lobby
                {
                    lobby.start();
                    self.play_navs(Some(Nav::Accept));
                }
            }
            Event::Settings => {
                if matches!(
                    &self.online,
                    Some(Online {
                        step: Step::Room,
                        ..
                    })
                ) {
                    self.open_online_edit();
                    self.play_navs(Some(Nav::Accept));
                }
            }
            Event::Setting(setting, by) => {
                if matches!(
                    &self.online,
                    Some(Online {
                        step: Step::Room,
                        ..
                    })
                ) {
                    self.online_step_setting(setting, by);
                    self.play_navs(Some(Nav::Accept));
                }
            }
            Event::MaxPlayers(by) => {
                if matches!(
                    &self.online,
                    Some(Online {
                        step: Step::Room,
                        ..
                    })
                ) {
                    self.online_step_max_players(by);
                    self.play_navs(Some(Nav::Accept));
                }
            }
            // The empty row of the list makes a room of one's own.
            Event::Join => {
                if matches!(
                    &self.online,
                    Some(Online {
                        step: Step::List,
                        ..
                    })
                ) {
                    self.online_list_to_create();
                }
            }
            Event::Leave(chosen) => {
                if matches!(
                    &self.online,
                    Some(Online {
                        step: Step::List,
                        ..
                    })
                ) {
                    self.online_join_room(chosen);
                } else if matches!(
                    &self.online,
                    Some(Online {
                        step: Step::Room,
                        ..
                    })
                ) {
                    self.online_kick(chosen);
                }
            }
        }
    }

    pub(super) fn online_back(&mut self) {
        let Some(online) = &mut self.online else {
            return;
        };
        match online.step {
            Step::Choosing(_) => {
                self.play_navs(Some(Nav::Decline));
                self.online_chose(None);
                return;
            }
            Step::Room => {
                if let Some(lobby) = &mut online.lobby {
                    lobby.leave();
                }
                // The hosting port closes with the room.
                online.hosting = None;
                online.step = Step::Hub;
                self.close_lan_screen();
            }
            Step::List => {
                online.step = Step::Hub;
                self.close_lan_screen();
            }
            Step::Notice => {
                if online
                    .lobby
                    .as_mut()
                    .is_some_and(|lobby| lobby.poll().is_ok())
                {
                    online.step = Step::Hub;
                    self.close_lan_screen();
                } else {
                    self.end_online();
                }
            }
            Step::Probing(_)
            | Step::Connecting(_)
            | Step::Hello
            | Step::Dialing(..)
            | Step::Waiting(_) => {
                self.end_online();
            }
            _ => {}
        }
        self.play_navs(Some(Nav::Decline));
    }
}
