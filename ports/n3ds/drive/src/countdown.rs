//! The HUD's start countdown models, as a port needs them: the file each widget names and
//! where the widget stands (`docs/rendering/start-gantry.md`, "The start countdown on the
//! original").

/// The layout's digits widget, and the ring they stand in.
pub const DIGITS: &str = "Cockpit321Go";
pub const RING: &str = "ReadyGo";

pub struct Widget {
    /// The model's entry on the disc.
    pub src: String,
    /// Its centre, as fractions of the HUD screen.
    pub centre: [f32; 2],
    /// Its authored depth.
    pub depth: f32,
}

/// The widget `name` of the layout `hud` composed.
pub fn widget(hud: &oag_hud::Assets, name: &str) -> Result<Widget, String> {
    let model = hud
        .layout
        .as_ref()
        .and_then(|layout| layout.models.iter().find(|model| model.name == name))
        .ok_or("the layout names no such model")?;
    Ok(Widget {
        src: model.src.clone(),
        centre: oag_hud::start_countdown::place::screen_centre(model)?,
        depth: model.position[2],
    })
}
