//! `--probe-pad`: prints each pad's ids and axis readings, then its axis movements and its button
//! events with the value `[controls.music]` takes, so a control can be found without a window.

use std::io::Write;

use crate::music::PadControl;
use crate::pad::{is_real_pad, map_button};

/// One line for a pad event, or `None` for events there is nothing to print for.
#[must_use]
pub fn describe(name: &str, event: &gilrs::EventType) -> Option<String> {
    match *event {
        gilrs::EventType::ButtonPressed(button, code) => {
            Some(button_line(name, "pressed", button, code.into_u32()))
        }
        gilrs::EventType::ButtonReleased(button, code) => {
            Some(button_line(name, "released", button, code.into_u32()))
        }
        gilrs::EventType::Connected => Some(format!("{name}: connected")),
        gilrs::EventType::Disconnected => Some(format!("{name}: disconnected")),
        gilrs::EventType::AxisChanged(axis, value, code) => Some(format!(
            "{name}: axis {axis:?} {value:+.2} (code {})",
            code.into_u32()
        )),
        _ => None,
    }
}

/// One pad as it stands when the probe first sees it: its ids and what each axis reads,
/// with `no data` for an axis that has reported nothing yet.
fn present_line(pad: &gilrs::Gamepad<'_>) -> String {
    const AXES: [gilrs::Axis; 6] = [
        gilrs::Axis::LeftStickX,
        gilrs::Axis::LeftStickY,
        gilrs::Axis::RightStickX,
        gilrs::Axis::RightStickY,
        gilrs::Axis::DPadX,
        gilrs::Axis::DPadY,
    ];
    let axes: Vec<String> = AXES
        .into_iter()
        .map(|axis| match pad.axis_data(axis) {
            Some(data) => format!("{axis:?} {:+.2}", data.value()),
            None => format!("{axis:?} no data"),
        })
        .collect();
    format!(
        "{}: present, vendor {:04x} product {:04x}, mapping {:?}{}; {}",
        pad.name(),
        pad.vendor_id().unwrap_or(0),
        pad.product_id().unwrap_or(0),
        pad.mapping_source(),
        if is_real_pad(pad) {
            ""
        } else {
            ", not counted as a pad"
        },
        axes.join(", ")
    )
}

fn button_line(name: &str, verb: &str, button: gilrs::Button, code: u32) -> String {
    let value = PadControl::describe(button, code);
    let note = if map_button(button).is_some() {
        " (a game button: cannot be bound)"
    } else {
        ""
    };
    format!("{name}: {verb} {value} (code {code}){note}")
}

/// How far an axis has to move from the value last printed to be printed again.
const AXIS_STEP: f32 = 0.1;

/// Whether an event is news: an axis only when it has moved [`AXIS_STEP`] since its last line or
/// come to zero, so a noisy stick does not scroll the output away.
fn worth_printing<D: Copy + PartialEq>(
    printed: &mut Vec<(D, u32, f32)>,
    id: D,
    event: &gilrs::EventType,
) -> bool {
    let gilrs::EventType::AxisChanged(_, value, code) = *event else {
        return true;
    };
    let code = code.into_u32();
    let last = printed
        .iter_mut()
        .find(|(pad, axis, _)| *pad == id && *axis == code);
    match last {
        Some(entry) => {
            let news = (value - entry.2).abs() >= AXIS_STEP || (value == 0.0 && entry.2 != 0.0);
            if news {
                entry.2 = value;
            }
            news
        }
        None => {
            printed.push((id, code, value));
            true
        }
    }
}

/// Prints pad events to `out` until `stop` returns true, polling every 5 ms.
///
/// # Errors
/// The pad subsystem cannot be opened, or `out` fails.
pub fn run(out: &mut impl Write, mut stop: impl FnMut() -> bool) -> Result<(), String> {
    let mut gilrs = gilrs::Gilrs::new().map_err(|e| format!("no gamepad support: {e}"))?;
    for (_, pad) in gilrs.gamepads() {
        writeln!(out, "{}", present_line(&pad)).map_err(|e| e.to_string())?;
    }
    let mut printed = Vec::new();
    while !stop() {
        while let Some(event) = gilrs.next_event() {
            let pad = gilrs.gamepad(event.id);
            let name = pad.name().to_string();
            if !worth_printing(&mut printed, event.id, &event.event) {
                continue;
            }
            if let Some(line) = describe(&name, &event.event) {
                writeln!(out, "{line}").map_err(|e| e.to_string())?;
                out.flush().map_err(|e| e.to_string())?;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_prints_the_value_a_settings_file_takes() {
        let line = button_line("pad", "pressed", gilrs::Button::RightThumb, 318);
        assert!(line.contains("pressed RightThumb (code 318)"), "{line}");
        assert!(!line.contains("game button"), "{line}");
        let line = button_line("pad", "pressed", gilrs::Button::South, 304);
        assert!(line.contains("game button"), "{line}");
        let line = button_line("pad", "released", gilrs::Button::Unknown, 300);
        assert!(line.contains("released raw:300"), "{line}");
        assert!(describe("pad", &gilrs::EventType::Dropped).is_none());
    }
}
