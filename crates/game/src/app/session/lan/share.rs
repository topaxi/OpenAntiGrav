//! A LAN host's mods taken by a joiner that lacks them (`oag_net::mod_share`,
//! `docs/architecture/adr/0118-a-lan-host-sends-its-race-mods.md`): what runs off the frame
//! thread, the question, and what a LAN host offers.
//!
//! Nothing is sent before the player says yes, and what is received serves the join it was
//! asked for: it is held in memory, handed to the one [`Pending`] of that connection and gone
//! with the race joined over it
//! (`docs/architecture/adr/0119-a-network-race-takes-only-the-same-mod-and-keeps-none-it-was-sent.md`).

use std::sync::Arc;
use std::sync::atomic::Ordering;

use log::{info, warn};
use oag_net::discovery::{Browser, Found};
use oag_net::mod_share::{self, Offered, Progress, Shelf};
use oag_net::venue::Venue;
use oag_net::wt::WtLink;
use oag_raceplay::race_mods::mounting::{Mount, has_rules_module};
use oag_replay::RaceMod;
use oag_thread::Task;
use oag_ui_screens::prompt::{Confirm, ConfirmLabels};

use super::{Lan, LanFacts, Step};
use crate::app::overlay::{Prompt, Purpose};
use crate::app::session::Session;
use crate::mods::race_mods::NetMount;
use crate::net_play::Pending;
use oag_net::race_mods::lacking;

/// The most mods the question lists by name. **Chosen.**
const LISTED: usize = 3;

/// A connection to a host, with what it sent and what it still offers.
pub(super) struct Connected {
    link: WtLink,
    /// The host's entries this machine was to be sent.
    wanted: Vec<RaceMod>,
    /// What this connection has been sent, held in memory.
    received: Vec<oag_mod::Mod>,
    /// What the player is to be asked about; empty when there is nothing to take.
    offers: Vec<Offered>,
}

/// What hosting needs of this machine's mods.
pub(super) struct Prepared {
    pub(super) facts: LanFacts,
    /// What the hosted race mounts.
    pub(super) mount: Mount,
    /// Every installed race mod, to pack from.
    pub(super) installed: Vec<oag_mod::Mod>,
}

/// Reads the host's mods. Call off the frame thread.
pub(super) fn prepare(
    title: String,
    platform: String,
    switches: &crate::settings::Mods,
    picks: &crate::settings::mod_settings::ModSettings,
) -> anyhow::Result<Prepared> {
    let mods = crate::mods::Mods::load(switches)?;
    let race = mods.lan_facts(&title, picks);
    let mount = mods.race_mount(&NetMount {
        title: &title,
        listed: &race.mods,
        received: &[],
        modules: Venue::Lan.modules(),
        picks,
    })?;
    let installed = mods.installed_race_mods(&title);
    Ok(Prepared {
        facts: LanFacts {
            held: Default::default(),
            content: race.content(),
            title,
            platform,
            race,
        },
        mount,
        installed,
    })
}

/// What a LAN host of `title` offers a joiner that lacks one of `listed`, packed from
/// `installed`.
pub(super) fn shelf(listed: &[RaceMod], installed: Vec<oag_mod::Mod>) -> Shelf {
    Shelf::new(listed.to_vec(), installed)
}

/// Connects to `addr` and, for the mods of `wanted`, asks what the host would send.
fn connect(
    addr: &str,
    certificate: [u8; 32],
    wanted: Vec<RaceMod>,
    progress: &Progress,
) -> anyhow::Result<Connected> {
    let mut link = oag_net::wt::connect(addr, certificate)?;
    let offers = if wanted.is_empty() {
        Vec::new()
    } else {
        mod_share::ask(&mut link, &wanted, progress)?
    };
    Ok(Connected {
        link,
        wanted,
        received: Vec::new(),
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
        let wanted: Vec<RaceMod> = self.lan_facts.as_ref().map_or_else(Vec::new, |facts| {
            lacking(&host.advert.mods, &facts.race.installed).wanted()
        });
        let addr = host.addr.to_string();
        let certificate = host.advert.hash;
        let progress = Arc::new(Progress::default());
        let shared = Arc::clone(&progress);
        let task = Task::spawn("lan-connect", move || {
            connect(&addr, certificate, wanted, &shared)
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
        // A build without the module host would race without the host's module: refused before
        // the hello, so the host's start never waits on this machine.
        if let Some(line) = self.lan_cannot_run(&connected) {
            return self.back_to_browse(browser, &line);
        }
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
        let (team, livery) = self.lan_craft(&to.advert.title);
        let shared = !to.advert.family.is_empty();
        let pending = Box::new(
            Pending::new(
                Box::new(connected.link),
                &self.lan_name(),
                self.lan_pick(&team, &livery),
                "",
                self.net_bot,
                &to.addr.to_string(),
                None,
            )
            .at(Venue::Lan)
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
        let note = self.family_note(shared);
        if let Some(screen) = self.stack.lan_screen_mut() {
            screen.set_footnote(note);
        }
    }

    /// The line naming the host's mods that carry code a build with no module host cannot run,
    /// `None` in a build that has one.
    fn lan_cannot_run(&self, connected: &Connected) -> Option<String> {
        if crate::mods::build_limits::BuildLimits::of_this_build().extensions {
            return None;
        }
        let offered = connected.offers.iter();
        let names: Vec<String> = offered
            .filter(|offer| offer.package.is_ok_and(|p| p.code))
            .map(|offer| shown(&offer.name))
            .chain(
                connected
                    .received
                    .iter()
                    .filter(|m| has_rules_module(m))
                    .map(|m| shown(&m.manifest.name)),
            )
            .collect();
        let strings = &self.shell.as_ref()?.strings;
        (!names.is_empty()).then(|| crate::lan_list::cannot_run_line(names.into_iter(), strings))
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
        parts.push(self.lan_say("OAG_LAN_MODS_USE", "USED ONLY FOR THIS RACE."));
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
                wanted,
                offers,
                ..
            } = *asked;
            match mod_share::receive(&mut link, &wanted, &offers, &shared) {
                Ok(received) => {
                    info!("lan: received {} mod(s) from the host", received.len());
                    Ok(Connected {
                        link,
                        wanted,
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
