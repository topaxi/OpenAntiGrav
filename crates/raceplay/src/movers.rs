//! What moves on a track file's circuit, as the race runs it: a lift, a gate, a sliding floor
//! (`docs/physics/moving-collision.md`, "In a race").
//!
//! Where everything stands is a function of the race's tick and of the last order each triggered
//! animation followed, and those runs are the only state there is ([`Movers::words`]): they travel
//! with a snapshot, a rewind and the server's state. Between two ticks the collision world stands at
//! [`World::tick`](oag_gameplay::World::tick); a tick moves it on before anything asks it.
//!
//! A build without the `moving-parts` feature opens no track file and has none of this.

#[cfg(feature = "moving-parts")]
mod gates;
#[cfg(feature = "moving-parts")]
mod give_way;
#[cfg(not(feature = "moving-parts"))]
mod off;
#[cfg(feature = "moving-parts")]
mod on;
#[cfg(feature = "moving-parts")]
mod sends;
#[cfg(feature = "moving-parts")]
mod shut;

#[cfg(not(feature = "moving-parts"))]
pub use off::Movers;
#[cfg(feature = "moving-parts")]
pub use on::Movers;
