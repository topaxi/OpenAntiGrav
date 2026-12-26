//! The launcher's colours, named by what they are for. Every launcher screen draws with the one
//! [`Theme`] its [`super::Chooser`] holds, and no drawing code has a colour of its own: a second
//! theme is a second value of this type.

/// A colour as the renderer takes it: display values, red, green, blue and alpha from 0 to 1.
pub type Rgba = [f32; 4];

/// A colour for everything a launcher screen draws but the games' own pictures.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theme {
    /// What every screen lies on, and what it fades from.
    pub background: Rgba,
    pub text: Rgba,
    /// Text that is there to be found, not read first.
    pub quiet_text: Rgba,
    /// What is wrong, and the mark beside it.
    pub error: Rgba,
    /// A game that cannot be chosen.
    pub disabled: Rgba,
    /// The route through the screen, and how far a copy is.
    pub line: Rgba,
    /// What a bar has still to fill, and the quieter half of a counter.
    pub track: Rgba,
    /// A button, and the block a caption stands on.
    pub button: Rgba,
    pub button_text: Rgba,
    /// The button or row that a press acts on.
    pub focus: Rgba,
    pub focus_text: Rgba,
    /// The grounds the closed cards are printed on, one after another.
    pub tints: [Rgba; 4],
    /// The figure printed on them.
    pub print: Rgba,
    /// Behind a picture with clear parts, and in the place of one that is missing.
    pub picture_back: Rgba,
    /// What a picture out of focus is multiplied by.
    pub picture_dim: Rgba,
    /// The block a badge over a picture stands on.
    pub shade: Rgba,
    pub shade_text: Rgba,
}

pub const LIGHT: Theme = Theme {
    background: rgb(0xe8e5e6),
    text: rgb(0x14161c),
    quiet_text: rgb(0x5b5660),
    error: rgb(0xb3132b),
    disabled: rgb(0x6b636b),
    line: rgb(0x8a2be8),
    track: rgb(0xb9b2ba),
    button: rgb(0x14161c),
    button_text: rgb(0xe8e5e6),
    focus: rgb(0x8a2be8),
    focus_text: rgb(0xe8e5e6),
    tints: [rgb(0xf6b31b), rgb(0x79cbec), rgb(0xe0304a), rgb(0xc7aeb6)],
    print: rgb(0x14161c),
    picture_back: rgb(0x14161c),
    picture_dim: rgb(0xc2c2cc),
    shade: [0.0, 0.0, 0.0, 0.75],
    shade_text: rgb(0xe8e5e6),
};

/// `color` from its 0xRRGGBB code. The renderer takes display values, so nothing is converted.
#[must_use]
pub const fn rgb(code: u32) -> Rgba {
    [
        ((code >> 16) & 0xff) as f32 / 255.0,
        ((code >> 8) & 0xff) as f32 / 255.0,
        (code & 0xff) as f32 / 255.0,
        1.0,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How far apart two colours are in lightness, as WCAG 2 has it: 1 to 21.
    fn contrast(a: Rgba, b: Rgba) -> f32 {
        let light = |color: Rgba| {
            let linear = |v: f32| {
                if v <= 0.04045 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * linear(color[0]) + 0.7152 * linear(color[1]) + 0.0722 * linear(color[2])
        };
        let (a, b) = (light(a), light(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn every_text_stands_out_from_what_it_lies_on() {
        let t = LIGHT;
        for (what, text, ground) in [
            ("text", t.text, t.background),
            ("quiet text", t.quiet_text, t.background),
            ("an error", t.error, t.background),
            ("a game that will not open", t.disabled, t.background),
            ("a button", t.button_text, t.button),
            ("the focused button", t.focus_text, t.focus),
            ("a counter's quieter half", t.text, t.track),
            ("a badge", t.shade_text, t.shade),
            ("a name in place of a picture", t.shade_text, t.picture_back),
        ] {
            let ratio = contrast(text, ground);
            assert!(ratio >= 4.5, "{what}: {ratio}");
        }
    }
}
