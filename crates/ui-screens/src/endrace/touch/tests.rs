use super::*;

/// A cut of `EndRace_Definition.xml` with the same shape: a shell holding the
/// panel and the tiles, and a summary whose boxes carry their own offsets and
/// whose code-filled texts carry development placeholders.
const XML: &str = r#"
<Screen name="EndRace">
  <Image name="EndRaceTopBox" OffsetX="180" OffsetY="15">
    <Values x="0" y="0" width="600" height="58" color="0xbeffffff"></Values>
  </Image>
  <Image name="EndRaceBackground" OffsetX="180" OffsetY="77">
    <Values x="0" y="0" width="600" height="347" src="Data\FE\NewImages\endrace_bg.gtf"></Values>
  </Image>
  <Image name="EndRaceButtons">
    <TouchButton name="RestartRaceTouchButton"><Values redirect="Retry" x="483" y="430" width="145" height="96" src="Data/FE/NewImages/Icon_Restart.gtf"></Values></TouchButton>
    <TouchButton name="QuitTouchButton"><Values redirect="X" x="635" y="430" width="145" height="96" src="Data/FE/NewImages/Icon_Exit.gtf"></Values></TouchButton>
    <TouchButton name="QuitTouchButtonPass"><Values redirect="X" x="635" y="430" width="145" height="96" src="Data/FE/NewImages/Icon_Tick.gtf"></Values></TouchButton>
  </Image>
  <Screen name="RaceSummary">
    <Text name="RaceSummaryTitle" OffsetX="180" OffsetY="15">
      <Values idstring="FE_ENDRACE_SUMMARY" x="300" y="25" font="NEOSANS_BOLD" align="centre" vertalign="middle" color="0xff19295d"></Values>
      <Image name="MessageBox" OffsetX="0" OffsetY="62">
        <Values x="0" y="0" width="600" height="64" color="0xff00ff00"></Values>
        <Text name="Message"><Values idstring="ER_CONGRAT" x="300" y="28" align="centre" color="0xff19295d"></Values></Text>
      </Image>
      <Image name="ResultBox" OffsetX="0" OffsetY="176">
        <Values x="0" y="0" width="400" height="122" color="0xffe1e4eb"></Values>
        <Text name="RaceResultText"><Values string="" x="200" y="60" align="centre" color="0xff19295d"></Values></Text>
      </Image>
      <Text name="SpeedResultText"><Values string="" x="300" y="237" align="centre" color="0xff19295d"></Values></Text>
      <Image name="RaceXPBox" OffsetX="0" OffsetY="302">
        <Values x="0" y="0" width="276" height="42" color="0xffe1e4eb"></Values>
        <Text name="RaceXP"><Values string="XP_TEST" x="6" y="20" color="0xff19295d"></Values></Text>
      </Image>
      <Image name="TotalXPBox" OffsetX="0" OffsetY="348">
        <Values x="0" y="0" width="600" height="64" color="0xff00ff00"></Values>
        <Text name="TotalXP"><Values string="TOTAL_4325_XP_TEST" x="262" y="28" align="centre" color="0xff19295d"></Values></Text>
      </Image>
      <Image name="PostRaceMedal" OffsetX="500" OffsetY="237">
        <Values x="0" y="0" centred="true" width="128" height="128" U="0" V="0" txtrwidth="128" txtrheight="128" src="Data\FE\NewImages\Post_Race_Medals.gtf"></Values>
        <Text name="PostRaceMedalText"><Values string="PASS_TEST" x="0" y="60" align="centre" color="0xff19295d"></Values></Text>
      </Image>
    </Text>
  </Screen>
</Screen>"#;

const GLOBALS: &[(&str, &str)] = &[
    ("Blue2048", "0xff19295d"),
    ("Orange2048", "0xffdd580b"),
    ("White2048", "0xffe1e4eb"),
    ("Pass2048", "0xff018400"),
    ("ElitePass2048", "0xfffef502"),
];

fn layouts() -> Layouts {
    let screens = Screens::from_xml_folding_fill_offsets(XML, GLOBALS);
    Layouts::read(
        &screens,
        &StringTable::default(),
        FaceScales::default(),
        AUTHORED_GRID,
    )
    .expect("the fixture carries the shell and the first page")
}

fn model(tone: Tone) -> Summary {
    Summary {
        results: None,
        title: Some("RACE SUMMARY".into()),
        message: Some("CONGRATULATIONS".into()),
        objective: Some("FINISH IN 3RD".into()),
        result: Some("2ND".into()),
        speed_shape: false,
        tone,
        medal_label: Some("PASS".into()),
        rows: Vec::new(),
        xp: None,
    }
}

fn sprites(src: &str) -> Option<Placed> {
    let (width, height) = if src.contains("Post_Race_Medals") {
        (512, 128)
    } else {
        (100, 100)
    };
    Some(Placed {
        x: 0,
        y: 0,
        width,
        height,
        quad_extent: None,
        quad_centre: None,
        blend: None,
        scale: [1.0, 1.0],
    })
}

fn draws(model: &Summary) -> Vec<Draw> {
    draw_list(
        model,
        Page::Summary,
        0,
        Button::Exit,
        &layouts(),
        &StringTable::default(),
        &sprites,
        &[],
        oag_ui::font::builtin(),
    )
}

fn texts(list: &[Draw]) -> Vec<&str> {
    list.iter()
        .filter_map(|draw| match draw {
            Draw::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

fn fill_of(list: &[Draw], at: [f32; 4]) -> Option<[f32; 4]> {
    list.iter().find_map(|draw| match draw {
        Draw::Fill { rect, color } if *rect == at => Some(*color),
        _ => None,
    })
}

/// The boxes author their own `OffsetY`; read without folding it they would all
/// sit at the container's, 62 and 176 units too high.
#[test]
fn a_boxs_own_offset_places_it() {
    let list = draws(&model(Tone::Pass));
    assert!(
        fill_of(&list, [180.0, 77.0, 600.0, 64.0]).is_some(),
        "MessageBox"
    );
    assert!(
        fill_of(&list, [180.0, 191.0, 400.0, 122.0]).is_some(),
        "ResultBox"
    );
}

/// The verdict paints both coloured bars, and the colours are the disc's.
#[test]
fn a_verdict_paints_the_message_and_total_bars() {
    for (tone, want) in [
        (Tone::Pass, 0xff01_8400),
        (Tone::Elite, 0xfffe_f502),
        (Tone::Fail, 0xffcd_0102),
        (Tone::Unjudged, 0xff52_5e84),
    ] {
        let list = draws(&model(tone));
        let want = argb_to_rgba(want);
        assert_eq!(
            fill_of(&list, [180.0, 77.0, 600.0, 64.0]),
            Some(want),
            "{tone:?}"
        );
        assert_eq!(
            fill_of(&list, [180.0, 363.0, 600.0, 64.0]),
            Some(want),
            "{tone:?}"
        );
    }
}

/// Development text in code-filled widgets never reaches the screen: not the
/// XML's, and not as a stand-in for a number this build does not keep.
#[test]
fn placeholder_text_never_draws() {
    let list = draws(&model(Tone::Pass));
    let shown = texts(&list);
    for leaked in ["TOTAL_4325_XP_TEST", "XP_TEST", "PASS_TEST"] {
        assert!(!shown.contains(&leaked), "{leaked} drew: {shown:?}");
    }
    assert!(shown.contains(&"CONGRATULATIONS"));
    assert!(shown.contains(&"2ND"));
}

/// The medal's cell is the verdict's, and no verdict draws no medal.
#[test]
fn the_medal_cell_follows_the_verdict() {
    let cell = |tone| {
        draws(&model(tone)).iter().find_map(|draw| match draw {
            Draw::Sprite { uv, .. } if uv[2] == 128.0 && uv[3] == 128.0 => Some(uv[0]),
            _ => None,
        })
    };
    assert_eq!(cell(Tone::Pass), Some(128.0));
    assert_eq!(cell(Tone::Elite), Some(256.0));
    assert_eq!(cell(Tone::Fail), Some(0.0));
    assert_eq!(cell(Tone::Unjudged), None);
}

/// A speed lap sits its result bare on the panel: the box and its text go.
#[test]
fn a_speed_lap_has_no_result_box() {
    let mut speed = model(Tone::Unjudged);
    speed.speed_shape = true;
    let list = draws(&speed);
    assert!(fill_of(&list, [180.0, 191.0, 400.0, 122.0]).is_none());
    assert_eq!(texts(&list).iter().filter(|t| **t == "2ND").count(), 1);
}

/// The exit tile is the tick once the event is passed and the door before.
#[test]
fn the_exit_tile_swaps_to_the_tick_on_a_pass() {
    let layouts = layouts();
    let srcs = |tone| {
        layouts
            .tiles(&model(tone))
            .into_iter()
            .map(|(_, _, src)| src.map(str::to_string))
            .collect::<Vec<_>>()
    };
    assert!(
        srcs(Tone::Pass)[1]
            .as_deref()
            .unwrap()
            .ends_with("Icon_Tick.gtf")
    );
    assert!(
        srcs(Tone::Fail)[1]
            .as_deref()
            .unwrap()
            .ends_with("Icon_Exit.gtf")
    );
}

/// The pad's tile is filled `Orange2048`, the other strip tile `Blue2048`.
#[test]
fn the_selected_strip_tile_is_filled_orange_and_the_other_blue() {
    let layouts = layouts();
    let model = model(Tone::Pass);
    let list = draws(&model);
    let tiles = layouts.tiles(&model);
    let (_, selected, _) = tiles.iter().find(|(b, _, _)| *b == Button::Exit).unwrap();
    let (_, other, _) = tiles
        .iter()
        .find(|(b, _, _)| *b == Button::Restart)
        .unwrap();
    assert_eq!(
        fill_of(&list, *selected),
        Some(argb_to_rgba(0xffdd_580b)),
        "Exit is the selected tile"
    );
    assert_eq!(fill_of(&list, *other), Some(argb_to_rgba(0xff19_295d)));
}

#[test]
fn a_click_on_a_tile_or_the_panel_is_a_hit_and_off_them_is_none() {
    let layouts = layouts();
    let model = model(Tone::Pass);
    let click = |x: f32, y: f32| Pointer {
        at: Some((x, y)),
        clicked: true,
        ..Pointer::default()
    };
    assert_eq!(
        pointer_hit(&layouts, &model, &click(500.0, 450.0)),
        Some(Hit::Tile(Button::Restart))
    );
    assert_eq!(
        pointer_hit(&layouts, &model, &click(700.0, 450.0)),
        Some(Hit::Tile(Button::Exit))
    );
    assert_eq!(
        pointer_hit(&layouts, &model, &click(400.0, 200.0)),
        Some(Hit::Panel)
    );
    assert_eq!(pointer_hit(&layouts, &model, &click(10.0, 10.0)), None);
    assert_eq!(
        pointer_hit(
            &layouts,
            &model,
            &Pointer {
                at: Some((500.0, 450.0)),
                ..Pointer::default()
            }
        ),
        None,
        "a hover is not a tap"
    );
}

fn xp_result() -> xp::XpResult {
    xp::XpResult {
        race_xp: 150,
        bonus_xp: 10_000,
        event_total: 10_150,
        // 29_900 before the race, so the 100 XP threshold below is crossed at once.
        total_after: 40_050,
        ranks: oag_tables::xp::Ranks::parse(
            r#"<XPRanks><MaximumRank value="2"/><Rank index="1" value="30000"/><Rank index="2" value="60000"/></XPRanks>"#,
        )
        .expect("ranks"),
        words: xp::XpWords {
            event_total: "EVENT TOTAL %d XP".into(),
            profile_total: "TOTAL %d XP".into(),
            new_rank: "NEW RANK!".into(),
        },
    }
}

/// A race that paid nothing keeps the whole XP block off the page; one that paid draws the
/// race's XP and the total in the disc's words in the widgets the XML authors for them, and
/// never the XML's placeholder.
#[test]
fn the_xp_block_draws_only_a_race_that_paid() {
    let bare = draws(&model(Tone::Pass));
    assert!(
        !texts(&bare).iter().any(|t| t.contains("XP")),
        "{:?}",
        texts(&bare)
    );

    let mut paid = model(Tone::Pass);
    paid.xp = Some(xp_result());
    let list = {
        let counted = 60 * 60;
        draw_list(
            &paid,
            Page::Summary,
            counted,
            Button::Exit,
            &layouts(),
            &StringTable::default(),
            &sprites,
            &[],
            oag_ui::font::builtin(),
        )
    };
    let shown = texts(&list);
    assert!(shown.contains(&"150"), "{shown:?}");
    assert!(
        shown.contains(&"EVENT TOTAL 10150 XP") || shown.contains(&"TOTAL 40050 XP"),
        "{shown:?}"
    );
    assert!(
        !shown.contains(&"XP_TEST") && !shown.contains(&"TOTAL_4325_XP_TEST"),
        "{shown:?}"
    );
}

/// The bar is the counter's distance from this rank's threshold over the span to the next, in
/// 48ths, a full bar only when it is full.
#[test]
fn the_bar_is_the_fraction_between_two_thresholds_in_48ths() {
    let result = xp_result();
    let settled = result.at(60 * 600);
    assert_eq!(result.ranks.rank(40_050), 1);
    // (40_050 - 30_000) / 30_000 = 0.335
    assert_eq!(settled.fill_px, 16);
    assert_eq!(settled.rank_text, "1");

    let mut top = xp_result();
    top.total_after = 61_000;
    top.event_total = 100;
    top.bonus_xp = 0;
    top.race_xp = 100;
    // past the last rank the span is the total itself: a full bar.
    assert_eq!(top.at(60 * 600).fill_px, 48);
}

/// The numbers count up at 200 a second, the event total through the bonus; the rank counter
/// at 8000 a second; and once the count is done the total line alternates every three seconds.
#[test]
fn the_numbers_count_up_and_the_total_line_alternates() {
    let result = xp_result();
    let one_second = result.at(60);
    assert_eq!(
        one_second.race_xp, 150,
        "200 a second reaches 150 within a second"
    );
    assert_eq!(result.at(30).race_xp, 100);
    assert_eq!(result.at(0).race_xp, 0);
    assert_eq!(
        result.at(1).label,
        "NEW RANK!",
        "the rank counter crosses in 100/8000 s"
    );
    assert_eq!(result.at(60 * 3 + 30).label, "EVENT TOTAL 10150 XP");
    assert_eq!(result.at(60 * 4).label, "TOTAL 40050 XP");
    assert_eq!(result.at(60 * 8).label, "EVENT TOTAL 10150 XP");
    assert_eq!(
        result.at(60 * 11).label,
        "TOTAL 40050 XP",
        "the six second cycle"
    );
}

/// A rank-up flips the badge about its centre and swaps the text at its narrowest.
#[test]
fn a_rank_up_flips_the_badge_and_says_new_rank_for_three_seconds() {
    let result = xp_result();
    // The counter starts 100 short and reaches 30_000 in 100/8000 s.
    let early = result.at(0);
    assert!(early.flip > 0.99);
    let mid = result.at(20); // 0.333 s in: the flip is near its first narrowest point
    assert!(mid.flip < 0.1, "{}", mid.flip);
    assert_eq!(mid.rank_text, "");
    assert_eq!(result.at(70).label, "NEW RANK!");
    assert_ne!(
        result.at(60 * 4).label,
        "NEW RANK!",
        "the banner holds three seconds"
    );
    assert_eq!(result.at(60 * 3 + 30).flip, 1.0);
}
