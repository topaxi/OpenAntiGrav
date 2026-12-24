use super::*;
use crate::client::{Client, Phase as ClientPhase};
use crate::link::{Conditions, Loopback, Shim};
use crate::wire::RaceParams;

/// A race of one whose server's messages take `one_way` to arrive, ended and then left by its
/// host as soon as [`linger`] lets it: what became of the client, and how long the host stayed.
fn ended_over(one_way: Duration, reads: bool) -> (ClientPhase, Duration) {
    let params = RaceParams {
        mode: "single_race".into(),
        difficulty: "elite".into(),
        scheme: "veteran".into(),
        people: 1,
        ..RaceParams::default()
    };
    let mut race = Box::new(oag_raceplay::Race::start(
        oag_raceplay::SimSetup::headless(oag_race::Mode::SingleRace, 7),
        oag_raceplay::ViewSetup::headless(),
        oag_raceplay::extensions::Prepared::default(),
    ));
    crate::race::prepare(&mut race, &params).expect("prepares");
    let mut host = Host::new(race, params);
    let (server_end, client_end) = Loopback::pair();
    let slow = Conditions {
        one_way,
        ..Conditions::default()
    };
    host.join(Box::new(Shim::new(server_end, slow)));
    let client = std::thread::spawn(move || {
        let mut client = Client::connect(Box::new(client_end), "ann");
        let began = Instant::now();
        while reads
            && !matches!(client.phase(), ClientPhase::Over(_))
            && began.elapsed() < Duration::from_secs(6)
        {
            client.poll();
            std::thread::sleep(Duration::from_millis(5));
        }
        client.phase().clone()
    });
    while host.seat_names() == [None] {
        host.poll();
        std::thread::sleep(Duration::from_millis(5));
    }
    host.end("over");
    let ended = Instant::now();
    linger(&mut host);
    let stayed = ended.elapsed();
    drop(host);
    (client.join().expect("the client ran"), stayed)
}

/// The last words of a race take longer to arrive than a host stays for anyway: it stays until
/// it is told they did.
#[test]
fn a_host_stays_until_a_late_end_is_heard() {
    let (phase, stayed) = ended_over(Duration::from_millis(1_300), true);
    assert_eq!(phase, ClientPhase::Over("over".into()));
    assert!(stayed < LINGER_FOR_THE_LATE, "told, it stayed {stayed:?}");
}

/// Somebody who never answers holds a host up for so long and no longer: a lobby would stop a
/// race process that says nothing for `QUIET_TIMEOUT`.
#[test]
fn a_host_does_not_wait_for_ever_for_an_end_to_be_heard() {
    let (_, stayed) = ended_over(Duration::ZERO, false);
    assert!(stayed >= LINGER_FOR_THE_LATE);
    assert!(
        stayed < crate::online::race_proc::QUIET_TIMEOUT,
        "it stayed {stayed:?}"
    );
}
