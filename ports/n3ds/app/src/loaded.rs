//! The race in memory, which the menu does without: loaded as one starts and let go as the
//! menu opens over it. Only the functions here let go of pictures the chip may still be
//! reading, and each waits for it first ([`gpu::Gpu::loading`]).

use crate::gpu;
use crate::session::Session;
use crate::world::{World, load_world};

pub(crate) struct Loaded {
    pub(crate) session: Session,
    pub(crate) world: World,
}

/// Loads the pictures of `session`'s race into what the one before leaves, gone first.
pub(crate) fn load(
    screen: &mut gpu::Gpu,
    race: &mut Option<Loaded>,
    session: Session,
) -> Result<(), String> {
    screen.loading(|| {
        *race = None;
        let world = load_world(&session)?;
        *race = Some(Loaded { session, world });
        Ok(())
    })
}

/// The same race's pictures, dropped and read again: a test file's way to see that all of
/// them are given back.
pub(crate) fn reload(screen: &mut gpu::Gpu, race: &mut Option<Loaded>) -> Result<(), String> {
    screen.loading(|| {
        let Some(Loaded { session, world }) = race.take() else {
            return Ok(());
        };
        drop(world);
        let world = load_world(&session)?;
        *race = Some(Loaded { session, world });
        Ok(())
    })
}

/// Gives all of the race's memory back.
pub(crate) fn release(screen: &mut gpu::Gpu, race: &mut Option<Loaded>) {
    screen.loading(|| *race = None);
}
