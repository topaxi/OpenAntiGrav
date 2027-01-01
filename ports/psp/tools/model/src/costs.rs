//! What each kind of work costs, read from `costs.txt`.

macro_rules! costs {
    ($($name:ident),* $(,)?) => {
        #[derive(Clone, Copy, Default)]
        pub struct Costs { $(pub $name: f64),* }

        impl Costs {
            const NAMES: &[&str] = &[$(stringify!($name)),*];

            /// Whether `name` is a cost, which it then sets.
            pub fn set(&mut self, name: &str, value: f64) -> bool {
                match name {
                    $(stringify!($name) => self.$name = value,)*
                    _ => return false,
                }
                true
            }
        }
    };
}

costs!(
    instruction_miss,
    data_miss,
    write_back,
    instruction,
    taken_branch,
    load_use,
    multiply,
    divide,
    float_op,
    float_compare,
    float_divide,
    vector,
    uncached,
    sync,
    system_call,
    sound_grain,
    clock,
    graphics,
);

impl Costs {
    /// Reads `name = number` lines; every cost has to be there once.
    pub fn read(text: &str) -> Result<Self, String> {
        let mut costs = Self::default();
        let mut left: Vec<&str> = Self::NAMES.to_vec();
        for line in text.lines().map(str::trim) {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (name, value) = line.split_once('=').ok_or(format!("no `=`: {line}"))?;
            let name = name.trim();
            let value = value
                .trim()
                .parse()
                .map_err(|_| format!("no number: {line}"))?;
            let at = left.iter().position(|n| *n == name);
            left.remove(at.ok_or(format!("unknown or twice: {name}"))?);
            costs.set(name, value);
        }
        if left.is_empty() {
            Ok(costs)
        } else {
            Err(format!("missing: {}", left.join(", ")))
        }
    }

    /// Cycles from one blank of the screen to the next.
    pub fn blank(&self) -> f64 {
        self.clock * 1e6 / 59.94
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_beside_the_program_is_complete() {
        let costs = Costs::read(include_str!("../costs.txt")).unwrap();
        assert_eq!((costs.instruction, costs.clock), (1.0, 333.0));
    }

    #[test]
    fn a_missing_and_an_unknown_cost_are_refused() {
        assert!(Costs::read("clock = 333").is_err());
        assert!(Costs::read("clocks = 333").is_err());
    }
}
