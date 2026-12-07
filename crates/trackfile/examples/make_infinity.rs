//! Writes the figure-eight track (`infinity.track.toml` and `infinity.glb`) into the
//! directory given as the first argument.
//!
//! `cargo run -p oag-trackfile --example make_infinity -- <dir>`

fn main() -> Result<(), oag_trackfile::Error> {
    let dir = std::env::args().nth(1).expect("a target directory");
    oag_trackfile::write(
        &oag_trackfile::infinity::track(),
        &std::path::Path::new(&dir).join("infinity.track.toml"),
    )
}
