//! The kind byte of a command record.

/// The kind byte of a command record: one table of the codes, so the record's kind is
/// named once and a new family is one row here.
///
/// [`crate::Command::FireModEffect`] shares [`Self::FireEffect`]'s code, told apart by the argument.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandKind {
    /// `scale-thrust`, code 1.
    ScaleThrust = 1,
    /// `shield-delta`, code 2.
    ShieldDelta = 2,
    /// `give-pickup`, code 3.
    GivePickup = 3,
    /// `play-cue`, code 5.
    PlayCue = 5,
    /// `fire-effect`, code 6.
    FireEffect = 6,
    /// `clear-pickup`, code 8.
    ClearPickup = 8,
    /// `pickup-roll`, code 9.
    PickupRoll = 9,
    /// `set-weather`, code 10.
    SetWeather = 10,
    /// `set-sun`, code 11.
    SetSun = 11,
    /// `grade-sky`, code 12.
    GradeSky = 12,
    /// `scale-pad`, code 13.
    ScalePad = 13,
    /// `scale-slot-pads`, code 14.
    ScaleSlotPads = 14,
    /// `hud-tint`, code 16.
    HudTint = 16,
    /// `hud-shake`, code 17.
    HudShake = 17,
    /// `hud-bar-extra`, code 18.
    HudBarExtra = 18,
    /// `hud-text`, code 19.
    HudText = 19,
    /// `hud-icon`, code 20.
    HudIcon = 20,
    /// `prefer-route`, code 21.
    PreferRoute = 21,
    /// `pickup-look`, code 22.
    PickupLook = 22,
    /// `emit`, code 23.
    Emit = 23,
    /// `give-shield`, code 24.
    GiveShield = 24,
    /// `hold-shield`, code 25.
    HoldShield = 25,
    /// `clear-shield`, code 26.
    ClearShield = 26,
    /// `transit`, code 27.
    Transit = 27,
    /// `scale-speed`, code 28.
    ScaleSpeed = 28,
    /// `probe-clearance`, code 29.
    ProbeClearance = 29,
    /// `screen-fill`, code 30.
    ScreenFill = 30,
    /// `fov-offset`, code 31.
    FovOffset = 31,
    /// `fire-mod-effect-ahead`, code 32.
    FireModEffectAhead = 32,
    /// `play-mod-sound`, code 33.
    PlayModSound = 33,
    /// `draw-beam`, code 34.
    DrawBeam = 34,
    /// `set-shader-param`, code 35.
    SetShaderParam = 35,
    /// `portal-view`, code 36.
    PortalView = 36,
    /// `raise-warning`, code 37.
    RaiseWarning = 37,
    /// `stop-mod-effect`, code 38.
    StopModEffect = 38,
    /// `fire-mod-effect-at`, code 39.
    FireModEffectAt = 39,
    /// `blast-push`, code 40.
    BlastPush = 40,
    /// `stun`, code 41.
    Stun = 41,
}

impl CommandKind {
    /// Every kind, in code order.
    pub const ALL: [Self; 38] = [
        Self::ScaleThrust,
        Self::ShieldDelta,
        Self::GivePickup,
        Self::PlayCue,
        Self::FireEffect,
        Self::ClearPickup,
        Self::PickupRoll,
        Self::SetWeather,
        Self::SetSun,
        Self::GradeSky,
        Self::ScalePad,
        Self::ScaleSlotPads,
        Self::HudTint,
        Self::HudShake,
        Self::HudBarExtra,
        Self::HudText,
        Self::HudIcon,
        Self::PreferRoute,
        Self::PickupLook,
        Self::Emit,
        Self::GiveShield,
        Self::HoldShield,
        Self::ClearShield,
        Self::Transit,
        Self::ScaleSpeed,
        Self::ProbeClearance,
        Self::ScreenFill,
        Self::FovOffset,
        Self::FireModEffectAhead,
        Self::PlayModSound,
        Self::DrawBeam,
        Self::SetShaderParam,
        Self::PortalView,
        Self::RaiseWarning,
        Self::StopModEffect,
        Self::FireModEffectAt,
        Self::BlastPush,
        Self::Stun,
    ];

    /// The kind byte.
    #[must_use]
    pub const fn code(self) -> u8 {
        self as u8
    }

    /// The kind a byte names, or `None` for a code no command has.
    #[must_use]
    pub fn from_code(code: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.code() == code)
    }

    /// The name the README and the load report use.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::ScaleThrust => "scale-thrust",
            Self::ShieldDelta => "shield-delta",
            Self::GivePickup => "give-pickup",
            Self::PlayCue => "play-cue",
            Self::FireEffect => "fire-effect",
            Self::ClearPickup => "clear-pickup",
            Self::PickupRoll => "pickup-roll",
            Self::SetWeather => "set-weather",
            Self::SetSun => "set-sun",
            Self::GradeSky => "grade-sky",
            Self::ScalePad => "scale-pad",
            Self::ScaleSlotPads => "scale-slot-pads",
            Self::HudTint => "hud-tint",
            Self::HudShake => "hud-shake",
            Self::HudBarExtra => "hud-bar-extra",
            Self::HudText => "hud-text",
            Self::HudIcon => "hud-icon",
            Self::PreferRoute => "prefer-route",
            Self::PickupLook => "pickup-look",
            Self::Emit => "emit",
            Self::GiveShield => "give-shield",
            Self::HoldShield => "hold-shield",
            Self::ClearShield => "clear-shield",
            Self::Transit => "transit",
            Self::ScaleSpeed => "scale-speed",
            Self::ProbeClearance => "probe-clearance",
            Self::ScreenFill => "screen-fill",
            Self::FovOffset => "fov-offset",
            Self::FireModEffectAhead => "fire-mod-effect-ahead",
            Self::PlayModSound => "play-mod-sound",
            Self::DrawBeam => "draw-beam",
            Self::SetShaderParam => "set-shader-param",
            Self::PortalView => "portal-view",
            Self::RaiseWarning => "raise-warning",
            Self::StopModEffect => "stop-mod-effect",
            Self::FireModEffectAt => "fire-mod-effect-at",
            Self::BlastPush => "blast-push",
            Self::Stun => "stun",
        }
    }

    /// Written with slot 0 and naming none: the command is the race's, not a craft's.
    #[must_use]
    pub const fn race_wide(self) -> bool {
        matches!(
            self,
            Self::PickupRoll | Self::SetWeather | Self::SetSun | Self::GradeSky | Self::ScalePad
        )
    }
}
