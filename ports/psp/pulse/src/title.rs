//! The shapes `build.rs` fills with Pulse's values.

#[derive(Clone, Copy)]
pub struct Value<T> {
    pub value: T,
}

pub mod look_back {
    use super::Value;

    #[derive(Clone, Copy)]
    pub struct LookBackRig {
        pub rise: Value<f32>,
        pub speed_widen: Value<bool>,
        pub hides_hull_fx: Value<bool>,
        pub hides_absorb: Value<bool>,
    }
}

#[derive(Clone, Copy)]
pub struct Settle {
    pub after_secs: f32,
    pub speed_squared: f32,
}

#[derive(Clone, Copy)]
pub struct Destroyed {
    pub explosion_secs: f32,
    pub dwell_secs: f32,
    pub settle: Option<Settle>,
}

#[derive(Clone, Copy)]
pub struct Race {
    pub later_collider_wins_tie: Value<bool>,
    pub look_back_rig: look_back::LookBackRig,
}

#[derive(Clone, Copy)]
pub struct Title {
    pub race: Race,
    pub destroyed: Value<Destroyed>,
}

include!(concat!(env!("OUT_DIR"), "/title.rs"));
