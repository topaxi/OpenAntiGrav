//! A LAN Tournament between legs: the finished race is left for the lobby screen, and the host
//! player and each joiner say hello again naming their seat
//! (`docs/networking/tournament.md`, "LAN").

use log::{error, warn};
use oag_net::discovery::{Browser, Found};
use oag_net::lan::series::seat_token;
use oag_net::venue::Venue;
use oag_net::wt::WtLink;
use oag_thread::Task;

use super::{Lan, Step, family};
use crate::app::session::Session;
use crate::net_play::Pending;

impl Session {
    pub(in crate::app::session) fn lan_next_leg(&mut self) {
        let Some(net) = self.net.take() else {
            return;
        };
        let (seat, received) = (net.seat(), net.received_mods());
        drop(net);
        // Reopening the menus ends LAN play, so the session's state is held across it.
        let lan = self.lan.take();
        self.leave_finished_race();
        let Some(Lan { step }) = lan else {
            return;
        };
        let waiting = self.lan_say("OAG_LAN_NEXT_RACE", "WAITING FOR THE NEXT RACE");
        match step {
            Step::Lobby { hosted, .. } => {
                // A Tournament is one title's, so the lobby is not a mixed one.
                let shared = false;
                let (team, livery) = self.lan_craft(shared);
                let own = Pending::new(
                    Box::new(hosted.next_leg()),
                    &self.lan_name(),
                    self.lan_pick(&team, &livery),
                    &seat_token(seat),
                    self.net_bot,
                    "this machine",
                    None,
                )
                .at(Venue::Lan);
                self.lan = Some(Lan {
                    step: Step::Lobby {
                        hosted,
                        own: Box::new(own),
                        started: true,
                    },
                });
                if let Some(shell) = self.shell.as_ref() {
                    self.show_lan_screen(family::host_screen(shell.half, shared, &shell.strings));
                }
            }
            Step::Waiting { browser, to, .. } => {
                let addr = to.addr.to_string();
                let certificate = to.advert.hash;
                let task = Task::spawn("lan-next-leg", move || {
                    oag_net::wt::connect(&addr, certificate)
                });
                self.lan = Some(Lan {
                    step: Step::Redialing {
                        browser,
                        task,
                        received,
                        seat,
                        to,
                    },
                });
                self.show_waiting_screen(waiting);
            }
            step => {
                self.lan = Some(Lan { step });
                return;
            }
        }
    }

    pub(super) fn lan_redialled(
        &mut self,
        browser: Browser,
        ended: Option<Result<anyhow::Result<WtLink>, oag_thread::Panicked>>,
        received: Vec<oag_mod::Mod>,
        seat: usize,
        to: Found,
    ) {
        let link = match ended {
            Some(Ok(Ok(link))) => link,
            Some(Ok(Err(e))) => {
                warn!("lan: the host is gone: {e:#}");
                return self.back_to_browse(browser, &format!("{e:#}"));
            }
            _ => {
                error!("lan: the connection thread stopped");
                return self.back_to_browse(browser, "the connection thread stopped");
            }
        };
        let open = family::open_to_family(&to.advert);
        let (team, livery) = self.lan_craft(open);
        let pending = Pending::new(
            Box::new(link),
            &self.lan_name(),
            self.lan_pick(&team, &livery),
            &seat_token(seat),
            self.net_bot,
            &to.addr.to_string(),
            None,
        )
        .at(Venue::Lan)
        .with_received(received);
        self.lan = Some(Lan {
            step: Step::Waiting {
                browser,
                pending: Box::new(pending),
                to,
            },
        });
    }
}
