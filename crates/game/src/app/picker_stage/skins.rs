//! The skin folder while Ship Select is up: a picture saved, added, removed or renamed is on the
//! row and on the craft about half a second later (`docs/gameplay/player-skins.md`,
//! "While Ship Select is up").

use oag_livery::user_skin::{self, Listing, UserSkin};
use oag_race::Mode;
use oag_title::player_skin::{PlayerSkins, is_player_skin};
use oag_ui_screens::picker::{Details, Kind};

use super::{LiveryAxis, PickerStage, PreviewSource};

/// Which of the player's pictures the race about to be run offers.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Offer {
    mode: Option<Mode>,
    /// Whether the title paints every craft itself in an Eliminator.
    painted: bool,
    /// The hull the circuit forces, where its pictures are its own.
    hull: Option<&'static str>,
}

impl Offer {
    /// What a `mode` race of `title` on the circuit's hull `circuit` offers.
    pub(crate) fn new(title: &oag_title::Title, mode: Mode, circuit: Option<&'static str>) -> Self {
        Self {
            mode: Some(mode),
            painted: oag_raceplay::mode_forces_skin(title.race, mode),
            hull: title
                .race
                .player_skins
                .and_then(|skins| skins.own_hull(circuit)),
        }
    }

    fn offers(&self, skin: &UserSkin) -> bool {
        self.mode
            .is_some_and(|mode| skin.flies(mode, self.painted, self.hull))
    }
}

/// Ticks between two looks at the folder.
const EVERY: u32 = 30;

/// One screen's watch: at most one look under way, and what the last one found.
#[derive(Default)]
pub(crate) struct Watch {
    ticks: u32,
    #[cfg(not(target_arch = "wasm32"))]
    scan: Option<oag_thread::Task<Listing>>,
    seen: Option<Listing>,
    /// The credit line with `%s` for the author, in the chosen language.
    by: String,
    /// The hull whose pictures the rows hold, for the credit line.
    hull: Option<&'static str>,
}

impl Watch {
    /// The listing of a look that has finished, starting the next one when it is due. Nothing
    /// is read on this thread.
    fn tick(
        &mut self,
        skins: &'static PlayerSkins,
        teams: impl Fn() -> Vec<String>,
    ) -> Option<Listing> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Some(scan) = &mut self.scan {
                if !scan.is_finished() {
                    return None;
                }
                let listing = scan.join().and_then(Result::ok);
                self.scan = None;
                return listing;
            }
            self.ticks += 1;
            if self.ticks >= EVERY {
                self.ticks = 0;
                let teams = teams();
                self.scan = Some(oag_thread::Task::spawn("skin-watch", move || {
                    let listing = user_skin::rescanned(&user_skin::roots(), skins, &teams);
                    user_skin::publish(listing.clone());
                    listing
                }));
            }
        }
        #[cfg(target_arch = "wasm32")]
        let _ = (skins, teams, &mut self.ticks);
        None
    }
}

/// `(id, label)` or `(id, entry)` rows of one entry's skin cycler.
type Rows = Vec<(String, String)>;

/// An entry's rows with the player's own skins replaced by `own`: the labelled variants and the
/// paints the preview reads, each the team's own first.
fn with_own(mut variants: Rows, mut paints: Rows, own: &[&UserSkin]) -> (Rows, Rows) {
    variants.retain(|(id, _)| !is_player_skin(id));
    paints.retain(|(id, _)| !is_player_skin(id));
    variants.extend(own.iter().map(|skin| (skin.id(), skin.label().to_string())));
    paints.extend(
        own.iter()
            .map(|skin| (skin.id(), user_skin::entry(&skin.path))),
    );
    (variants, paints)
}

/// The stamp of the skin `id` of `team`, when the listing holds it.
fn stamp_of<'a>(listing: &'a Listing, team: &str, id: &str) -> Option<&'a user_skin::Stamp> {
    let found = listing.get(team)?.iter().find(|skin| skin.id() == id)?;
    Some(&found.stamp)
}

impl PickerStage {
    /// One tick of the watch. The listing is returned for the screen's other half.
    pub(crate) fn watch_skins(
        &mut self,
        skins: Option<&'static PlayerSkins>,
        offer: Offer,
    ) -> Option<Listing> {
        let skins = skins?;
        if self.model.kind() != Kind::Ship || self.livery_axis != LiveryAxis::Skin {
            return None;
        }
        let entries = self.model.entries();
        let listing = self.skins.tick(skins, || {
            entries.iter().map(|entry| entry.id.clone()).collect()
        })?;
        self.apply_skins(&listing, offer);
        Some(listing)
    }

    /// Puts `listing` on the rows, and has the craft read again when the skin it wears changed.
    pub(crate) fn apply_skins(&mut self, listing: &Listing, offer: Offer) {
        if self.model.kind() != Kind::Ship || self.livery_axis != LiveryAxis::Skin {
            return;
        }
        let shown = self
            .model
            .selected()
            .map(|entry| entry.id.clone())
            .zip(self.model.variant().map(|(id, _)| id.clone()));
        if let (Some((team, id)), Some(before)) = (&shown, &self.skins.seen)
            && stamp_of(before, team, id) != stamp_of(listing, team, id)
        {
            self.reread = true;
        }
        // An Eliminator's row is fixed only while there is no picture to pick instead.
        let eliminator = offer.mode == Some(Mode::Eliminator);
        for index in 0..self.model.entries().len() {
            if self.model.fixed_at(index) && !eliminator {
                continue;
            }
            let entry = &self.model.entries()[index];
            let Details::Ship { variants, .. } = &entry.details else {
                continue;
            };
            let Some(PreviewSource::Ship { skins, .. }) = self.sources.get_mut(index) else {
                continue;
            };
            let own: Vec<&UserSkin> = listing
                .get(&entry.id)
                .into_iter()
                .flatten()
                .filter(|skin| offer.offers(skin))
                .collect();
            let (variants, paints) = with_own(variants.clone(), std::mem::take(skins), &own);
            *skins = paints;
            if eliminator {
                self.model.set_fixed(index, variants.len() <= 1);
            }
            self.model.set_variants(index, variants);
        }
        self.skins.seen = Some(listing.clone());
        self.skins.hull = offer.hull;
        self.credit(listing);
    }

    /// Sets the words of the credit line and credits the skins of `listing`.
    pub(crate) fn credit_skins(&mut self, by: &str, listing: &Listing, offer: Offer) {
        self.skins.by = by.to_string();
        self.skins.hull = offer.hull;
        self.credit(listing);
    }

    fn credit(&mut self, listing: &Listing) {
        let credits = listing
            .iter()
            .flat_map(|(team, skins)| {
                skins
                    .iter()
                    .filter(|skin| skin.hull == self.skins.hull)
                    .filter_map(|skin| {
                        let author = skin.info.author.as_deref()?;
                        Some((
                            team.clone(),
                            skin.id(),
                            self.skins.by.replacen("%s", author, 1),
                        ))
                    })
            })
            .collect();
        self.model.set_credits(credits);
    }
}

#[cfg(test)]
mod tests;
