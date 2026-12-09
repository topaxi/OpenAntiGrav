//! `--pose`, `--pose-from` and `--camera-pose`: where a captured frame puts
//! the craft, and where it puts the camera.

use anyhow::{Context, Result, bail, ensure};
use log::warn;

use oag_raceplay as race;

use crate::app::cli::Cli;

/// Parses `--pose`: three or four comma-separated numbers, the fourth a yaw in
/// degrees.
pub(crate) fn parse_pose(text: &str) -> Result<(oag_core::math::Vec3, f32)> {
    let parts: Vec<&str> = text.split(',').map(str::trim).collect();
    ensure!(
        matches!(parts.len(), 3 | 4),
        "--pose takes x,y,z or x,y,z,yaw, not {} value(s)",
        parts.len()
    );
    let mut values = [0.0f32; 4];
    for (slot, text) in values.iter_mut().zip(&parts) {
        *slot = text
            .parse()
            .with_context(|| format!("--pose component {text:?} is not a number"))?;
    }
    Ok((
        oag_core::math::Vec3::new(values[0], values[1], values[2]),
        values[3].to_radians(),
    ))
}

/// Resolves `--pose-from`: one row of a capture into an exact ship pose, plus
/// the recorded camera when the row carries one.
///
/// The ship's basis goes through [`oag_trace::replay::orientation_of`] under
/// the measured reading - the capture's `right_*` columns are the ship's left,
/// and that reconciliation must happen in the one crate that owns it rather
/// than be restated here. The camera goes through
/// [`oag_trace::replay::camera_orientation_of`], which has its own, weaker
/// contract; see its docs.
/// The camera of a `--pose-from` run: `--camera-pose`, when given, replaces the one the trace row
/// gives, so a craft's exact matrix and a captured camera can be drawn together.
pub(crate) fn camera_over_trace(
    from_trace: Option<race::CameraOverride>,
    camera_pose: Option<&str>,
) -> Result<Option<race::CameraOverride>> {
    match camera_pose {
        Some(text) => Ok(Some(parse_camera_pose(text)?)),
        None => Ok(from_trace),
    }
}

pub(crate) fn pose_from_trace(
    path: &std::path::Path,
    tick: u64,
    no_camera: bool,
    camera_fov: Option<f32>,
) -> Result<(race::PoseRequest, Option<race::CameraOverride>)> {
    use oag_trace::replay::{self, Basis};

    let text = std::fs::read_to_string(path)
        .with_context(|| format!("reading {} for --pose-from", path.display()))?;
    let trace = oag_trace::Trace::parse(&text)
        .with_context(|| format!("{} is not a trace", path.display()))?;
    let frame = trace
        .frames
        .iter()
        .find(|frame| frame.tick == tick)
        .with_context(|| {
            format!(
                "{} has no tick {tick}; it covers {:?}..={:?}",
                path.display(),
                trace.frames.first().map(|f| f.tick),
                trace.frames.last().map(|f| f.tick)
            )
        })?;

    let pose = race::PoseRequest::Exact(oag_gameplay::spawn::Pose {
        position: frame.position,
        orientation: replay::orientation_of(frame, Basis::LeftUpForward),
    });
    let camera = match (no_camera, replay::camera_orientation_of(frame)) {
        (true, _) | (false, None) => {
            if !no_camera {
                warn!(
                    "{}: no camera columns (captured without --camera); using the chase camera",
                    path.display()
                );
            }
            None
        }
        (false, Some(orientation)) => Some(race::CameraOverride {
            // `camera_orientation_of` answered, so the pose group is present
            // and the eye is too: the columns are all-or-nothing at parse.
            eye: frame
                .camera_position
                .context("a parsed camera pose has an eye")?,
            orientation,
            fov_deg: camera_fov,
            shape: None,
        }),
    };
    Ok((pose, camera))
}

/// One opponent of a captured field: where the original had it and which team it flew.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct FieldCraft {
    pub(crate) pose: oag_gameplay::spawn::Pose,
    pub(crate) team: String,
    /// The `vel_x..vel_z` columns, when the file has them: `--field-warmup` flies the craft at it.
    pub(crate) velocity: Option<oag_core::math::Vec3>,
    /// The `steer_lean` and `roll_phase` columns (`entity+0x854`, `+0x87c`), when the file has both.
    pub(crate) lean: Option<crate::race_capture::pose_lean::PoseLean>,
}

/// What `--field-from` carries: the opponents, and the player's own exact pose when the file has a
/// slot 0 row.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Field {
    /// Slot 0, when present: put the player exactly here, as `--pose-from` would.
    pub(crate) player: Option<oag_gameplay::spawn::Pose>,
    /// Slot 0's `vel_x..vel_z`, when the file has them.
    pub(crate) player_velocity: Option<oag_core::math::Vec3>,
    /// Slots 1..=N, the opponents.
    pub(crate) opponents: Vec<FieldCraft>,
}

/// Resolves `--field-from`: a CSV of the craft the original had on one tick, one row per
/// grid slot in slot order (`slot,team,left_x..left_z,up_x..up_z,fwd_x..fwd_z,pos_x..pos_z`),
/// the rows `scripts/psp-race-field.py` and `rpcs3-hd-pair.py` write out of the emulator's RAM.
/// An optional first row numbered 0 is the player's own exact pose, for a capture whose camera
/// comes from `--camera-pose` and so has no `--pose-from` row to carry the player.
///
/// The basis is the ship's own recorded one, read exactly as `--pose-from` reads it
/// ([`oag_trace::replay::orientation_of_rows`], the measured left/up/forward reading), so a
/// field craft and the player go through one reconciliation. The slot column is the grid slot
/// 1-based; the rows must be exactly `1..=N` in order, because that is the index
/// `race::Options::field` and `grid_teams` share.
pub(crate) fn field_from_csv(path: &std::path::Path) -> Result<Field> {
    use oag_core::math::Vec3;
    use oag_trace::replay::{self, Basis};

    let text = std::fs::read_to_string(path)
        .with_context(|| format!("reading {} for --field-from", path.display()))?;
    let mut lines = text.lines().filter(|line| !line.trim().is_empty());
    let header: Vec<&str> = lines
        .next()
        .with_context(|| format!("{} is empty", path.display()))?
        .split(',')
        .map(str::trim)
        .collect();
    let column = |name: &str| {
        header
            .iter()
            .position(|h| *h == name)
            .with_context(|| format!("{} has no `{name}` column", path.display()))
    };
    let vec3 = |cells: &[&str], prefix: &str| -> Result<Vec3> {
        let mut v = [0.0f32; 3];
        for (slot, axis) in v.iter_mut().zip(["x", "y", "z"]) {
            let at = column(&format!("{prefix}_{axis}"))?;
            let text = cells.get(at).copied().unwrap_or("");
            *slot = text
                .parse()
                .with_context(|| format!("{prefix}_{axis} {text:?} is not a number"))?;
        }
        Ok(Vec3::from_array(v))
    };
    let (slot_at, team_at) = (column("slot")?, column("team")?);
    let mut field = Vec::new();
    let mut player = None;
    let mut player_velocity = None;
    for (row, line) in lines.enumerate() {
        let cells: Vec<&str> = line.split(',').map(str::trim).collect();
        ensure!(
            cells.len() == header.len(),
            "{} row {}: {} cells for {} columns",
            path.display(),
            row + 1,
            cells.len(),
            header.len()
        );
        let slot: usize = cells[slot_at].parse().with_context(|| {
            format!("row {}: slot {:?} is not a number", row + 1, cells[slot_at])
        })?;
        let first = usize::from(row == 0 && slot == 0);
        ensure!(
            slot + usize::from(player.is_some() || first == 1) == row + 1,
            "{} row {}: slot {slot}, but rows must run 1, 2, 3 ... in order (after an optional 0)",
            path.display(),
            row + 1
        );
        let pose = oag_gameplay::spawn::Pose {
            position: vec3(&cells, "pos")?,
            orientation: replay::orientation_of_rows(
                vec3(&cells, "left")?,
                vec3(&cells, "up")?,
                vec3(&cells, "fwd")?,
                Basis::LeftUpForward,
            ),
        };
        let velocity = if header.contains(&"vel_x") {
            Some(vec3(&cells, "vel")?)
        } else {
            None
        };
        let lean = if header.contains(&"steer_lean") && header.contains(&"roll_phase") {
            let number = |name: &str| -> Result<f32> {
                let text = cells[column(name)?];
                text.parse()
                    .with_context(|| format!("{name} {text:?} is not a number"))
            };
            Some(crate::race_capture::pose_lean::PoseLean {
                steer_lean: number("steer_lean")?,
                roll_phase: number("roll_phase")?,
            })
        } else {
            None
        };
        if slot == 0 {
            player = Some(pose);
            player_velocity = velocity;
        } else {
            field.push(FieldCraft {
                pose,
                team: cells[team_at].to_string(),
                velocity,
                lean,
            });
        }
    }
    // A player row alone is a field of one: a Zone run has no opponents, and `--field-warmup`
    // still has the player's own exhaust to warm.
    ensure!(
        !field.is_empty() || player.is_some(),
        "{} has no opponent rows",
        path.display()
    );
    Ok(Field {
        player,
        player_velocity,
        opponents: field,
    })
}

impl Field {
    /// Each opponent's recorded lean and roll phase in slot order (slot 1 first).
    pub(crate) fn leans(&self) -> Vec<Option<crate::race_capture::pose_lean::PoseLean>> {
        self.opponents.iter().map(|craft| craft.lean).collect()
    }

    /// Every craft's velocity in slot order, the player first: what `--field-warmup` flies them at.
    /// Refused when the file lacks the `vel_*` columns or a player row, because a warm-up with a
    /// velocity guessed for a craft would be an invented one.
    pub(crate) fn velocities(&self) -> Result<Vec<oag_core::math::Vec3>> {
        let missing = "--field-warmup needs the field file's `vel_x,vel_y,vel_z` columns and a slot 0 row for the player";
        let mut out = vec![self.player_velocity.context(missing)?];
        for craft in &self.opponents {
            out.push(craft.velocity.context(missing)?);
        }
        Ok(out)
    }
}

/// `--hud-shield-flash TIMER,BLINK`, both in seconds and not negative.
pub(crate) fn parse_shield_flash(text: &str) -> Result<race::CaptureShieldFlash> {
    let (timer, blink) = text
        .split_once(',')
        .context("--hud-shield-flash takes TIMER,BLINK")?;
    let number = |name: &str, value: &str| -> Result<f32> {
        let value: f32 = value
            .trim()
            .parse()
            .with_context(|| format!("--hud-shield-flash {name} {value:?} is not a number"))?;
        ensure!(
            value.is_finite() && value >= 0.0,
            "--hud-shield-flash {name} {value} is not a duration"
        );
        Ok(value)
    };
    Ok(race::CaptureShieldFlash {
        timer: number("TIMER", timer)?,
        blink: number("BLINK", blink)?,
    })
}

/// Parses `--hud-state`: `PLACE,LAP,LAP_SECONDS,RACE_SECONDS[,SPEED_KMH[,SHIELD_PERCENT[,BEST_LAP_SECONDS[,ZONE[,ZONE_SCORE[,ZONE_SECONDS]]]]]]`,
/// the clocks rounded to the tick; a best lap of zero is none.
/// `--hud-head-to-head GAP,lead|trail`.
pub(crate) fn parse_head_to_head(text: &str) -> Result<race::CaptureHeadToHead> {
    let (gap, leads) = text
        .split_once(',')
        .context("--hud-head-to-head takes GAP,lead or GAP,trail")?;
    let gap: f32 = gap
        .trim()
        .parse()
        .with_context(|| format!("--hud-head-to-head GAP {gap:?} is not a number"))?;
    ensure!(
        gap.is_finite() && gap >= 0.0,
        "--hud-head-to-head GAP {gap} is not a distance"
    );
    let player_leads = match leads.trim() {
        "lead" => true,
        "trail" => false,
        other => bail!("--hud-head-to-head takes lead or trail after the comma, not {other:?}"),
    };
    Ok(race::CaptureHeadToHead { gap, player_leads })
}

/// The HUD the `--hud-*` pins impose, or `None` when `--hud-state` is not given. Every child flag
/// requires `--hud-state`, and `--hud-state` requires `--screenshot` (`Cli::hud_state`), so a
/// `Some` only comes out of a capture run.
pub(crate) fn capture_hud(cli: &Cli) -> Result<Option<race::CaptureHud>> {
    let mut hud_state = cli
        .hud
        .hud_state
        .as_deref()
        .map(parse_hud_state)
        .transpose()?;
    if let Some(hud) = hud_state.as_mut() {
        hud.boost_phase = cli.hud.hud_boost_phase;
        hud.autopilot_seconds = cli.hud.hud_autopilot;
        hud.held_pickup = cli
            .hud
            .hud_pickup
            .as_deref()
            .map(|name| {
                oag_tables::weapons::Weapon::from_type(name)
                    .with_context(|| format!("--hud-pickup {name:?} is not a weapon's type"))
            })
            .transpose()?;
        hud.shield_flash = cli
            .hud
            .hud_shield_flash
            .as_deref()
            .map(parse_shield_flash)
            .transpose()?;
        hud.song = cli.hud.hud_song.clone().map(|title| race::CaptureSong {
            artist: cli.hud.hud_song_artist.clone(),
            title,
            ticks: cli.hud.hud_song_ticks.unwrap_or(60),
        });
        hud.head_to_head = cli
            .hud
            .hud_head_to_head
            .as_deref()
            .map(parse_head_to_head)
            .transpose()?;
    }
    Ok(hud_state)
}

pub(crate) fn parse_hud_state(text: &str) -> Result<race::CaptureHud> {
    let parts: Vec<&str> = text.split(',').map(str::trim).collect();
    ensure!(
        (4..=10).contains(&parts.len()),
        "--hud-state takes PLACE,LAP,LAP_SECONDS,RACE_SECONDS[,SPEED_KMH[,SHIELD_PERCENT[,BEST_LAP_SECONDS[,ZONE[,ZONE_SCORE[,ZONE_SECONDS]]]]]], not {} value(s)",
        parts.len()
    );
    let whole = |name: &str, text: &str| -> Result<u32> {
        text.parse()
            .with_context(|| format!("--hud-state {name} {text:?} is not a whole number"))
    };
    let seconds = |name: &str, text: &str| -> Result<u64> {
        let value: f64 = text
            .parse()
            .with_context(|| format!("--hud-state {name} {text:?} is not a number"))?;
        ensure!(
            value.is_finite() && value >= 0.0,
            "--hud-state {name} {text:?} is not a time"
        );
        // Non-negative and finite, and a race clock is far below `u64::MAX` ticks.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        Ok((value * 60.0).round() as u64)
    };
    let hud = race::CaptureHud {
        place: whole("PLACE", parts[0])?,
        lap: whole("LAP", parts[1])?,
        lap_ticks: seconds("LAP_SECONDS", parts[2])?,
        race_ticks: seconds("RACE_SECONDS", parts[3])?,
        speed_kmh: parts
            .get(4)
            .map(|text| {
                text.parse::<f32>()
                    .with_context(|| format!("--hud-state SPEED_KMH {text:?} is not a number"))
            })
            .transpose()?,
        shield_percent: parts
            .get(5)
            .map(|text| {
                text.parse::<f32>()
                    .with_context(|| format!("--hud-state SHIELD_PERCENT {text:?} is not a number"))
            })
            .transpose()?,
        best_lap_ticks: parts
            .get(6)
            .map(|text| seconds("BEST_LAP_SECONDS", text))
            .transpose()?
            .filter(|&ticks| ticks > 0)
            .map(|ticks| u32::try_from(ticks).context("--hud-state BEST_LAP_SECONDS is too long"))
            .transpose()?,
        best_lap_centiseconds: parts
            .get(6)
            .map(|text| -> Result<u32> {
                let value: f64 = text.parse().with_context(|| {
                    format!("--hud-state BEST_LAP_SECONDS {text:?} is not a number")
                })?;
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                Ok((value * 100.0).round().max(0.0) as u32)
            })
            .transpose()?
            .filter(|&centiseconds| centiseconds > 0),
        boost_phase: None,
        autopilot_seconds: None,
        held_pickup: None,
        shield_flash: None,
        song: None,
        head_to_head: None,
        zone: parts
            .get(7)
            .map(|text| -> Result<race::CaptureZone> {
                Ok(race::CaptureZone {
                    zone: text.parse().with_context(|| {
                        format!("--hud-state ZONE {text:?} is not a whole number")
                    })?,
                    score: parts
                        .get(8)
                        .map(|text| {
                            text.parse::<i32>().with_context(|| {
                                format!("--hud-state ZONE_SCORE {text:?} is not a whole number")
                            })
                        })
                        .transpose()?,
                    timer_seconds: parts
                        .get(9)
                        .map(|text| {
                            text.parse::<f32>().with_context(|| {
                                format!("--hud-state ZONE_SECONDS {text:?} is not a number")
                            })
                        })
                        .transpose()?,
                })
            })
            .transpose()?,
    };
    ensure!(
        hud.place >= 1 && hud.lap >= 1,
        "--hud-state place and lap are 1-based"
    );
    Ok(hud)
}

/// Parses `--camera-shape`: a 3x3 matrix as nine numbers, column by column.
pub(crate) fn parse_camera_shape(text: &str) -> Result<oag_core::math::Mat3> {
    let numbers = text
        .split(',')
        .map(|part| {
            part.trim()
                .parse::<f32>()
                .with_context(|| format!("--camera-shape component {part:?} is not a number"))
        })
        .collect::<Result<Vec<f32>>>()?;
    let columns: [f32; 9] = numbers.try_into().map_err(|numbers: Vec<f32>| {
        anyhow::anyhow!("--camera-shape takes nine numbers, not {}", numbers.len())
    })?;
    camera_shape_of(&columns)
}

/// The shape of a view that is not a rotation, from its nine numbers column by column.
fn camera_shape_of(columns: &[f32; 9]) -> Result<oag_core::math::Mat3> {
    let shape = oag_core::math::Mat3::from_cols_array(columns);
    ensure!(
        shape.is_finite() && shape.determinant().abs() > 1e-6,
        "--camera-shape needs a finite matrix that can be inverted"
    );
    Ok(shape)
}

/// The camera a screenshot's `[camera]` section names.
pub(crate) fn camera_of_shot(camera: &crate::shot_meta::Camera) -> Result<race::CameraOverride> {
    let pose = camera_looking(camera.eye.into(), camera.forward.into(), camera.up.into())?;
    Ok(race::CameraOverride {
        fov_deg: camera.fov_deg,
        shape: camera.shape.as_ref().map(camera_shape_of).transpose()?,
        ..pose
    })
}

/// Parses `--camera-pose`: an eye, a look direction and an up vector.
///
/// The nine numbers `scripts/ps3_pose.py` decomposes a captured `viewProj`
/// into. The basis is orthonormalised here rather than trusted: it arrives
/// through a `f32` matrix that was itself a product of two, so `up` is
/// reliably *almost* perpendicular to `fwd` and a [`Quat`] built from an
/// almost-orthonormal basis is not a rotation.
pub(crate) fn parse_camera_pose(text: &str) -> Result<race::CameraOverride> {
    use oag_core::math::Vec3;

    let parts: Vec<&str> = text.split(',').map(str::trim).collect();
    ensure!(
        parts.len() == 9,
        "--camera-pose takes nine numbers (eye, forward, up), not {}",
        parts.len()
    );
    let mut v = [0.0f32; 9];
    for (slot, text) in v.iter_mut().zip(&parts) {
        *slot = text
            .parse()
            .with_context(|| format!("--camera-pose component {text:?} is not a number"))?;
    }
    camera_looking(
        Vec3::new(v[0], v[1], v[2]),
        Vec3::new(v[3], v[4], v[5]),
        Vec3::new(v[6], v[7], v[8]),
    )
}

/// The camera at `eye` looking along `forward` with `up`.
fn camera_looking(
    eye: oag_core::math::Vec3,
    forward: oag_core::math::Vec3,
    up: oag_core::math::Vec3,
) -> Result<race::CameraOverride> {
    use oag_core::math::{Mat3, Quat};

    ensure!(
        eye.is_finite() && forward.length() > 1e-6 && up.length() > 1e-6,
        "--camera-pose needs a non-zero forward and up"
    );
    let forward = forward.normalize();
    let right = forward.cross(up);
    ensure!(
        right.length() > 1e-6,
        "--camera-pose's forward and up are parallel, so there is no camera"
    );
    let right = right.normalize();
    let up = right.cross(forward);
    // `-Z` is the look direction in this project's camera convention, the same
    // one `oag_trace::replay::camera_orientation_of` produces - see
    // `race::CameraOverride::orientation`.
    let basis = Mat3::from_cols(right, up, -forward);
    Ok(race::CameraOverride {
        eye,
        orientation: Quat::from_mat3(&basis),
        fov_deg: None,
        shape: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::cli::Cli;
    use clap::Parser;

    #[test]
    fn a_camera_pose_replaces_the_trace_camera_of_a_pose_from_run() {
        let cli = Cli::try_parse_from([
            "oag-game",
            "--pose-from",
            "row.csv",
            "--camera-pose",
            "296.2,11.2,1214.9,-0.04,-0.23,0.97,0,1,0",
        ])
        .expect("--pose-from and --camera-pose compose");
        let from_trace = race::CameraOverride {
            eye: oag_core::math::Vec3::new(1.0, 2.0, 3.0),
            orientation: oag_core::math::Quat::IDENTITY,
            fov_deg: None,
            shape: None,
        };
        let camera = camera_over_trace(Some(from_trace), cli.capture_view.camera_pose.as_deref())
            .unwrap()
            .expect("a camera");
        assert!(
            (camera.eye.x - 296.2).abs() < 1e-3,
            "the flag's eye wins: {:?}",
            camera.eye
        );
        let kept = camera_over_trace(Some(from_trace), None).unwrap().unwrap();
        assert_eq!(
            kept.eye, from_trace.eye,
            "without the flag the trace's camera stays"
        );
    }
}
