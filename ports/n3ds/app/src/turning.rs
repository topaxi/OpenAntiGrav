//! The model turning on a selection page, read when the page's selection changes. The one
//! before is freed first, once the GPU is through with it: the linear heap has no room for two.

use crate::gpu;
use crate::ship::Ship;

/// Frames a model's memory is kept after it was last drawn.
const HELD: u8 = 2;

#[derive(Default)]
pub struct Turning {
    /// What the model below was read for, whether or not it read.
    shown: String,
    ship: Option<Ship>,
    /// Models no longer shown, held while the GPU may still read them.
    retired: Vec<(u8, Ship)>,
}

impl Turning {
    /// One frame.
    pub fn tick(&mut self) {
        self.retired.retain_mut(|(left, _)| {
            *left = left.saturating_sub(1);
            *left > 0
        });
    }

    /// Reads what `ship` gives for `key` when that is not what is shown. Returns the loader's
    /// lines.
    pub fn show(
        &mut self,
        key: &str,
        screen: &mut gpu::Gpu,
        ship: impl FnOnce() -> Result<Option<Ship>, String>,
    ) -> Vec<String> {
        if self.shown == key {
            return Vec::new();
        }
        self.shown = key.to_string();
        screen.settle();
        self.ship = None;
        self.retired.clear();
        let started = std::time::Instant::now();
        match ship() {
            Ok(ship) => {
                let read = ship.is_some();
                self.ship = ship;
                if read {
                    vec![format!(
                        "{key}'s model read in {} ms",
                        started.elapsed().as_millis()
                    )]
                } else {
                    Vec::new()
                }
            }
            // A data folder made before the models were converted shows the page without one.
            Err(error) => vec![error],
        }
    }

    pub fn ship(&mut self) -> Option<&mut Ship> {
        self.ship.as_mut()
    }

    /// Lets go of the model once the GPU is through with it.
    pub fn leave(&mut self) {
        self.shown.clear();
        if let Some(ship) = self.ship.take() {
            self.retired.push((HELD, ship));
        }
    }
}
