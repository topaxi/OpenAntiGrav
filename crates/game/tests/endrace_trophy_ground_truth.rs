//! Pulse's `EndRace Rewards` trophies, off the real disc: `TrophyPanel`'s
//! three `<Model>`s (`Data\FE\trophies\gold.vex`/`silver.vex`/`bronze.vex`)
//! decode through `oag_game::preview::model`, each stands for the medal its
//! widget name says, and the disc's own `Mode3D` camera - `OriginX="145"
//! OriginY="60"`, no depth authored so `Mode3D_ReadValues`' `20`/`100` -
//! lands each model's origin on `MedalImg`'s own 32x32 square (`x="80"
//! y="60"`), the icon an earned trophy takes the place of. Two widgets the
//! file places independently agreeing is the check that the camera law and
//! its defaults are read right.
//!
//! **`#[ignore]`d and never run in CI** - it needs game content. See
//! `docs/architecture/adr/0006-no-copyrighted-content.md`.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-game --run-ignored all \
//!     endrace_trophy_ground_truth
//! ```

use oag_core::math::Vec4;
use oag_tables::race_campaign::Medal;

#[test]
#[ignore = "needs data/images/pulse-psp-usa.chd"]
fn pulses_three_trophies_decode_and_sit_on_the_medal_icon() {
    let Some(image) = oag_testdata::image("data/images/pulse-psp-usa.chd") else {
        return;
    };
    let source = image.display().to_string();
    let mut archives = oag_source::title::open_source(&source, Vec::new(), Vec::new())
        .expect("Pulse's own disc opens")
        .archives;
    let space = oag_display::space::Space::PSP;
    let screens = oag_game::endrace::load(
        &mut archives,
        &oag_ui::language::StringTable::default(),
        oag_ui_screens::picker::FaceScales::default(),
        [space.size.0, space.size.1],
        &oag_hud::sprite::Sheet::default(),
        &[],
        oag_pulse::TITLE,
    )
    .expect("Pulse's own EndRace screens read off the real disc");

    let medals: Vec<Medal> = screens.trophies.iter().map(|t| t.medal).collect();
    assert_eq!(medals, [Medal::Gold, Medal::Silver, Medal::Bronze]);

    let rewards = screens.rewards.as_ref().expect("Pulse authors Rewards");
    let icon = rewards
        .screen
        .images
        .iter()
        .find(|image| image.name.as_deref() == Some("MedalImg"))
        .expect("MedalImg is on the screen");
    let (icon_w, icon_h) = (icon.width.unwrap_or(32.0), icon.height.unwrap_or(32.0));

    for trophy in &screens.trophies {
        assert!(
            !trophy.mesh.vertices.is_empty() && !trophy.mesh.indices.is_empty(),
            "{} decodes to triangles",
            trophy.placement.model.src
        );
        assert_eq!(trophy.placement.model.depth, [20.0, 100.0]);
        let (view_projection, model) =
            oag_raceplay::ship_select::show::mode3d_view_projection(&trophy.placement.model, space)
                .expect("the trophy's camera is usable");
        let clip = view_projection * model * Vec4::new(0.0, 0.0, 0.0, 1.0);
        let (ndc_x, ndc_y) = (clip.x / clip.w, clip.y / clip.w);
        let x = (ndc_x + 1.0) * 0.5 * space.size.0;
        let y = (1.0 - ndc_y) * 0.5 * space.size.1;
        assert!(
            (icon.x..=icon.x + icon_w).contains(&x) && (icon.y..=icon.y + icon_h).contains(&y),
            "{} lands at ({x}, {y}), MedalImg is {:?}",
            trophy.placement.model.src,
            [icon.x, icon.y, icon_w, icon_h]
        );
    }
}

/// Pure's three cups, off the disc: each decodes, keeps the draw-in it scrolls, and clamps, so
/// the finished cup is whole.
#[test]
#[ignore = "needs data/images/pure-psp-eu.chd"]
fn pures_three_cups_decode_and_hold_their_draw_in() {
    let Some(image) = oag_testdata::image("data/images/pure-psp-eu.chd") else {
        return;
    };
    let source = image.display().to_string();
    let mut archives = oag_source::title::open_source(&source, Vec::new(), Vec::new())
        .expect("Pure's own disc opens")
        .archives;
    let (shell, _, title) = oag_game::boot::load_shell(&oag_game::boot::Options {
        language: Some("English".to_string()),
        source: source.clone(),
        dlc: Vec::new(),
        leg: oag_ui::frontend::Leg::LogoFmv,
        movie: None,
        audio_cache: oag_source::cache::default_audio_cache_dir(),
        extent: oag_game::movie::Extent::Frames(oag_game::INTRO_FRAMES_NEEDED),
        no_video: true,
        find_texture_packs: None,
    })
    .expect("the shell");
    let entry = title
        .front_end
        .and_then(|front_end| front_end.endrace_entry)
        .expect("Pure names its end-of-race file");
    let globals: Vec<(&str, &str)> = shell
        .screens
        .globals
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect();
    let screens = oag_ui_screens::shell::endrace::pure::load(
        &mut archives,
        entry,
        &shell.strings,
        oag_ui_screens::picker::FaceScales::default(),
        [shell.space.size.0, shell.space.size.1],
        &globals,
    )
    .expect("Pure's end-of-race screens read");
    let results = screens.layout(oag_ui_screens::endrace::pure::Page::Results);
    assert!(
        results
            .screen
            .fills
            .iter()
            .any(|fill| fill.group.as_deref() == Some("MedalBrackets")),
        "the brackets are grouped under their widget"
    );
    let cups = oag_game::endrace::load_pure_trophies(&mut archives, results);
    assert_eq!(
        cups.iter().map(|cup| cup.medal).collect::<Vec<_>>(),
        [Medal::Gold, Medal::Silver, Medal::Bronze]
    );
    for cup in &cups {
        assert!(!cup.mesh.indices.is_empty());
        assert!(cup.mesh.clamp_textures, "{:?}", cup.medal);
        assert!(!cup.mesh.anim_tracks.is_empty(), "{:?}", cup.medal);
        assert!(
            oag_mesh::mesh::shine_pass::build(&cup.mesh).is_some(),
            "{:?} authors the pass that is its flash",
            cup.medal
        );
    }
    cup_is_as_large_as_the_originals(&cups[0].mesh, results, shell.space);
    cups_draw_their_flash(cups);
}

/// The gold cup's width and height, in units of the page, at four turn angles of the original,
/// off its own frames' matrices and vertices.
fn cup_is_as_large_as_the_originals(
    mesh: &oag_mesh::mesh::Model,
    results: &oag_ui_screens::endrace::Layout,
    space: oag_display::space::Space,
) {
    use oag_ui_screens::endrace::pure::{Page, TROPHY_DELAY_TICKS, trophy_pose};
    let pose = trophy_pose(Page::Results, Medal::Gold, TROPHY_DELAY_TICKS, results)
        .expect("the gold cup stands on the results page");
    for (yaw, width, height) in [
        (56.1_f32, 76.5, 60.6),
        (107.7, 39.6, 61.6),
        (139.2, 73.3, 60.8),
        (165.0, 83.4, 62.2),
    ] {
        let mut model = pose.model.clone();
        model.rotation[1] = yaw.to_radians();
        let (view_projection, place) =
            oag_raceplay::ship_select::show::mode3d_view_projection_fov(&model, space, pose.fov_y)
                .expect("the cup's camera is usable");
        let mut low = [f32::MAX; 2];
        let mut high = [f32::MIN; 2];
        for &index in &mesh.indices {
            let [x, y, z] = mesh.vertices[index as usize].position;
            let clip = view_projection * place * Vec4::new(x, y, z, 1.0);
            let at = [
                clip.x / clip.w * 0.5 * space.size.0,
                clip.y / clip.w * 0.5 * space.size.1,
            ];
            for axis in 0..2 {
                low[axis] = low[axis].min(at[axis]);
                high[axis] = high[axis].max(at[axis]);
            }
        }
        let (ours_wide, ours_tall) = (high[0] - low[0], high[1] - low[1]);
        assert!(
            (ours_wide - width).abs() < 2.0 && (ours_tall - height).abs() < 2.0,
            "at {yaw} degrees ours is {ours_wide:.1}x{ours_tall:.1}, the original {width}x{height}"
        );
    }
}

/// The preview the results page draws each cup with carries the environment pass.
fn cups_draw_their_flash(cups: Vec<oag_game::endrace::Trophy>) {
    let instance = wgpu::Instance::default();
    let Some(adapter) = oag_gpu::test_adapter::request(&instance) else {
        return;
    };
    let descriptor = oag_mesh_render::mesh_render::device_descriptor("pure cup", &adapter);
    let (device, queue) =
        pollster::block_on(adapter.request_device(&descriptor)).expect("a device for the cup");
    for cup in cups {
        let preview = oag_game::endrace::pure_cup_preview(
            &oag_game::team_hull::Target {
                device: &device,
                queue: &queue,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
            },
            oag_mesh_render::mesh_render::Anisotropy::default(),
            cup.mesh,
        )
        .expect("the cup's preview builds");
        assert!(preview.draws_shine(), "{:?} flashes", cup.medal);
    }
}
