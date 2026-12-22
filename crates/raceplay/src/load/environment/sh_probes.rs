//! The circuit's `track.shprobes` and the two weights beside it: what an Omega hull's ambient
//! is blended from. See [`crate::sh_probes`].

use super::{EnvSettings, envsettings_name, read_circuit_envsettings};
use crate::sh_probes::{HullSh, ProbeSource};
use oag_tables::envsettings::{
    OMEGA_SHIP_DIFFUSE_BRIGHTNESS, OMEGA_SHIP_DIFFUSE_SHADOW, PSP2_SHIP_REFLECT_BRIGHTNESS,
    PSP2_SHIP_SPECULAR_BRIGHTNESS, PSP2_SHIP_SPECULAR_POWER,
};

/// The probes beside `track` and the circuit's `Ship diffuse brightness` pair, or `None`.
pub(in crate::load) fn read_sh_probes(
    archives: &mut oag_assets::Archives,
    track: &str,
    ps4: bool,
    report: &mut Vec<String>,
) -> Option<HullSh> {
    let at = track.len().checked_sub(4)?;
    if !track[at..].eq_ignore_ascii_case(".vex") {
        return None;
    }
    let settings = envsettings_name(track).and_then(|settings| {
        let (_, blob) = read_circuit_envsettings(archives, &settings)?;
        EnvSettings::parse(&String::from_utf8(blob).ok()?).ok()
    });
    if !ps4 {
        let name = format!("{}.probes", &track[..at]);
        let blob = archives.read_name(&name).ok()?;
        let probes = oag_vex::psp2_probes::Psp2Probes::parse(&blob).ok()?;
        let diffuse_k = settings
            .as_ref()
            .and_then(|env| env.scalar(OMEGA_SHIP_DIFFUSE_BRIGHTNESS))
            .unwrap_or(1.0);
        let reflect_k = settings
            .as_ref()
            .and_then(|env| env.scalar(PSP2_SHIP_REFLECT_BRIGHTNESS))
            .unwrap_or(1.0);
        let specular_k = settings
            .as_ref()
            .and_then(|env| env.scalar(PSP2_SHIP_SPECULAR_BRIGHTNESS))
            .unwrap_or(1.0);
        let specular_power = settings
            .as_ref()
            .and_then(|env| env.scalar(PSP2_SHIP_SPECULAR_POWER))
            .unwrap_or(200.0);
        report.push(format!(
            "{name}: {} 2048 probes (diffuse {diffuse_k:.2}, reflect {reflect_k:.2}); hulls lit from them",
            probes.len()
        ));
        return Some(HullSh {
            source: ProbeSource::Psp2 {
                probes,
                diffuse_k,
                reflect_k,
                specular_k,
                specular_power,
                maps_drawn: true,
            },
        });
    }
    let name = format!("{}.shprobes", &track[..at]);
    let blob = archives.read_name(&name).ok()?;
    let probes = match oag_vex::shprobes::ShProbes::parse(&blob) {
        Ok(probes) => probes,
        Err(e) => {
            report.push(format!("{name}: {e}; hulls keep the constant ambient"));
            return None;
        }
    };
    let Some(k) = settings
        .as_ref()
        .and_then(|env| env.scalar(OMEGA_SHIP_DIFFUSE_BRIGHTNESS))
    else {
        report.push(format!(
            "{name}: {} spherical-harmonic probes, but the circuit authors no Ship diffuse \
             brightness to weight them; hulls keep the constant ambient",
            probes.len()
        ));
        return None;
    };
    let ks = settings
        .as_ref()
        .and_then(|env| env.scalar(OMEGA_SHIP_DIFFUSE_SHADOW))
        .unwrap_or(k);
    report.push(format!(
        "{name}: {} spherical-harmonic probes, weights K {k:.2} / Ks {ks:.2}; hulls lit from them",
        probes.len()
    ));
    Some(HullSh {
        source: ProbeSource::Omega { probes, k, ks },
    })
}
