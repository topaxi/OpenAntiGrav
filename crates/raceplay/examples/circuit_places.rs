//! Prints the pose at each share of a circuit's lap, as `scripts/tour_places.py` reads it.
//!
//! `cargo run -p oag-raceplay --example circuit_places -- <image> <track name> <share>...`
//!
//! A share is a fraction of the lap from the start line along the circuit's main ring,
//! in race direction. Each line is `share,x,y,z,yaw` in `oag-game --pose`'s own numbers:
//! the line lifted to ride height, `yaw` in degrees off the spline tangent there (180 where
//! the tangent runs against the direction of travel). `--frame` before the image adds
//! `fx,fy,fz,ux,uy,uz`: the forward and up unit vectors there, for a tool that writes a
//! whole basis into a running original.

use oag_core::math::Vec3;
use oag_race::Course;
use oag_raceplay as race;
use oag_vex::track::HOVER_LIFT;

fn main() -> anyhow::Result<()> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let frame = args.first().is_some_and(|a| a == "--frame");
    if frame {
        args.remove(0);
    }
    let [image, track, shares @ ..] = args.as_slice() else {
        anyhow::bail!("usage: circuit_places <image> <track name> <share>...");
    };
    let options = race::Options {
        source: image.clone(),
        track: Some(track.clone()),
        dlc: oag_source::source::resolve_dlc(&[], &[]),
        ..race::Options::default()
    };
    let exported = race::export_track(&options)?;
    let course = Course::from_track(
        &exported.ai,
        Some(Vec3::from_array(exported.start.position)),
    )
    .ok_or_else(|| anyhow::anyhow!("{track}: the spline does not close into a ring"))?;
    let samples: Vec<_> = exported
        .ai
        .paths
        .iter()
        .flat_map(|path| {
            (0..path.points.len()).flat_map(move |segment| {
                (0..Course::STEPS_PER_SEGMENT).filter_map(move |step| {
                    path.sample(segment, step as f32 / Course::STEPS_PER_SEGMENT as f32)
                })
            })
        })
        .collect();
    for text in shares {
        let share: f32 = text.parse()?;
        let index = course.advance(course.start_index(), share * course.length());
        let ahead = course.advance(index, 4.0);
        let (Some(at), Some(next)) = (course.position(index), course.position(ahead)) else {
            anyhow::bail!("{track}: no ring point at share {share}");
        };
        let distance = |s: &&oag_vex::track::Sample| (Vec3::from_array(s.pos) - at).length();
        let sample = samples
            .iter()
            .min_by(|a, b| distance(a).total_cmp(&distance(b)))
            .ok_or_else(|| anyhow::anyhow!("{track}: the spline has no samples"))?;
        let lifted = at - Vec3::from_array(sample.down) * HOVER_LIFT;
        let along = Vec3::from_array(sample.tangent).dot(next - at);
        let mut row = format!(
            "{share},{},{},{},{}",
            lifted.x,
            lifted.y,
            lifted.z,
            if along < 0.0 { 180 } else { 0 }
        );
        if frame {
            let forward = Vec3::from_array(sample.tangent) * if along < 0.0 { -1.0 } else { 1.0 };
            let up = -Vec3::from_array(sample.down);
            row += &format!(
                ",{},{},{},{},{},{}",
                forward.x, forward.y, forward.z, up.x, up.y, up.z
            );
        }
        println!("{row}");
    }
    Ok(())
}
