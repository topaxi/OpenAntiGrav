//! Wipeout 2048's own main menu, as its disc authors it.

use oag_title::{
    Attached, MainMenu, Origin,
    main_menu::{MULTIPLAYER, ScreenTile, TileIcon, original, original_tile},
};

/// The RACEBOX tile's drawing, ours: the disc's cross-play glyph (a console and a pad) says
/// nothing about a race box.
pub const RACEBOX_ICON: TileIcon = TileIcon {
    key: "oag:tile/racebox",
    svg: include_bytes!("../../../assets/ui/tiles/racebox.svg"),
};

/// The MODS tile's drawing, ours: the disc's EXTRAS screen has no such entry.
pub const MODS_ICON: TileIcon = TileIcon {
    key: "oag:tile/mods",
    svg: include_bytes!("../../../assets/ui/tiles/mods.svg"),
};

/// `NEWGUI/Definition.xml`'s `GameModeChoice`. `FE_ADHOC` and `FE_CROSSPLAY` open this
/// project's MULTIPLAYER and RACEBOX pages: the tile takes the disc tile's place on the grid
/// (**chosen**, `docs/formats/2048-frontend.md`, "Two tiles the disc does not author").
///
/// The base package authors four
/// `<TouchButton>`s, the v1.04 update's `data2.psarc` six (`FE_RC_HD` and `FE_RC_FURY`
/// between the first and the multiplayer tile). `data1.psarc`, the earlier patch, authors the
/// four plus an HD tile reusing `FE_SP_CAMPAIGN`; `data2` shadows it when both mount. The grid is the disc's own touch front end
/// (`oag_ui::frontend`), not a `menu.toml` row, so no entry builds one; this build's own
/// tiles come from the extras (`docs/architecture/menus.md`). The update is a patch, not
/// DLC. Whether the executable hides `FE_RC_HD` and `FE_RC_FURY` without the two DLC
/// packages is **not read** (`g_bDlc1Mounted` and `g_bDlc2Mounted` are read at dozens of
/// sites across the front end, `docs/ghidra/functions/vita-2048-eu-v104/frontend-campaign-map.md`;
/// the DLC archives themselves carry no front-end file), so the list follows the patch alone.
pub const MAIN_MENU: &MainMenu = &MainMenu {
    rows: &[
        original("FE_SP_CAMPAIGN", None),
        original("FE_MP_CAMPAIGN", None),
        original_tile("FE_ADHOC", MULTIPLAYER, None),
        original_tile("FE_CROSSPLAY", "racebox", Some(RACEBOX_ICON)),
    ],
    multiplayer: None,
    updated_rows: Some(&[
        original("FE_SP_CAMPAIGN", None),
        original("FE_RC_HD", None),
        original("FE_RC_FURY", None),
        original("FE_MP_CAMPAIGN", None),
        original_tile("FE_ADHOC", MULTIPLAYER, None),
        original_tile("FE_CROSSPLAY", "racebox", Some(RACEBOX_ICON)),
    ]),
    added_rows: &[],
    screen_tiles: &[ScreenTile {
        screen: crate::frontend::states::EXTRAS,
        page: "mods",
        icon: MODS_ICON,
    }],
    attached: Attached::Inline,
    origin: Origin::Measured,
};
