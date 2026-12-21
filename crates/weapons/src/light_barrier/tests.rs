use super::*;
use crate::test_craft::Ship;

const RADIUS: f32 = 5.0;
const DT: f32 = 1.0 / 60.0;

fn craft_at(position: Vec3) -> Ship {
    let mut ship = Ship {
        active: true,
        ..Ship::default()
    };
    ship.physics.body.position = position;
    ship
}

fn field() -> [Ship; 3] {
    [
        craft_at(Vec3::new(0.0, 0.0, 0.0)),
        craft_at(Vec3::new(100.0, 0.0, 0.0)),
        craft_at(Vec3::new(200.0, 0.0, 0.0)),
    ]
}

fn drop(pool: &mut Pool, owner: u8, at: Vec3, cap: u32) -> bool {
    pool.drop_at(owner, at, Vec3::Z, Vec3::Y, cap)
}

#[test]
fn a_craft_inside_the_sphere_consumes_the_barrier_and_only_one_craft_does() {
    let mut pool = Pool::default();
    let mut ships = field();
    ships[2].physics.body.position = Vec3::new(101.0, 0.0, 0.0);
    drop(&mut pool, 0, Vec3::new(100.0, 0.0, 3.0), 2);
    let hits = pool.test_hits(&ships, RADIUS);
    assert_eq!(
        hits[0],
        Some(Hit {
            victim: 1,
            owner: 0
        }),
        "slot order: 1 before 2"
    );
    assert!(pool.barriers[0].consumed);
    assert_eq!(
        pool.test_hits(&ships, RADIUS)[0],
        None,
        "consumed: no second hit"
    );
}

#[test]
fn a_craft_outside_the_radius_misses() {
    let mut pool = Pool::default();
    let ships = field();
    drop(&mut pool, 0, Vec3::new(100.0, 0.0, 5.0), 2);
    assert_eq!(
        pool.test_hits(&ships, RADIUS)[0],
        None,
        "exactly the radius is outside"
    );
}

#[test]
fn the_owner_is_immune_for_half_a_second_then_hits_its_own() {
    let mut pool = Pool::default();
    let ships = field();
    drop(&mut pool, 0, Vec3::ZERO, 2);
    for _ in 0..29 {
        assert_eq!(pool.test_hits(&ships, RADIUS)[0], None);
        pool.update(DT);
    }
    pool.update(DT);
    assert_eq!(
        pool.test_hits(&ships, RADIUS)[0],
        Some(Hit {
            victim: 0,
            owner: 0
        })
    );
}

#[test]
fn a_shield_passes_and_the_barrier_stands() {
    let mut pool = Pool::default();
    let mut ships = field();
    ships[1].physics.shield_pickup_timer = 3.0;
    drop(&mut pool, 0, Vec3::new(100.0, 0.0, 0.0), 2);
    assert_eq!(pool.test_hits(&ships, RADIUS)[0], None);
    assert!(!pool.barriers[0].consumed);
}

#[test]
fn a_drop_past_the_cap_retires_the_owners_oldest() {
    let mut pool = Pool::default();
    drop(&mut pool, 3, Vec3::new(0.0, 0.0, 10.0), 2);
    pool.update(DT);
    drop(&mut pool, 3, Vec3::new(0.0, 0.0, 20.0), 2);
    drop(&mut pool, 4, Vec3::new(0.0, 0.0, 30.0), 2);
    drop(&mut pool, 3, Vec3::new(0.0, 0.0, 40.0), 2);
    assert_eq!(pool.count, 4);
    assert!(pool.barriers[0].consumed, "the oldest of owner 3");
    assert!(!pool.barriers[1].consumed);
    assert!(!pool.barriers[2].consumed);
}

#[test]
fn the_pool_refuses_a_seventeenth_and_frees_a_consumed_entry_after_its_blast() {
    let mut pool = Pool::default();
    for i in 0..16 {
        assert!(drop(
            &mut pool,
            i as u8 % 8,
            Vec3::new(0.0, 0.0, i as f32 * 20.0),
            16
        ));
    }
    assert!(!drop(&mut pool, 0, Vec3::ZERO, 16));
    pool.barriers[5].consumed = true;
    let blast_ticks = (BLAST_SECONDS / DT).ceil() as usize;
    for _ in 0..blast_ticks + 1 {
        pool.update(DT);
    }
    assert_eq!(pool.count, 15, "swap-removed");
    assert!(pool.live().iter().all(|b| !b.consumed));
    assert!(drop(&mut pool, 0, Vec3::ZERO, 16));
}

#[test]
fn an_unhit_barrier_never_expires() {
    let mut pool = Pool::default();
    drop(&mut pool, 0, Vec3::new(0.0, 0.0, 500.0), 2);
    for _ in 0..(600 * 60) {
        pool.update(DT);
    }
    assert_eq!(pool.count, 1);
}

#[test]
fn a_fresh_barrier_stands_behind_its_craft_and_follows_it_for_half_a_second() {
    let mut pool = Pool::default();
    let mut ships = field();
    let forward = ships[0].physics.body.forward();
    assert!(pool.drop_behind(0, &ships[0], 4));
    let at = |pool: &Pool| pool.live()[0].position;
    assert!((at(&pool) - (ships[0].physics.body.position - forward * DROP_BEHIND)).length() < 1e-4);
    // Still young: it follows.
    ships[0].physics.body.position += forward * 3.0;
    pool.update(0.25);
    pool.follow(&ships);
    let behind = ships[0].physics.body.position - forward * DROP_BEHIND;
    assert!(
        (at(&pool) - behind).length() < 1e-4,
        "{:?} != {behind:?}",
        at(&pool)
    );
    // Past half a second: it stands.
    pool.update(0.25);
    ships[0].physics.body.position += forward * 50.0;
    pool.follow(&ships);
    assert!(
        (at(&pool) - behind).length() < 1e-4,
        "a barrier of 0.5 s stands"
    );
}
