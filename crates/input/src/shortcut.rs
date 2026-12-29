//! A key, a pad button, or several held together, that works a switch of the program rather
//! than the craft.
//!
//! Read from the devices' own events, apart from the abstract buttons, so a press never
//! reaches an `InputSnapshot`, `World` or a replay. The controls keep their own job in the
//! game, so a caller refuses a lone one the game uses ([`crate::Controls::plays`]).
//! (`docs/architecture/menus.md`, "3D BUTTON").

use winit::keyboard::{Key, NamedKey, PhysicalKey};

use crate::music::PadControl;

/// One control of a [`Shortcut`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Control {
    /// A keyboard key by the name its layout gives it, upper case (`F9`, `3`, `CONTROL`), or
    /// by [`crate::keys::candidates`]'s name for the ones the game can use.
    Key(String),
    /// A pad button.
    Pad(PadControl),
}

impl Control {
    /// The key `key` names, `None` for one that cannot be bound: a dead or unknown key, the
    /// two that leave a page, and F11, which is the window's own.
    #[must_use]
    pub fn of_key(key: &Key) -> Option<Self> {
        if let Some(name) = crate::keys::name_for(key) {
            return Some(Self::Key(name.to_string()));
        }
        match key {
            Key::Named(
                NamedKey::Escape | NamedKey::BrowserBack | NamedKey::F11 | NamedKey::Super,
            ) => None,
            Key::Named(named) => Some(Self::Key(format!("{named:?}").to_uppercase())),
            Key::Character(text) if !text.trim().is_empty() => Some(Self::Key(text.to_uppercase())),
            _ => None,
        }
    }

    /// Reads one entry of a settings list: `key:F9`, `pad:RightThumb` or `pad:raw:300`.
    ///
    /// # Errors
    /// Says what is wrong with `text`.
    pub fn parse(text: &str) -> Result<Self, String> {
        if let Some(name) = text.strip_prefix("key:") {
            return if name.trim().is_empty() {
                Err(format!("{text:?} names no key"))
            } else {
                Ok(Self::Key(name.trim().to_uppercase()))
            };
        }
        match text.strip_prefix("pad:") {
            Some(name) => PadControl::parse(name).map(Self::Pad),
            None => Err(format!("{text:?} is neither key:NAME nor pad:NAME")),
        }
    }

    /// The entry [`Self::parse`] reads back.
    #[must_use]
    pub fn store(&self) -> String {
        match self {
            Self::Key(name) => format!("key:{name}"),
            Self::Pad(PadControl::Named(button)) => {
                format!("pad:{}", PadControl::describe(*button, 0))
            }
            Self::Pad(PadControl::Raw(code)) => format!("pad:raw:{code}"),
        }
    }

    /// What a menu row calls it.
    #[must_use]
    pub fn label(&self) -> String {
        use gilrs::Button as Pad;
        match self {
            Self::Key(name) => name.clone(),
            Self::Pad(PadControl::Raw(code)) => format!("BUTTON {code}"),
            Self::Pad(PadControl::Named(button)) => match button {
                Pad::LeftTrigger => "L1".into(),
                Pad::RightTrigger => "R1".into(),
                Pad::LeftTrigger2 => "L2".into(),
                Pad::RightTrigger2 => "R2".into(),
                Pad::LeftThumb => "L3".into(),
                Pad::RightThumb => "R3".into(),
                Pad::Mode => "HOME".into(),
                other => crate::pad::map_button(*other).map_or_else(
                    || PadControl::describe(*other, 0).to_uppercase(),
                    |button| button.to_string().to_uppercase(),
                ),
            },
        }
    }
}

/// The controls to hold together; empty is unbound.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Shortcut(Vec<Control>);

impl Shortcut {
    /// Reads a settings list. One entry that cannot be read leaves the whole shortcut unbound,
    /// since the rest of a combination would fire on fewer buttons than was asked for.
    ///
    /// # Errors
    /// Says what is wrong with the first entry that does not read.
    pub fn from_store(entries: &[String]) -> Result<Self, String> {
        entries
            .iter()
            .map(|entry| Control::parse(entry))
            .collect::<Result<_, _>>()
            .map(Self)
    }

    /// The list [`Self::from_store`] reads back.
    #[must_use]
    pub fn store(&self) -> Vec<String> {
        self.0.iter().map(Control::store).collect()
    }

    /// What a menu row shows, `None` when unbound.
    #[must_use]
    pub fn label(&self) -> Option<String> {
        (!self.0.is_empty()).then(|| {
            let words: Vec<String> = self.0.iter().map(Control::label).collect();
            words.join(" + ")
        })
    }

    /// The control, when there is just the one.
    #[must_use]
    pub fn is_only(&self) -> Option<&Control> {
        match self.0.as_slice() {
            [only] => Some(only),
            _ => None,
        }
    }
}

/// Where a control was pressed. A combination counts on one device only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Device {
    /// Any keyboard.
    Keyboard,
    /// A pad, by the backend's own number.
    Pad(usize),
    /// The gamepad Android reports as keys.
    Android,
}

/// What tells one held control from another on its device: a key's place on the board, since
/// the name it gives can change while it is down (Shift let go first), or the pad's button.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Place {
    Key(PhysicalKey),
    Pad(PadControl),
}

/// Follows what is held, says when the [`Shortcut`] is pressed, and reads a new one.
#[derive(Debug, Default)]
pub struct Tracker {
    shortcut: Shortcut,
    held: Vec<(Device, Place, Control)>,
    fired: bool,
    /// The controls pressed since a reading began, `None` while none is under way.
    reading: Option<Vec<(Device, Control)>>,
    read: Option<Shortcut>,
}

impl Tracker {
    /// Sets what [`Self::take_fired`] listens for.
    pub fn set(&mut self, shortcut: Shortcut) {
        self.shortcut = shortcut;
        self.fired = false;
    }

    /// What is bound.
    #[must_use]
    pub fn shortcut(&self) -> &Shortcut {
        &self.shortcut
    }

    /// Notes a key event; an auto-repeat is no press.
    pub fn key(&mut self, place: PhysicalKey, key: &Key, down: bool) {
        if !down {
            self.up(Device::Keyboard, &Place::Key(place));
        } else if let Some(control) = Control::of_key(key) {
            self.down(Device::Keyboard, Place::Key(place), control);
        }
    }

    /// Notes a pad event.
    pub fn pad(&mut self, device: Device, control: PadControl, down: bool) {
        if down {
            self.down(device, Place::Pad(control), Control::Pad(control));
        } else {
            self.up(device, &Place::Pad(control));
        }
    }

    fn down(&mut self, device: Device, place: Place, control: Control) {
        if self
            .held
            .iter()
            .any(|(d, p, _)| *d == device && *p == place)
        {
            return;
        }
        self.held.push((device, place, control.clone()));
        if let Some(reading) = &mut self.reading {
            reading.push((device, control));
            return;
        }
        let wanted = &self.shortcut.0;
        self.fired |= wanted.contains(&control)
            && wanted
                .iter()
                .all(|want| self.held.iter().any(|(d, _, c)| *d == device && c == want));
    }

    fn up(&mut self, device: Device, place: &Place) {
        let Some(at) = self
            .held
            .iter()
            .position(|(d, p, _)| *d == device && p == place)
        else {
            return;
        };
        let (_, _, control) = self.held.swap_remove(at);
        // The first control let go ends a reading: everything pressed for it is down by then.
        // One held since before it began (the button that opened it) ends nothing.
        if let Some(reading) = &self.reading
            && reading.contains(&(device, control))
        {
            self.read = Some(Shortcut(
                reading
                    .iter()
                    .filter(|(d, _)| *d == device)
                    .map(|(_, control)| control.clone())
                    .collect(),
            ));
            self.reading = None;
        }
    }

    /// Lets go of everything `device` holds, for a pad that was unplugged; `None` for every
    /// device, for a window that lost the focus.
    pub fn release(&mut self, device: Option<Device>) {
        let gone = |held: Device| device.is_none_or(|device| device == held);
        self.held.retain(|(held, _, _)| !gone(*held));
        if let Some(reading) = &mut self.reading {
            reading.retain(|(held, _)| !gone(*held));
        }
    }

    /// Whether the shortcut was pressed since the last call.
    pub fn take_fired(&mut self) -> bool {
        std::mem::take(&mut self.fired)
    }

    /// Starts reading a new shortcut: what is held together when the first control comes up.
    pub fn begin_reading(&mut self) {
        self.reading = Some(Vec::new());
        self.read = None;
        self.fired = false;
    }

    /// Ends a reading with nothing.
    pub fn stop_reading(&mut self) {
        self.reading = None;
        self.read = None;
    }

    /// Whether a reading is under way or its answer still waits.
    #[must_use]
    pub fn is_reading(&self) -> bool {
        self.reading.is_some() || self.read.is_some()
    }

    /// What was read, once.
    pub fn take_read(&mut self) -> Option<Shortcut> {
        self.read.take()
    }
}

#[cfg(test)]
mod tests;
