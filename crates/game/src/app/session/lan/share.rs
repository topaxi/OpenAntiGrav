//! A LAN host's mods taken by a joiner that lacks them (`oag_net::mod_share`,
//! `docs/architecture/adr/0118-a-lan-host-sends-its-race-mods.md`): what runs off the frame
//! thread, the question, and what a LAN host offers.
//!
//! Nothing is sent before the player says yes, and what is received serves the join it was
//! asked for: it is kept in a cache no mod search reads, and handed to the one
//! [`Pending`] of that connection.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use log::{info, warn};
use oag_net::discovery::{Browser, Found};
use oag_net::mod_share::{self, Offered, Progress, Shelf};
use oag_net::wt::WtLink;
use oag_replay::{ContentHash, RaceMod};
use oag_thread::Task;
use oag_ui_screens::prompt::{Confirm, ConfirmLabels};

use super::{Lan, Step, player_name};
use crate::app::overlay::{Prompt, Purpose};
use crate::app::session::Session;
use crate::mods::race_mods::received_cache;
use crate::net_play::Pending;

/// The most mods the question lists by name. **Chosen.**
const LISTED: usize = 3;

/// A connection to a host, with what it sent and what it still offers.
pub(super) struct Connected {
    link: WtLink,
    /// The host's mods this machine holds, from before or from this connection.
    received: Vec<oag_mod::Mod>,
    /// What the player is to be asked about; empty when there is nothing to take.
    offers: Vec<Offered>,
}

/// What a LAN host of `title` offers a joiner that lacks one of `listed`.
pub(super) fn shelf(switches: &crate::settings::Mods, title: &str, listed: &[RaceMod]) -> Shelf {
    let installed = crate::mods::Mods::load(switches)
        .map(|mods| mods.installed_race_mods(title))
        .unwrap_or_default();
    Shelf::new(listed.to_vec(), installed)
}

/// Connects to `addr` and, for the mods of `lacking` this machine has not been sent before,
/// asks what the host would send.
fn connect(
    addr: &str,
    certificate: [u8; 32],
    lacking: &[ContentHash],
    progress: &Progress,
) -> anyhow::Result<Connected> {
    let cache = received_cache();
    let mut received = Vec::new();
    let mut wanted = Vec::new();
    for &hash in lacking {
        match cache.lookup(hash) {
            Some(module) => received.push(module),
            None => wanted.push(hash),
        }
    }
    let mut link = oag_net::wt::connect(addr, certificate)?;
    let offers = if wanted.is_empty() {
        Vec::new()
    } else {
        mod_share::ask(&mut link, &wanted, progress)?
    };
    Ok(Connected {
        link,
        received,
        offers,
    })
}

/// A size as the question says it.
fn size(bytes: u64) -> String {
    if bytes >= 1 << 20 {
        #[expect(clippy::cast_precision_loss, reason = "a size for a player to read")]
        let megabytes = bytes as f64 / f64::from(1 << 20);
        format!("{megabytes:.1} MB")
    } else {
        format!("{} KB", bytes.div_ceil(1024).max(1))
    }
}

/// A host's string as the question shows it.
fn shown(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .take(48)
        .collect::<String>()
        .to_uppercase()
}

impl Session {
    /// Connects to `host` off the frame thread, asking for what this machine lacks of it.
    pub(super) fn connect_lan_host(&mut self, browser: Browser, host: Found) {
        let lacking: Vec<ContentHash> = self.lan_facts.as_ref().map_or_else(Vec::new, |facts| {
            oag_replay::missing(&host.advert.mods, &facts.race.installed)
                .iter()
                .map(|m| m.hash)
                .collect()
        });
        let addr = host.addr.to_string();
        let certificate = host.advert.hash;
        let progress = Arc::new(Progress::default());
        let shared = Arc::clone(&progress);
        let task = Task::spawn("lan-connect", move || {
            connect(&addr, certificate, &lacking, &shared)
        });
        self.lan = Some(Lan {
            step: Step::Connecting {
                browser,
                task,
                progress,
                to: host,
            },
        });
        self.show_waiting_screen(self.lan_say("OAG_LAN_CONNECTING", "CONNECTING..."));
        self.play_navs(Some(oag_ui::menu::nav::Nav::Accept));
    }

    /// A connect or a transfer has ended: asks about what is offered, or says hello.
    pub(super) fn lan_connected(
        &mut self,
        browser: Browser,
        ended: Option<Result<anyhow::Result<Connected>, oag_thread::Panicked>>,
        to: Found,
    ) {
        let connected = match ended {
            Some(Ok(Ok(connected))) => connected,
            Some(Ok(Err(e))) => return self.back_to_browse(browser, &format!("{e:#}")),
            _ => return self.back_to_browse(browser, "the connection thread stopped"),
        };
        if let Some(refused) = self.lan_refusal(&connected.offers) {
            return self.back_to_browse(browser, &refused);
        }
        if !connected.offers.is_empty() {
            self.ask_about_mods(&connected.offers);
            self.lan = Some(Lan {
                step: Step::Asking {
                    browser,
                    asked: Box::new(connected),
                    to,
                },
            });
            return;
        }
        // What has been sent is now at hand, for the list and the next join.
        if let Some(facts) = &mut self.lan_facts {
            for module in &connected.received {
                let hash = oag_raceplay::race_mods::mounting::content_hash(module);
                if !facts.received.contains(&hash) {
                    facts.received.push(hash);
                    facts.at_hand.push(hash);
                }
            }
        }
        let pending = Box::new(
            Pending::new(
                Box::new(connected.link),
                &player_name(),
                &self.lan_team,
                "",
                self.net_bot,
                &to.addr.to_string(),
                None,
            )
            .with_received(connected.received),
        );
        self.lan = Some(Lan {
            step: Step::Waiting {
                browser,
                pending,
                to,
            },
        });
        self.show_waiting_screen(self.lan_say(
            "OAG_LAN_WAIT_HINT",
            "WAITING FOR THE HOST TO START THE RACE",
        ));
    }

    /// The line saying which mods the host will not send and why, `None` when it sends all.
    fn lan_refusal(&self, offers: &[Offered]) -> Option<String> {
        use oag_mod::share::NotShareable;
        let names: Vec<String> = offers
            .iter()
            .filter_map(|offer| {
                let why = match offer.package.err()? {
                    NotShareable::Licence => {
                        self.lan_say("OAG_LAN_MODS_NO_LICENCE", "NO LICENCE TO SHARE IT")
                    }
                    NotShareable::TooLarge => self.lan_say("OAG_LAN_MODS_TOO_LARGE", "TOO LARGE"),
                    NotShareable::TexturePack
                    | NotShareable::BuiltIn
                    | NotShareable::Unreadable => {
                        self.lan_say("OAG_LAN_MODS_UNSENDABLE", "IT CANNOT BE SENT")
                    }
                };
                Some(format!("{} ({why})", shown(&offer.name)))
            })
            .collect();
        (!names.is_empty()).then(|| {
            format!(
                "{} {}",
                self.lan_say("OAG_LAN_MODS_CANNOT", "THE HOST CANNOT SEND:"),
                names.join(", ")
            )
        })
    }

    /// The question: each mod, the size of all of them, whether they hold code. Opens on NO.
    fn ask_about_mods(&mut self, offers: &[Offered]) {
        let by = self.lan_say("OAG_LAN_MODS_BY", "BY");
        let mut parts: Vec<String> = offers
            .iter()
            .take(LISTED)
            .map(|offer| {
                format!(
                    "{} {} {by} {}.",
                    shown(&offer.name),
                    shown(&offer.version),
                    shown(&offer.authors.join(", "))
                )
            })
            .collect();
        if offers.len() > LISTED {
            parts.push(format!(
                "{} {}.",
                offers.len() - LISTED,
                self.lan_say("OAG_LAN_MODS_MORE", "MORE")
            ));
        }
        let total = offers
            .iter()
            .filter_map(|o| o.package.ok())
            .map(|p| p.size)
            .sum();
        parts.push(format!(
            "{} {}.",
            self.lan_say("OAG_LAN_MODS_SIZE", "SIZE:"),
            size(total)
        ));
        if offers.iter().any(|o| o.package.is_ok_and(|p| p.code)) {
            parts.push(self.lan_say("OAG_LAN_MODS_CODE", "THIS INCLUDES CODE."));
        }
        parts.push(self.lan_say("OAG_LAN_MODS_USE", "USED ONLY IN THIS HOST'S RACES."));
        let mut confirm = Confirm::new(ConfirmLabels {
            title: self.lan_say("OAG_LAN_MODS_TITLE", "GET THE HOST'S MODS?"),
            message: parts.join(" "),
            yes: self.lan_say("OAG_LAN_MODS_YES", "YES"),
            no: self.lan_say("OAG_LAN_MODS_NO", "NO"),
        });
        confirm.set_roles(self.roles());
        if let Some(stage) = self.stack.menus_mut() {
            stage.prompt = Some(Prompt::asking(Purpose::LanMods, confirm));
        }
    }

    /// Takes the question down when LAN play ends under it.
    pub(super) fn close_lan_prompt(&mut self) {
        if let Some(stage) = self.stack.menus_mut()
            && stage
                .prompt
                .as_ref()
                .is_some_and(|p| p.purpose == Purpose::LanMods)
        {
            stage.prompt = None;
        }
    }

    /// The question was answered. No closes the connection and leaves the player in the
    /// list, nothing having been sent.
    pub(crate) fn lan_mods_answered(&mut self, yes: bool) {
        let Some(Lan { step }) = self.lan.take() else {
            return;
        };
        let Step::Asking { browser, asked, to } = step else {
            self.lan = Some(Lan { step });
            return;
        };
        if !yes {
            info!("lan: the host's mods were declined");
            drop(asked);
            self.lan = Some(Lan {
                step: Step::Browse {
                    browser,
                    found: Vec::new(),
                },
            });
            self.show_browse_screen(None);
            return;
        }
        let progress = Arc::new(Progress::default());
        let shared = Arc::clone(&progress);
        let task = Task::spawn("lan-mods", move || {
            let Connected {
                mut link,
                mut received,
                offers,
            } = *asked;
            match mod_share::receive(&mut link, &offers, &received_cache(), &shared) {
                Ok(mods) => {
                    info!("lan: received {} mod(s) from the host", mods.len());
                    received.extend(mods);
                    Ok(Connected {
                        link,
                        received,
                        offers: Vec::new(),
                    })
                }
                Err(e) => {
                    warn!("lan: the host's mods were not taken: {e}");
                    Err(e.into())
                }
            }
        });
        self.lan = Some(Lan {
            step: Step::Receiving {
                browser,
                task,
                progress,
                to,
            },
        });
        self.show_waiting_screen(self.lan_say("OAG_LAN_MODS_GET", "RECEIVING MODS"));
    }

    /// Stops a transfer under way, for BACK.
    pub(super) fn cancel_lan_transfer(&self) {
        if let Some(Lan {
            step: Step::Connecting { progress, .. } | Step::Receiving { progress, .. },
        }) = &self.lan
        {
            progress.cancel.store(true, Ordering::Relaxed);
        }
    }
}
