//! What [`super::load_one`] decodes a cue into: its waveforms, the timelines and programs its
//! list walks into for each view, and a contact cue's blocks of variables.

use std::collections::BTreeMap;

use oag_formats::sblk;

use super::super::hashed_cues::{self, View};
use super::super::layers::{self, Program, Timeline};
use super::super::{BankName, Cue, CueTables};
use super::{Loaded, NoSuchCue, Reading, load_cue_record_with, load_named_cue, load_track_cue};

/// What building a cue's timeline came to: none worth having, or a failure that
/// leaves the flat pick in place.
pub(super) type TimelineResult = anyhow::Result<Option<Variants>>;

/// A cue's timelines, and the player's own version where the title hands the
/// cue's list a different perspective for the player's craft.
pub(super) struct Variants {
    pub(super) anyone: Vec<Timeline>,
    pub(super) player: Option<Vec<Timeline>>,
    pub(super) cockpit: Option<Vec<Timeline>>,
}

/// HD's contact cues' timelines, by cue and by the block of cue variables the list is handed.
pub(super) type ContactTimelines = BTreeMap<(Cue, [i8; 4]), Vec<Timeline>>;

/// What [`load_cue`] decoded: the waveforms and the ways the cue plays.
pub(super) struct Decoded {
    pub(super) loaded: Loaded,
    pub(super) skipped: usize,
    pub(super) timeline: TimelineResult,
    pub(super) program: anyhow::Result<Option<Program>>,
    pub(super) others_program: anyhow::Result<Option<Program>>,
    pub(super) cockpit_program: anyhow::Result<Option<Program>>,
    pub(super) contact: ContactResult,
}

/// A contact cue's timelines for each block of cue variables it can be handed, or why not all
/// could be built; `None` for a cue that is not walked as one.
pub(super) type ContactResult = Option<anyhow::Result<Vec<([i8; 4], Vec<Timeline>)>>>;

/// The blocks of cue variables the game can hand a contact cue's list, `[severity, surface,
/// perspective, 0]`: the player's `.COLLISIONS` carries perspective 1 and another craft's 2,
/// `.COLLSHIELD` is the player's alone, and the grind pair never sets one (collision-cues.md,
/// "`Ship_UpdateCollisionCues`").
fn contact_blocks(cue: Cue) -> Option<Vec<[i8; 4]>> {
    let perspectives: &[i8] = match cue {
        Cue::Collision => &[1, 2],
        Cue::CollisionShield => &[1],
        Cue::Grind | Cue::GrindShield => &[0],
        _ => return None,
    };
    let mut blocks = Vec::new();
    for severity in 0..=2 {
        for surface in 0..=1 {
            for &perspective in perspectives {
                blocks.push([severity, surface, perspective, 0]);
            }
        }
    }
    Some(blocks)
}

/// Every block of `cue`'s contact variables as a timeline, all or none. A child cue sees its
/// parent's four variables (`Scream_DoGrainPlayChild`), so the replacing child (`0x08`) is
/// walked with them (`docs/ghidra/functions/ps3-hdfury-eu/cue-variables.md`, "Where the four
/// variables come from").
fn contact_variants(
    bank: &sblk::Bank,
    (cue, name): (Cue, &str),
    Reading {
        tick,
        hashed,
        contact,
        ..
    }: Reading,
) -> ContactResult {
    let blocks = contact_blocks(cue)?;
    let build = || -> anyhow::Result<Vec<([i8; 4], Vec<Timeline>)>> {
        let mut built = Vec::with_capacity(blocks.len());
        for variables in blocks {
            let timelines = layers::timelines(
                bank,
                name,
                tick,
                layers::Walking {
                    cue_variables: (!contact).then_some(variables),
                    parameters: contact.then_some(variables),
                    hashed,
                    replace_with_child: true,
                    ..layers::Walking::default()
                },
            )?;
            let Some(timelines) = timelines else {
                anyhow::bail!("the walk at variables {variables:?} is not a complete timeline");
            };
            built.push((variables, timelines));
        }
        Ok(built)
    };
    Some(build())
}

/// Resolves one cue in one bank blob and decodes what it binds.
pub(super) fn load_cue(
    blob: &[u8],
    (cue, name): (Cue, &str),
    read: Reading,
) -> anyhow::Result<Decoded> {
    let Reading { tick, hashed, .. } = read;
    let mut bank = sblk::Bank::parse(blob)?;
    bank.linear_levels = read.levels == oag_title::group_volume::GroupVolumeLaw::Linear;
    bank.limit_rule = read.weapons.map(|limits| limits.rule);
    // A block version 4 bank spells its names or hashes them, and only the name tells: the
    // lineage's `speech_det.bnk` spells them, `speech_zbattle.bnk` hashes them.
    bank.table_hashed = read.table_hashed && bank.cue_named(name).is_none();
    // 2048's `EXPLBIG_PC` plays five children named by hash alone
    // (`docs/ghidra/functions/vita-2048-eu-v104/destroyed-sound.md`).
    let children_by_hash = read.contact || (hashed && Cue::HD_DESTROYED.contains(&cue));
    let (loaded, skipped) = if children_by_hash {
        let record = bank.cue_named_or_hashed(name).ok_or_else(|| NoSuchCue {
            name: name.to_string(),
            bank: bank.name.clone(),
        })?;
        load_cue_record_with(&bank, &record, name, true)?
    } else if hashed {
        load_track_cue(&bank, name)?
    } else {
        load_named_cue(&bank, name)?
    };
    // The engine is driven by one voice's per-tick pitch and volume, and how
    // that law spreads over layers is unread: it keeps its flat set. The air brake plays its
    // list or its one loop ([`air_brake`](crate::sfx::air_brake)), never a timeline.
    let variables = |view| hashed_cues::variables(read.emitters, cue, view);
    let timeline = if matches!(cue, Cue::Engine | Cue::AirBrake) {
        Ok(None)
    } else if tick.walks_cue_variables() && cue.walks_variables() {
        race_variants(&bank, name, tick, variables, |variables| layers::Walking {
            cue_variables: Some(variables),
            ..layers::Walking::default()
        })
    } else if tick.vita_handlers() && !read.contact && hashed_cues::switches_on_perspective(cue) {
        race_variants(&bank, name, tick, variables, |variables| layers::Walking {
            hashed,
            parameters: Some(hashed_cues::handed(cue, variables)),
            keep_flat: true,
            ..layers::Walking::default()
        })
    } else {
        layers::timelines(
            &bank,
            name,
            tick,
            layers::Walking {
                front_end: cue.bank() == BankName::Frontend,
                replace_with_child: Cue::COUNTDOWN.contains(&cue) || cue == Cue::StartBeat,
                hashed,
                ..layers::Walking::default()
            },
        )
        .map(|t| {
            t.map(|anyone| Variants {
                anyone,
                player: None,
                cockpit: None,
            })
        })
    };
    // No timeline plays it, or a modulator keeps its handler open past the list.
    let stays_open = |t: &Option<Variants>| {
        t.as_ref().is_none_or(|v| {
            let mut every = v
                .anyone
                .iter()
                .chain(v.player.iter().flatten())
                .chain(v.cockpit.iter().flatten());
            every.any(|t| !t.modulated.is_empty())
        })
    };
    let runs_vita_list = tick.vita_handlers()
        && !read.contact
        && cue.held()
        && timeline.as_ref().is_ok_and(stays_open);
    let program = if cue.repeats()
        || runs_vita_list
        || (tick == oag_title::SequenceTick::Ps3 && cue.runs_hd_list())
        || (tick == oag_title::SequenceTick::Psp && cue.plays_tail_on_psp())
    {
        layers::program(
            &bank,
            name,
            tick,
            variables(View::Player),
            hashed,
            cue.plays_tail_on_psp(),
        )
    } else {
        Ok(None)
    };
    let cockpit_program = if cue == Cue::Shield
        && tick.vita_handlers()
        && variables(View::Cockpit) != variables(View::Player)
    {
        layers::program(&bank, name, tick, variables(View::Cockpit), hashed, false)
    } else {
        Ok(None)
    };
    let others_program =
        if cue == Cue::Shield && (tick == oag_title::SequenceTick::Ps3 || tick.vita_handlers()) {
            layers::program(&bank, name, tick, variables(View::Other), hashed, false)
        } else {
            Ok(None)
        };
    let contact = if tick.walks_cue_variables() || read.contact {
        contact_variants(&bank, (cue, name), read)
    } else {
        None
    };
    Ok(Decoded {
        loaded,
        skipped,
        timeline,
        program,
        others_program,
        cockpit_program,
        contact,
    })
}

/// An HD race cue walked with its cue variables: what everyone hears, and the
/// player's own version when the variables differ for the player's craft.
///
/// Both or neither: a cue whose player version cannot be built keeps its flat
/// pick for everyone, never the other craft's mix in the player's ear.
pub(super) fn race_variants(
    bank: &sblk::Bank,
    name: &str,
    tick: oag_title::SequenceTick,
    variables: impl Fn(View) -> [i8; 4],
    walking: impl Fn([i8; 4]) -> layers::Walking,
) -> TimelineResult {
    let build = |view| layers::timelines(bank, name, tick, walking(variables(view)));
    let silent = |timelines: &[Timeline]| timelines.iter().all(|t| t.layers.is_empty());
    let Some(anyone) = build(View::Other)? else {
        return Ok(None);
    };
    let player = if variables(View::Player) == variables(View::Other) {
        None
    } else {
        let Some(player) = build(View::Player)? else {
            return Ok(None);
        };
        Some(player)
    };
    let cockpit = if variables(View::Cockpit) == variables(View::Player) {
        None
    } else {
        build(View::Cockpit)?
    };
    let heard = !silent(&anyone) || player.as_ref().is_some_and(|player| !silent(player));
    Ok(heard.then_some(Variants {
        anyone,
        player,
        cockpit,
    }))
}
