//! The way back to a seat: where the race is and who this person is in it, kept by a
//! [`super::NetPlay`] so it can dial again after the link closed ([`oag_net::redial`]), and
//! the dialler that does it off the frame.

use oag_net::link::Link;
use oag_net::redial::{Dialed, Dialer};

/// Where a race is and which seat is this person's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rejoin {
    /// The race server, `host:port`.
    pub addr: String,
    /// The server certificate's SHA-256.
    pub cert_hash: [u8; 32],
    /// The lobby room the race came from, `0` when it did not come from one.
    pub room: u32,
    /// The team asked for.
    pub team: String,
    /// The livery folder picked for [`Self::team`], empty for the team's default paint.
    pub livery: String,
    /// The name the seat is under.
    pub name: String,
    /// The seat token the server reseats this person on.
    pub token: String,
    /// The lobby the way to the race goes through, when its host is behind a router and
    /// [`Self::addr`] does not answer a dial of its own.
    #[cfg(not(target_arch = "wasm32"))]
    pub through: Option<oag_net::wt::Through>,
}

/// Connects to a race: through the lobby with the seat's `token`, or at `addr`. Blocks.
///
/// # Errors
///
/// Nobody answered, or the certificate is another than `cert_hash`.
#[cfg(not(target_arch = "wasm32"))]
pub fn dial(
    addr: &str,
    cert_hash: [u8; 32],
    through: Option<&oag_net::wt::Through>,
    token: &str,
) -> anyhow::Result<oag_net::wt::WtLink> {
    match through {
        Some(through) => oag_net::wt::connect_through(through, token, cert_hash),
        None => oag_net::wt::connect(addr, cert_hash),
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Rejoin {
    /// Connects to the race ([`dial`]).
    ///
    /// # Errors
    ///
    /// As [`dial`].
    pub fn dial(&self) -> anyhow::Result<oag_net::wt::WtLink> {
        dial(
            &self.addr,
            self.cert_hash,
            self.through.as_ref(),
            &self.token,
        )
    }
}

/// Connects with [`Rejoin::dial`] on a thread of its own, one attempt at a time.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug)]
pub struct WtDialer {
    rejoin: Rejoin,
    shim: Option<oag_net::link::Conditions>,
    task: Option<oag_thread::Task<anyhow::Result<oag_net::wt::WtLink>>>,
}

#[cfg(not(target_arch = "wasm32"))]
impl WtDialer {
    /// A dialler for `rejoin`'s server, behind `shim` when `--net-shim` asked for one.
    #[must_use]
    pub fn new(rejoin: &Rejoin, shim: Option<oag_net::link::Conditions>) -> Self {
        Self {
            rejoin: rejoin.clone(),
            shim,
            task: None,
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Dialer for WtDialer {
    fn begin(&mut self) {
        let rejoin = self.rejoin.clone();
        self.task = Some(oag_thread::Task::spawn("net-redial", move || rejoin.dial()));
    }

    fn poll(&mut self) -> Dialed {
        let Some(task) = self.task.as_mut() else {
            return Dialed::Pending;
        };
        if !task.is_finished() {
            return Dialed::Pending;
        }
        let done = task.join();
        self.task = None;
        match done {
            Some(Ok(Ok(link))) => Dialed::Link(match self.shim {
                Some(conditions) => Box::new(oag_net::link::Shim::new(link, conditions)),
                None => Box::new(link) as Box<dyn Link>,
            }),
            Some(Ok(Err(e))) => Dialed::Failed(format!("{e:#}")),
            _ => Dialed::Failed("the connection thread stopped".to_string()),
        }
    }
}
