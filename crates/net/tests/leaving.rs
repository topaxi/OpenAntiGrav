//! People who leave, or never arrive, while a lobby race loads.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use oag_net::online::race_proc::{Handle, Runner, Status};
use oag_net::wire::online::{Phase as RoomPhase, RaceJob};

use crate::online::{Lab, settings};

/// A race that comes up only when the test says so.
struct Gated(Arc<AtomicBool>);

struct GatedHandle(Arc<AtomicBool>);

impl Handle for GatedHandle {
    fn poll(&mut self) -> Status {
        if self.0.load(Ordering::Relaxed) {
            Status::Up {
                port: 47_200,
                cert_hash: [6; 32],
            }
        } else {
            Status::Starting
        }
    }
}

impl Runner for Gated {
    fn launch(&mut self, _job: &RaceJob, _slot: u8) -> Result<Box<dyn Handle>, String> {
        Ok(Box::new(GatedHandle(self.0.clone())))
    }
}

/// Ann, Bob and Cy in one room, all ready, ann having pressed START.
fn three_start(lab: &mut Lab) -> [usize; 3] {
    let people = [lab.join("ann"), lab.join("bob"), lab.join("cy")];
    lab.people[people[0]].create(settings());
    lab.until("the room", |lab| lab.people[people[0]].room.is_some());
    let room = lab.people[people[0]].room.as_ref().expect("room").id;
    for who in &people[1..] {
        lab.people[*who].join(room);
    }
    lab.until("the joins", |lab| {
        people.iter().all(|&who| {
            lab.people[who]
                .room
                .as_ref()
                .is_some_and(|r| r.members.len() == 3)
        })
    });
    for (who, team) in people.iter().zip(["Feisar", "Qirex", "Assegai"]) {
        lab.people[*who].ready(team, true, oag_physics::pilot_assist::Level::Off);
    }
    lab.until("all ready", |lab| {
        lab.people[people[0]]
            .room
            .as_ref()
            .is_some_and(|r| r.members.iter().all(|m| m.ready))
    });
    lab.people[people[0]].start();
    lab.until("racing", |lab| {
        lab.phase(people[0]) == Some(RoomPhase::Racing)
    });
    people
}

#[test]
fn a_person_who_left_while_the_race_loaded_is_not_handed_it() {
    let up = Arc::new(AtomicBool::new(false));
    let mut lab = Lab::new(Box::new(Gated(up.clone())));
    let [ann, bob, cy] = three_start(&mut lab);
    lab.people[cy].leave();
    lab.until("cy out", |lab| lab.people[cy].room.is_none());
    up.store(true, Ordering::Relaxed);
    lab.until("the others handed off", |lab| {
        lab.people[ann].has_handoff() && lab.people[bob].has_handoff()
    });
    for _ in 0..100 {
        lab.pump();
    }
    assert!(!lab.people[cy].has_handoff(), "cy left the room");
}
