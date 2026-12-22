//! A team that carries more than one selectable directory, on either of the
//! two measured shapes - see [`TeamVariants`] and [`GuestRoster`].
//!
//! Split out of [`super`] under this project's 1,000-line ceiling
//! (`scripts/check-file-size.py`) - a move, with no behaviour change.

use super::{RaceDefaults, ShipPaths, ZoneCraft};

/// When a title's own team list offers its [`GuestRoster`]'s teams
/// (`docs/formats/2048-dlc.md`, "The HD craft in Racebox").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuestOffer {
    /// Always: they are the title's own data (Omega's 2048-era five).
    Always,
    /// Once one of the title's downloadable packages is mounted: 2048's twelve HD teams,
    /// whose hulls the base package ships whether or not the player has a pack.
    WithAnAddOn,
}

/// A second roster a title carries besides its own - team identities
/// reshipped from another title's package, verbatim, under one directory of
/// this title's own. See [`RaceDefaults::guest_roster`].
///
/// **Answers a different question from [`TeamVariants`].** That type says how
/// a suffix joins a team's own id; this one says *which directory* a team's
/// roster lives under at all - and Wipeout 2048's two rosters disagree on
/// both: its own five keep the ship model and the tuning in two different
/// trees ([`RaceDefaults::ship_dir`]/[`RaceDefaults::handling_dir`]) with a
/// `Subdirectory` join, while its twelve HD-derived teams keep both in one
/// tree with a `Suffix` join - the same scheme
/// [`oag_hd::race::TEAM_VARIANTS`](https://github.com/topaxi/OpenAntiGrav/blob/main/crates/hd/src/race.rs)
/// carries, confirmed to resolve identically under 2048's own tree. Folding
/// the two questions into one struct would be the single-example
/// generalisation [ADR-0009] warns against - this crate does not depend on
/// `oag-hd` to reuse its table by reference, so 2048's own copy is a
/// duplicate, measured against 2048's own manifest like every other table in
/// its title package.
///
/// [ADR-0009]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/architecture/adr/0009-multi-game-fanout.md
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuestRoster {
    /// Where the guest roster's ship model *and* tuning both live - one
    /// directory, unlike [`RaceDefaults::ship_dir`]/[`RaceDefaults::handling_dir`],
    /// which can differ for a title's *own* roster.
    pub dir: &'static str,
    /// Where the guest roster's **tuning** lives when it is not beside the
    /// model: `None` for 2048's HD-derived twelve (one tree, [`Self::dir`]),
    /// `Some` for the 2048-era craft Omega carries, whose
    /// `handlingstats.xml` sit one tree away from their models, as 2048's own
    /// five do ([`RaceDefaults::handling_dir`]).
    pub handling_dir: Option<&'static str>,
    /// The team ids, their variant suffixes and how they join.
    pub variants: &'static TeamVariants,
    /// The craft this roster's teams fly in Zone, in place of
    /// [`RaceDefaults::zone_craft`], which is the title's own roster's.
    pub zone_craft: ZoneCraft,
    /// The title whose roster this reships, by [`crate::Title::name`]. A race
    /// a two-title race that wants that title's craft and has no source for it falls back
    /// to a title carrying this roster.
    pub reships: &'static str,
    /// The CRAFT TITLE entry's own name when [`Self::reships`] is *also*
    /// mounted as a title of its own: `Some` for a roster that is a distinct
    /// copy (Omega's re-textured 2048 craft, with their own models and
    /// tuning) so both entries are offered and each loads its own source;
    /// `None` for a roster that is the very same data (2048's HD twelve),
    /// where a real source of the reshipped title simply wins.
    pub alongside_label: Option<&'static str>,
    /// When this title's own team list offers these teams as teams of their own, each
    /// flying one of [`Self::variants`]' craft.
    pub offer: GuestOffer,
    /// The speed classes this roster's teams author, slowest first, as their
    /// `handlingstats.xml` files spell them; `None` where the roster's files
    /// have not been read. 2048's HD-derived twelve author four where its own
    /// five author five.
    pub speed_classes: Option<&'static [&'static str]>,
    /// Whether a race's grid stays on the player's side of this roster: a pick
    /// from this roster races only its teams, any other pick every team
    /// outside it. `None` draws from every declared team.
    pub grid_split: Option<GridSplit>,
    /// Where the claim came from.
    pub origin: crate::effects::Origin,
}

/// [`GuestRoster::grid_split`]'s data
/// (`docs/gameplay/2048-grid-field.md`). An event that authors its own grid
/// overrides the draw either way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridSplit {
    /// The craft suffixes a drawn opponent takes where its roster is numbered
    /// (every variant has a suffix, so a bare team names no craft). The draw
    /// flies every other team once before any team repeats, and a repeating
    /// team takes a craft it has not flown: chosen, not measured.
    pub numbered_craft: &'static [&'static str],
    /// The craft suffix of this roster's prototype ships, which a race may field on one
    /// opponent where this project's driver flies (`Options::ai_prototypes`); `None` for a
    /// roster with none.
    pub prototype_craft: Option<&'static str>,
    /// The teams of this roster whose prototype is never drawn: this project's driver cannot
    /// get it round a circuit.
    pub prototypes_not_drawn: &'static [&'static str],
    /// Where the claim that the grid splits came from.
    pub origin: crate::effects::Origin,
}

/// A team that carries more than one selectable directory - see
/// [`RaceDefaults::team_variants`].
///
/// **Two measured shapes, not one imagined in advance**: 2048's own roster
/// (a *numbered* level - fighter/agility/speed/prototype under
/// `<team>\<1..4>`) and HD/Fury's twelve (a *suffixed* one - classic HD,
/// Fury's concept reskin and Fury's nitro reskin as `<team>`, `<team>_c1`,
/// `<team>_n1`). [`VariantJoin`] is what keeps the second measurement from
/// forcing the first title's shape onto it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TeamVariants {
    /// The base team ids this applies to - every other team on the title
    /// resolves with no second directory at all.
    pub teams: &'static [&'static str],
    /// Every selectable directory, in document order - what to append to a
    /// team's own id, and what to call the result to a player.
    pub variants: &'static [TeamVariant],
    /// How a variant's suffix combines with a team's own id. See
    /// [`VariantJoin`].
    pub join: VariantJoin,
    /// Whether every opponent flies the **player's exact variant** (its own
    /// team's directory and handling file in that variant): player on `_c1`,
    /// all opponents on `_c1`. `false` leaves the id the roster drew. HD/Fury
    /// is `true`, from the executable read statically (`Ship_Construct`
    /// `0x000ddd58`, the AI spawner `0x00058e38`: the AI flies the player's
    /// variant class), confidence 55, a live RPCS3 check still open - see
    /// `docs/ghidra/functions/ps3-hdfury-eu/opponent-handling.md`.
    pub opponents_match_player_variant: bool,
}

impl TeamVariants {
    /// The base team and the variant suffix of a combined id, `None` when
    /// `combined` is not one of this table's own ids.
    ///
    /// Reuses [`VariantJoin::combine`], like [`Self::recognizes`], and prefers
    /// the longest suffix so an empty one only matches a bare team.
    #[must_use]
    pub fn split(&self, combined: &str) -> Option<(&'static str, &'static str)> {
        self.split_on(combined, |built, want| built == want)
    }

    /// [`Self::split`] compared case-insensitively, on the same table with the same
    /// longest-suffix rule - so the two cannot disagree about which team an id
    /// belongs to, only about the case the id was handed in as.
    ///
    /// Case-insensitive like [`crate::team::identity_of`]: an id can reach a lookup
    /// spelled differently from the table that authored it.
    #[must_use]
    pub fn split_ignore_case(&self, combined: &str) -> Option<(&'static str, &'static str)> {
        self.split_on(combined, |built, want| built.eq_ignore_ascii_case(want))
    }

    /// The rule both spellings share, and the only place it is written: combine
    /// every team with every suffix and keep the longest match.
    ///
    /// A team `combined` does not begin with is skipped before anything is built.
    /// `combine` allocates, and a caller that asks over a whole roster - a menu or
    /// picker draw, once per slot - would otherwise pay one `String` per
    /// (team x variant) pair for matches that cannot exist.
    fn split_on(
        &self,
        combined: &str,
        same: impl Fn(&str, &str) -> bool,
    ) -> Option<(&'static str, &'static str)> {
        let mut best: Option<(&'static str, &'static str)> = None;
        for team in self.teams {
            if !combined
                .get(..team.len())
                .is_some_and(|head| same(head, team))
            {
                continue;
            }
            for variant in self.variants {
                if same(&self.join.combine(team, variant.suffix), combined)
                    && best.is_none_or(|(_, s)| variant.suffix.len() > s.len())
                {
                    best = Some((team, variant.suffix));
                }
            }
        }
        best
    }

    /// Whether `combined` is one of this table's own combined ids - some team
    /// of [`Self::teams`] joined with one of [`Self::variants`]' own
    /// suffixes, [`Self::join`]'s rule.
    ///
    /// Reuses [`VariantJoin::combine`] rather than parsing a suffix back out
    /// of `combined`, so this can never disagree with what actually built the
    /// id in the first place - by construction, not by keeping two rules in
    /// step by hand - asked through [`Self::split`], the one place the rule is written.
    #[must_use]
    pub fn recognizes(&self, combined: &str) -> bool {
        self.split(combined).is_some()
    }
}

/// One of a team's selectable directories.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TeamVariant {
    /// What [`VariantJoin`] appends to the team's own id. Empty for "the
    /// team's own directory, unsuffixed" - HD/Fury's classic skin is exactly
    /// that, not a fourth thing beside the two reskins.
    pub suffix: &'static str,
    /// What to call it to a player.
    pub label: &'static str,
}

/// How [`TeamVariant::suffix`] combines with a team's own id.
///
/// A join rule rather than a single format string because the two titles
/// measured disagree about more than the labels: 2048's numbered level is a
/// **new path segment** (`feisar2048\3`, the id two levels deep, recovered
/// and named in `oag_2048::race`'s own docs); HD/Fury's reskin is a
/// **suffix on the same segment** (`auricom_c1`, one directory, a longer
/// name). Folding both into one join would make one of the two titles the
/// example the type was designed from - the same failure [ADR-0009] names.
///
/// [ADR-0009]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/architecture/adr/0009-multi-game-fanout.md
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VariantJoin {
    /// `<team>\<suffix>` - 2048's native roster.
    Subdirectory,
    /// `<team><suffix>` - HD/Fury's roster, `suffix` already carrying
    /// whatever separator it needs (`_c1`, not `c1`).
    Suffix,
}

impl VariantJoin {
    /// Combines a team's own id with one of its variants.
    #[must_use]
    pub fn combine(self, team: &str, suffix: &str) -> String {
        match self {
            Self::Subdirectory if suffix.is_empty() => team.to_string(),
            Self::Subdirectory => format!(r"{team}\{suffix}"),
            Self::Suffix => format!("{team}{suffix}"),
        }
    }
}

/// What separates a [`TeamVariant::suffix`] from a livery folder in a stored variant id.
pub const LIVERY_SEPARATOR: char = '@';

/// A stored variant id split into the [`TeamVariant::suffix`] it races out of and the livery
/// folder it wears there, when it names one: `"_c1@livery4"` is `("_c1", Some("livery4"))`, a
/// plain `"_c1"` is `("_c1", None)`.
///
/// Wipeout HD/Fury's and Omega's `PI_TeamModel`s pair a hull directory with a `texturelocation`
/// (`SKIN1` is `Feisar` in `livery2`), so a model is a directory plus a livery. The plain suffix
/// keeps the directory's own livery, so ids stored before liveries were a choice still read.
#[must_use]
pub fn split_livery(id: &str) -> (&str, Option<&str>) {
    match id.split_once(LIVERY_SEPARATOR) {
        Some((suffix, livery)) if !livery.is_empty() => (suffix, Some(livery)),
        Some((suffix, _)) => (suffix, None),
        None => (id, None),
    }
}

/// The stored variant id of `suffix` worn in `livery`, [`split_livery`]'s inverse.
#[must_use]
pub fn livery_variant(suffix: &str, livery: Option<&str>) -> String {
    match livery {
        Some(livery) => format!("{suffix}{LIVERY_SEPARATOR}{livery}"),
        None => suffix.to_string(),
    }
}

/// A team's own alternate hull **file**, inside its own directory - see
/// [`RaceDefaults::hull_variants`].
///
/// **Not a [`TeamVariant`].** That type's `suffix` combines into a *new team
/// identity* - a second directory carrying its own tuning, its own string-table
/// entry, everything [`TeamVariants::recognizes`] and [`VariantJoin::combine`]
/// exist for. A [`HullVariant`]'s `stem` does none of that: the team stays
/// exactly who it was, at exactly the directory it always resolved to, and
/// only the hull *file* inside it changes - `Ship.vex` for `extra.vex`, both
/// siblings of the same `handlingstats.xml`. Reusing [`TeamVariant`] for this
/// would make `combine`'s return value a lie for every other lookup a race
/// makes off a team id (handling stats, the string-table label, the roster
/// membership check `teams_for_slots` runs).
///
/// **Measured against Pulse's own `Data\Plugins\PI001\Definition.xml`,
/// disc-shipped, not a DLC pack's**: every one of its eight base teams
/// declares `PI_TeamModel name="Normal"` (`Ship.vex`, plus two nested
/// `PI_ModelSkin`s that are a texture swap on this same hull - see
/// `oag_texture::ship_skin` - not a second one) and `PI_TeamModel
/// name="Concept"` (`Values location="extra"`), each `Unlock`-gated. Confirmed
/// against the archive: `extra.vex` resolves for all eight.
/// The Pulse variant check reproduces both counts and
/// the file list without printing the `Unlock` loyalty numbers themselves,
/// which are shipped tuning data.
///
/// **A third declared model, `PI_TeamModel name="Zone"` (`Values
/// location="zone01"`), is deliberately not one of [`RaceDefaults::hull_variants`]'s
/// entries.** `Data\Ships\<Team>\zone01.vex` really does exist for all eight
/// teams, but it is not what a Zone race loads: that is `Zone.vex`, reached
/// through a recovered selector
/// (`docs/ghidra/functions/psp-pulse-usa/zone-mode.md`), and the two files
/// are not identical. What `zone01.vex` is for is not established, so
/// offering it here would be authoring a stand-in for something the disc
/// already specifies differently - the rule `CLAUDE.md`'s "never invent what
/// the assets already author" section states outright. Left as an open
/// question on the handover thread instead.
///
/// **There is no save or progression system in this project**, so `Unlock`'s
/// `loyalty` thresholds cannot be modelled - the same gap
/// [`TeamVariant`]/[`GuestRoster`] already leave for HD's and 2048's own
/// reskins. Every variant is offered unconditionally, chosen rather than
/// measured.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HullVariant {
    /// The file stem inside the team's own directory, always spelled out -
    /// `"Ship"` for the title's own baseline hull, or the `PI_TeamModel`'s
    /// own `location` otherwise (`"extra"` for Pulse's Concept). Unlike
    /// [`TeamVariant::suffix`], never empty: there is no identity to combine
    /// into, so there is nothing for an empty string to mean here.
    pub stem: &'static str,
    /// What to call it to a player. Not shipped text - `PI_TeamModel`'s own
    /// `name` attribute, the same convention [`TeamVariant::label`] follows
    /// for HD's "Fury Concept"/"Fury Nitro".
    pub label: &'static str,
}

impl RaceDefaults {
    /// The directory `circuit`'s `.pob` effects are read from: the first
    /// [`Self::effect_dir_by_circuit`] prefix `circuit` starts with (either
    /// slash, any case), else [`Self::effect_dir`].
    #[must_use]
    pub fn effect_dir_for(&self, circuit: &str) -> &'static str {
        let norm = |s: &str| s.replace('/', "\\").to_ascii_lowercase();
        let circuit = norm(circuit);
        self.effect_dir_by_circuit
            .iter()
            .find(|(prefix, _)| circuit.starts_with(&norm(prefix)))
            .map_or(self.effect_dir, |&(_, dir)| dir)
    }

    /// The hull stem a circuit of `PI_Track` type `kind` forces on every craft
    /// that races it, from [`Self::hull_by_track_type`] (case-insensitive, as the
    /// original compares the attribute). `None` leaves the title's own hull.
    #[must_use]
    pub fn hull_for_track_type(&self, kind: &str) -> Option<&'static str> {
        self.hull_by_track_type
            .iter()
            .find(|(declared, _)| declared.eq_ignore_ascii_case(kind))
            .map(|&(_, stem)| stem)
    }

    /// Which [`TeamVariants`] table a **bare** team id is offered variants
    /// from - this title's own [`Self::team_variants`], or
    /// [`Self::guest_roster`]'s, in that order. `None` when neither
    /// recognises it.
    ///
    /// Bare because this is what the menu layer has *before* combining a
    /// pick with a variant - see `oag_game`'s `session::menus::variant_choices`.
    #[must_use]
    pub fn team_variants_for(&self, team: &str) -> Option<&'static TeamVariants> {
        if self
            .team_variants
            .is_some_and(|variants| variants.teams.contains(&team))
        {
            return self.team_variants;
        }
        self.guest_roster
            .filter(|guest| guest.variants.teams.contains(&team))
            .map(|guest| guest.variants)
    }

    /// Whether `id`, bare or combined, is a guest team the title offers only with a
    /// downloadable package: one that must stay off its host pages, demo and campaigns.
    #[must_use]
    pub fn is_pack_guest(&self, id: &str) -> bool {
        self.guest_roster
            .filter(|guest| guest.offer == GuestOffer::WithAnAddOn)
            .is_some_and(|guest| {
                guest.variants.teams.contains(&id) || guest.variants.split(id).is_some()
            })
    }

    /// The **team** an **already-combined** id stands for, `None` when it is not
    /// one of this title's own ids.
    ///
    /// A variant is a directory, not a team: every HD-era team declares one
    /// `PI_Team` with its reskins as `PI_TeamModel` rows, so `Assegai_c1` is an
    /// Assegai race and `Feisar2048\3` a Feisar2048 race. Loyalty rows are keyed
    /// by the team (`docs/architecture/persistence.md`, "Loyalty"), so this is what
    /// keeps a race flown out of a reskin crediting the row that reskin's own
    /// `<Unlock>` asks for - Feisar's `SKIN1` needs Feisar loyalty 4000
    /// (`docs/formats/race-setup.md`, "HD-era model unlocks"): keyed by the
    /// directory, a concept-skin race would never move the total its own skin
    /// gate reads.
    ///
    /// Case-insensitive like [`crate::team::identity_of`], and preferring the longest
    /// suffix so an empty one only matches a bare team. Both tables are asked
    /// through [`TeamVariants::split_ignore_case`], the one place that rule is
    /// written, so `base_team` and a `split` of the same table can never name a
    /// different team for the same id.
    ///
    /// The livery half (`"Assegai_c1@livery4"`) names a folder, not a variant, so it
    /// is dropped through [`split_livery`] before the split: a caller holding the id
    /// verbatim - an authored `grid_teams` row copied straight into a slot - still
    /// resolves the team rather than printing the directory.
    #[must_use]
    pub fn base_team(&self, combined: &str) -> Option<&'static str> {
        let (combined, _) = split_livery(combined.trim());
        let tables = [
            self.team_variants,
            self.guest_roster.map(|guest| guest.variants),
        ];
        let mut best: Option<(&'static str, usize)> = None;
        for variants in tables.into_iter().flatten() {
            match variants.split_ignore_case(combined) {
                Some((team, suffix)) if best.is_none_or(|(_, len)| suffix.len() > len) => {
                    best = Some((team, suffix.len()));
                }
                _ => {}
            }
        }
        best.map(|(team, _)| team)
    }

    /// The speed classes a **bare** team id's `handlingstats.xml` authors:
    /// [`GuestRoster::speed_classes`] for a guest team, this title's own
    /// ladder ([`Self::speed_classes`]) for every other. `None` where that
    /// ladder is unread.
    #[must_use]
    pub fn team_classes(&self, team: &str) -> Option<&'static [&'static str]> {
        match self
            .guest_roster
            .filter(|guest| guest.variants.teams.contains(&team))
        {
            Some(guest) => guest.speed_classes,
            None => self.speed_classes.map(|ladder| ladder.names),
        }
    }

    /// Whether `team` can race `class`: `Some(false)` when its ladder is read
    /// and does not name the class, `None` when it is unread.
    ///
    /// A two-title race page hides a team that answers `Some(false)` - **chosen, not
    /// measured** (the class row is shared with every other page, so the
    /// team row, which a two-title race page already re-supplies when the craft title
    /// moves, is the one that narrows). An unread ladder hides nothing: the
    /// load names what the files do carry.
    #[must_use]
    pub fn team_races_class(&self, team: &str, class: &str) -> Option<bool> {
        self.team_classes(team)
            .map(|names| names.iter().any(|n| n.eq_ignore_ascii_case(class)))
    }

    /// Whether this title has a variant axis at all, for *any* team.
    ///
    /// **Wipeout Pure authors none of the three sources below, on any team,
    /// ever - measured against its own `Definition.xml`, zero `PI_TeamModel`
    /// occurrences.** Wipeout Pulse was believed to be the same until
    /// [`Self::hull_variants`] was measured: it authors no
    /// [`Self::team_variants`] and no [`Self::guest_roster`], but does author
    /// a real, disc-shipped `PI_TeamModel`/`PI_ModelSkin` axis, on every base
    /// team - see [`HullVariant`]'s own doc comment for the evidence. So this
    /// is a three-way disjunction rather than the two-way one it was: not
    /// "exists but happens to be empty for the team currently held", true
    /// three sources, checked in one place so a caller adding a fourth cannot
    /// miss one of the earlier three the way this one was missed at first.
    /// This is what lets `oag_game` drop the RACE page's VARIANT row entirely
    /// on Pure - and only Pure - rather than draw it permanently unusable:
    /// see `oag_game`'s `boot::shell_definition`.
    #[must_use]
    pub fn has_team_variants(&self) -> bool {
        self.team_variants.is_some() || self.guest_roster.is_some() || self.hull_variants.is_some()
    }

    /// The join that turns a **bare** team id and one of its variants' suffixes
    /// into a race id: [`TeamVariants::join`] of the table that offers
    /// variants for `team`, [`VariantJoin::Suffix`] (a plain append, which an
    /// empty suffix leaves alone) for a team that has none.
    #[must_use]
    pub fn join_for(&self, team: &str) -> VariantJoin {
        self.team_variants_for(team)
            .map_or(VariantJoin::Suffix, |variants| variants.join)
    }

    /// Whether a **bare** team id names no craft of its own: it is offered
    /// variants and every one of them has a suffix, so only a combined id
    /// (`Feisar2048\3`) is a directory a race can load. A pool of bare team
    /// ids drawn for the grid leaves these out - nothing chose which of their
    /// craft an opponent flies.
    #[must_use]
    pub fn names_no_craft(&self, team: &str) -> bool {
        self.team_variants_for(team).is_some_and(|variants| {
            variants
                .variants
                .iter()
                .all(|variant| !variant.suffix.is_empty())
        })
    }

    /// Which directory an **already-combined** team id's guest roster lives
    /// under, if it is one - the fact [`Self::ships_for`] and
    /// [`Self::handling_dir_for`] both key off.
    fn guest_for(&self, team: &str) -> Option<&'static GuestRoster> {
        self.guest_roster
            .filter(|guest| guest.variants.recognizes(team))
    }

    /// Where an **already-combined** team id's ship model resolves - this
    /// title's own [`Self::ship_dir`], or [`Self::guest_roster`]'s single
    /// directory when `team` is one of its own combined ids.
    ///
    /// Combined because this is all `oag_raceplay::load` has by the time it
    /// asks - the bare/combined split only exists transiently in the menu
    /// layer, see [`Self::team_variants_for`].
    #[must_use]
    pub fn ships_for(&self, team: &str) -> ShipPaths {
        ShipPaths {
            dir: self
                .guest_for(team)
                .map_or(self.ship_dir, |guest| guest.dir),
            hull: self.ship_hull,
            zone: self.zone_craft_for(team),
            detonator: self.detonator.and_then(|detonator| detonator.craft),
            boost: self.boost,
        }
    }

    /// The craft `team`, bare or combined, flies in Zone: its roster's.
    #[must_use]
    pub fn zone_craft_for(&self, team: &str) -> ZoneCraft {
        self.guest_roster
            .filter(|guest| {
                let ids = guest.variants.teams;
                ids.iter().any(|id| id.eq_ignore_ascii_case(team))
                    || guest.variants.recognizes(team)
            })
            .map_or(self.zone_craft, |guest| guest.zone_craft)
    }

    /// [`Self::ships_for`]'s sibling for [`Self::handling_dir`].
    #[must_use]
    pub fn handling_dir_for(&self, team: &str) -> &'static str {
        self.guest_for(team).map_or(self.handling_dir, |guest| {
            guest.handling_dir.unwrap_or(guest.dir)
        })
    }
}
