//! What the run of a network race keeps of the race the server chose.

use oag_raceplay::Options;

/// Writes the race `raced`, flown from `seat`, into the options its run keeps, for whoever asks
/// what is being raced: the circuit, the mode, the class and this seat's own craft. The server's
/// seed and grid stay out, so they cannot leak into another race.
pub(super) fn keep(run: &mut Options, raced: &Options, seat: usize) {
    run.track.clone_from(&raced.track);
    run.mode = raced.mode;
    run.class.clone_from(&raced.class);
    let own = seat
        .checked_sub(1)
        .and_then(|other| raced.seat_picks.get(other));
    let (team, livery) = match own {
        Some(pick) => (Some(pick.team.clone()), pick.livery.clone()),
        None => (raced.team.clone(), raced.livery.clone()),
    };
    run.team = team;
    run.livery = livery;
    // Its craft goes by the whole team name, so the RACE page's variant and skin are no part of it.
    run.hull_variant = None;
    run.skin = None;
}

#[cfg(test)]
mod tests {
    use super::*;
    use oag_net::wire::RaceParams;

    /// A joiner whose own RACE page is on another mode, class and craft, on HD and on 2048.
    #[test]
    fn a_joiners_run_says_the_race_that_was_raced() {
        for (title, own, host, picked) in [
            ("wipeout-hd", "Feisar", "Qirex", "Assegai_c1"),
            ("wipeout-2048", "Feisar2048", "Qirex2048", "Pir-hana2048"),
        ] {
            let title = oag_source::title::by_slug(title).expect("known");
            let params = RaceParams {
                title: title.name.into(),
                track: "the_host_s".into(),
                team: host.into(),
                teams: vec![host.into(), picked.into()],
                liveries: vec![String::new(), "livery2".into()],
                class: "RAPIER".into(),
                mode: "eliminator".into(),
                difficulty: "elite".into(),
                scheme: "veteran".into(),
                seed: 7,
                people: 2,
                ..RaceParams::default()
            };
            let raced = oag_net::race::options(&params, "a source").expect("a race");
            for (seat, team, livery) in [(0, host, None), (1, picked, Some("livery2"))] {
                let mut run = Options {
                    mode: oag_race::Mode::TimeTrial,
                    class: "VENOM".into(),
                    team: Some(own.into()),
                    hull_variant: Some("_c1".into()),
                    skin: Some("a skin".into()),
                    seed: None,
                    ..Options::default()
                };
                keep(&mut run, &raced, seat);
                assert_eq!(run.track.as_deref(), Some("the_host_s"));
                assert_eq!(run.mode, oag_race::Mode::Eliminator, "{}", title.name);
                assert_eq!(run.class, "RAPIER");
                assert_eq!(run.team.as_deref(), Some(team), "seat {seat}");
                assert_eq!(run.livery.as_deref(), livery, "seat {seat}");
                assert_eq!((run.hull_variant, run.skin), (None, None));
                assert_eq!(run.seed, None, "the server's seed stays out");
            }
        }
    }
}
