//! Names every 2048 material file whose fragment programs read as a downloadable circuit's sea
//! (`oag_rcs::gxp::dc_sea`), and its law.
//!
//! ```sh
//! cargo run -p oag-rcs --example gxp_sea_census -- <archive.psarc>...
//! ```

use std::path::Path;

fn main() {
    for path in std::env::args().skip(1) {
        let mut archive =
            oag_assets::psarc::Archive::open_file(Path::new(&path)).expect("opens the archive");
        let names: Vec<String> = archive
            .paths()
            .iter()
            .filter(|n| n.to_ascii_lowercase().ends_with(".rcsmaterial"))
            .map(ToString::to_string)
            .collect();
        for name in names {
            let Ok(blob) = archive.read_path(&name) else {
                continue;
            };
            if let Some(law) = oag_rcs::gxp::dc_sea(&blob) {
                println!("{path} {name} {law:?}");
            }
        }
    }
}
