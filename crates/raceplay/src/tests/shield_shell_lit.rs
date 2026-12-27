//! Which shield shells draw under the read lit program (`oag_title::Looks::shield_shell_lit`,
//! `docs/ghidra/functions/ps3-hdfury-eu/shield.md`, "The shell's draw state").

use super::scene_build::triangle;
use crate::load::roster::{lit_shield_shell, shield_palette};
use oag_mesh::mesh::Model;
use oag_mesh::mesh::material::{Material, Surface};

/// A shell as HD's loader builds it: one blended batch under a material whose state word
/// carries the cull bit (`0x39`, the Feisar shell's own).
fn shell() -> Model {
    let mut model = triangle();
    let mut draw = model.draws.remove(0);
    draw.texture = Some(0);
    model.transparent_draws = vec![draw];
    model.material_state = vec![0x39];
    model.shield_shell = true;
    model.materials = vec![Material::of(Surface::ShieldLightning { rate: 3.0 })];
    model
}

fn taken(mut model: Model, title: &oag_title::Title, own: bool) -> (bool, bool) {
    let options = crate::Options {
        own_shield: own,
        ..crate::Options::default()
    };
    lit_shield_shell(Some(&mut model), &options, title);
    (model.shield_lit, model.transparent_draws[0].culled)
}

/// HD's shell is lit by its own program and culled by its own state word. A title whose shell
/// program is unread draws as before, as does a shell with no `ShieldColour` or under another
/// program (Zone's).
#[test]
fn only_hd_takes_the_lit_culled_shell() {
    assert_eq!(taken(shell(), oag_hd::TITLE, false), (true, true));
    for unread in [oag_omega::TITLE, oag_2048::TITLE, oag_pulse::TITLE] {
        assert_eq!(
            taken(shell(), unread, false),
            (false, false),
            "{}",
            unread.name
        );
    }
    let mut plain = shell();
    plain.shield_shell = false;
    assert_eq!(taken(plain, oag_hd::TITLE, false), (false, false));
    let mut another = shell();
    another.materials.clear();
    assert_eq!(taken(another, oag_hd::TITLE, false), (false, false));
}

/// 2048's own events lerp the shield's colour at a third of the HD lineage's rate; an HD or Fury
/// pack's event on 2048 and a title without own events keep the lineage's.
#[test]
fn only_2048s_own_events_slow_the_shields_colour() {
    let rate = |title: &oag_title::Title, track: &str, add_on: Option<&str>| {
        let options = crate::Options {
            add_on_campaign: add_on.map(str::to_string),
            ..crate::Options::default()
        };
        shield_palette(&options, title, (oag_assets::Platform::Vita, track)).colour_rate
    };
    let own = oag_fx::shield::CONTENT_2048_COLOUR_RATE;
    let lineage = oag_fx::shield::COLOUR_RATE;
    let track_2048 = "Altima";
    assert_eq!(rate(oag_2048::TITLE, track_2048, None), own);
    for pack in oag_2048::TITLE.archives.add_ons {
        assert_eq!(
            rate(oag_2048::TITLE, track_2048, Some(pack.campaign)),
            lineage
        );
    }
    assert_eq!(rate(oag_hd::TITLE, track_2048, None), lineage);
    assert_eq!(rate(oag_pulse::TITLE, track_2048, None), lineage);
}
