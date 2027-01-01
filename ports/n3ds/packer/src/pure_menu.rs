//! The reads of Pure's `SINGLE PLAYER` chain, recorded into a data folder: every screen's art
//! a full profile can reach (`n3ds_drive::pure_campaign`).

use anyhow::{Result, anyhow};

use crate::progress::Meter;

/// Walks every screen of the chain in one language, with nothing locked.
pub fn record(
    image: &str,
    title: &'static oag_title::Title,
    worded: &n3ds_drive::shell::Shell,
    meter: &mut Meter<'_>,
) -> Result<()> {
    oag_raceplay::campaign::unlock::set_unlock_all(true);
    let walked = n3ds_drive::pure_campaign::Campaign::open(
        image,
        title,
        &worded.layout,
        &worded.strings,
        Default::default(),
    )
    .map(|(mut campaign, _)| {
        let rows = campaign.read_every_art();
        (rows, campaign.take_report())
    });
    oag_raceplay::campaign::unlock::set_unlock_all(false);
    let (rows, report) = walked.map_err(|e| anyhow!(e))?;
    for line in report {
        meter.line(&line);
    }
    meter.line(&format!("  Pure's chain: {rows} rows with art"));
    Ok(())
}
