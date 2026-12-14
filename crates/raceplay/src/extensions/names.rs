//! A mod's manifest keys and the file a command names by one.

use oag_ext_abi::Command;

/// The keys of a mod's `[icons]`, `[shaders]`, `[effects]` and `[sounds]`, each in the
/// manifest's name order, which is the place the loaders give the file. A command names a
/// file by its key; [`Names::place`] is the only place that turns a key into a place.
#[derive(Debug, Clone, Default)]
pub(super) struct Names {
    pub(super) icons: Vec<String>,
    pub(super) shaders: Vec<String>,
    pub(super) effects: Vec<String>,
    pub(super) sounds: Vec<String>,
}

/// One manifest table a command names a file of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Table {
    Icons,
    Shaders,
    Effects,
    Sounds,
}

impl Table {
    pub(super) fn heading(self) -> &'static str {
        match self {
            Self::Icons => "[icons]",
            Self::Shaders => "[shaders]",
            Self::Effects => "[effects]",
            Self::Sounds => "[sounds]",
        }
    }
}

impl Names {
    pub(super) fn of(source: &super::Source) -> Self {
        let keys = |list: &[(String, String)]| list.iter().map(|(name, _)| name.clone()).collect();
        Self {
            icons: source.icons.iter().map(|icon| icon.name.clone()).collect(),
            shaders: keys(&source.shaders),
            effects: keys(&source.effects),
            sounds: keys(&source.sounds),
        }
    }

    pub(super) fn table(&self, table: Table) -> &[String] {
        match table {
            Table::Icons => &self.icons,
            Table::Shaders => &self.shaders,
            Table::Effects => &self.effects,
            Table::Sounds => &self.sounds,
        }
    }

    /// The place of `name` in `table`, in the manifest's name order.
    pub(super) fn place(&self, table: Table, name: &str) -> Option<u16> {
        let at = self.table(table).iter().position(|have| have == name)?;
        u16::try_from(at).ok()
    }

    /// The place of the effect `name`; `None` for a key the manifest lacks, which
    /// [`refusal`] faults before any command lands.
    pub(super) fn effect(&self, name: &str) -> Option<u16> {
        self.place(Table::Effects, name)
    }

    /// The place of the shader a draw names, if it names one.
    pub(super) fn shader(&self, name: Option<oag_ext_abi::ModName>) -> Option<u16> {
        self.place(Table::Shaders, name?.as_str())
    }
}

/// The file a command names in the sending mod's own tables.
pub(super) fn named(command: &Command) -> Option<(Table, &str)> {
    use oag_ext_abi::Warning;
    match command {
        Command::RaiseWarning {
            warning: Warning::Mod { icon, .. },
            ..
        } => Some((Table::Icons, icon.as_str())),
        Command::ScreenFill {
            shader: Some(shader),
            ..
        }
        | Command::DrawBeam {
            shader: Some(shader),
            ..
        }
        | Command::SetShaderParam { shader, .. } => Some((Table::Shaders, shader.as_str())),
        Command::FireModEffect { effect, .. }
        | Command::FireModEffectAhead { effect, .. }
        | Command::FireModEffectAt { effect, .. }
        | Command::StopModEffect { effect, .. } => Some((Table::Effects, effect.as_str())),
        Command::PlayModSound { sound, .. } => Some((Table::Sounds, sound.as_str())),
        _ => None,
    }
}
