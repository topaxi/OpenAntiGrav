//! A title's multiplayer name tags (`oag_hud::player_tags` draws them).

/// A title's multiplayer name tags: the layout that faces them and the reach law.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerTags {
    pub layout: &'static str,
    pub law: TagLaw,
}

/// How a name tag fades and shrinks with its craft's distance from the camera.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TagLaw {
    /// Gone under `[0]`, full from `[1]`; `None` draws a near craft's tag in full.
    pub near: Option<[f32; 2]>,
    /// Full opacity up to this distance.
    pub full_to: f32,
    /// Gone at this distance.
    pub gone_at: f32,
    /// The label's scale at [`Self::gone_at`], as a multiple of its authored one.
    pub end_scale: f32,
    /// How many characters of the name are printed; `None` prints all of it.
    pub name_chars: Option<usize>,
}

impl Eq for TagLaw {}
