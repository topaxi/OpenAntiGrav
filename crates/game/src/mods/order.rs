//! Which mod wins where two set one thing: the load order, the first of it first
//! (`docs/tools/mods.md`, "Mod order").

use std::cmp::Reverse;

/// A texture pack's release date as the order reads it: `None` for a mod that is no pack,
/// `Some(None)` for a pack whose name carries no date.
pub type PackDate = Option<Option<(u32, u32, u32)>>;

/// Puts `mods`, in search order, into load order.
///
/// The texture packs trade places among the places packs hold, the newest dated first and the
/// undated last. Then the mods `chosen` names, in that order, trade places among the places
/// those mods hold. So a mod the player never ordered stays where it would be, and an id of
/// `chosen` that no mod has does nothing.
pub fn arrange<T>(
    mods: &mut Vec<T>,
    id: fn(&T) -> &str,
    pack_date: fn(&T) -> PackDate,
    chosen: &[String],
) {
    in_place(mods, |m| pack_date(m).map(Reverse));
    in_place(mods, |m| chosen.iter().position(|held| held == id(m)));
}

/// Sorts the items `key` answers for, by it, among the places they hold.
fn in_place<T, K: Ord>(items: &mut Vec<T>, key: impl Fn(&T) -> Option<K>) {
    let mut slots: Vec<Option<T>> = items.drain(..).map(Some).collect();
    let mut picked: Vec<(K, usize)> = slots
        .iter()
        .enumerate()
        .filter_map(|(at, item)| key(item.as_ref()?).map(|key| (key, at)))
        .collect();
    let places: Vec<usize> = picked.iter().map(|(_, at)| *at).collect();
    picked.sort_by(|a, b| a.0.cmp(&b.0));
    let moved: Vec<Option<T>> = picked.iter().map(|(_, at)| slots[*at].take()).collect();
    for (place, item) in places.into_iter().zip(moved) {
        slots[place] = item;
    }
    items.extend(slots.into_iter().flatten());
}

/// `ids` with `id` at the 1-based `place`, clamped to the list; `None` when `id` is not one of
/// them or is there already.
#[must_use]
pub fn moved(ids: &[String], id: &str, place: usize) -> Option<Vec<String>> {
    let from = ids.iter().position(|held| held == id)?;
    let to = place.clamp(1, ids.len()) - 1;
    if from == to {
        return None;
    }
    let mut ids = ids.to_vec();
    let id = ids.remove(from);
    ids.insert(to, id);
    Some(ids)
}

#[cfg(test)]
mod tests;
