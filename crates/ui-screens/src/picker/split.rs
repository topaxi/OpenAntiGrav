//! `Team SelectionSplit`: both players' Ship Selects on one authored screen.
//!
//! **Read off Wipeout Pulse's PS2 disc**: `Selection_Definition.xml` there
//! carries `Team SelectionSplit` beside `Team Selection`, one set of widgets per
//! player - `honey0`, `Speed Bar0`, `skin0`, `List Team0` for the first and the
//! `1` set below it - on one page, top and bottom, each list `focus="true"` with
//! a global of its own (`Team0`, `Team1`). So the original's split screen picks
//! **both players at once**, which is what [`Layout::read_split`] hands the
//! composition root: one [`Layout`] per player, each exactly the single-player
//! shape and read by every function that reads one. See
//! `docs/ui/selection-screens.md`.
//!
//! The widget tree is flattened when it is parsed, so which half a widget
//! belongs to is read back: by the player index its name carries when it has one,
//! and by its height above or below the second panel when it does not
//! (`Infogradient`, the rules and bars with no name).
//!
//! **The craft is placed by the team's own `screen.xml`**, not by this page: its
//! states `Info0` and `Info1` each author a `<Mode3D>` pose for one half, where
//! `Info` places the single-player craft ([`Layout::mode3d_model`]; the PS2's own
//! choice of state, `docs/ghidra/functions/ps2-pulse-eu/mode3d.md`, "The split screen's
//! state"). [`Layout::preview`] is only where the craft goes when no pose reads, and
//! **is chosen, not measured**: the column between the arrows.

use oag_ui::language::StringTable;
use oag_ui::screen::{Model, Screen, Screens};

use super::slideshow::Slideshow;
use super::{FaceScales, Kind, Layout, PSP_GRID, borrow};

/// The authored screen's name.
const SPLIT: &str = "Team SelectionSplit";

/// A widget's player, off the digit its name ends in; `None` when it has no
/// player index.
fn named_for(name: Option<&str>) -> Option<usize> {
    let name = name?;
    if name.len() < 2 {
        return None;
    }
    match name.as_bytes().last()? {
        b'0' => Some(0),
        b'1' => Some(1),
        _ => None,
    }
}

impl Layout {
    /// The two players' layouts off `Team SelectionSplit`, first player first,
    /// or `None` when the source authors no such screen or it does not hold two
    /// panels.
    ///
    /// The second layout carries no title: the screen has one, which the first
    /// draws.
    #[must_use]
    pub fn read_split(
        screens: &Screens,
        strings: &StringTable,
        faces: FaceScales,
        grid: [f32; 2],
    ) -> Option<[Self; 2]> {
        let source = screens.by_name(SPLIT)?;
        let scale = [grid[0] / PSP_GRID[0], grid[1] / PSP_GRID[1]];
        let mut panels: Vec<f32> = source
            .fills
            .iter()
            .filter(|fill| fill.name.as_deref() == Some("Infogradient"))
            .map(|fill| fill.y)
            .collect();
        panels.sort_by(f32::total_cmp);
        let &[first_panel, second_panel] = panels.as_slice() else {
            return None;
        };
        let _ = first_panel;
        let seats: Vec<Self> = (0..2)
            .map(|seat| {
                let half = Self::half(source, seat, second_panel);
                let mut layout = Self::from_screen(half, SPLIT, Kind::Ship, strings, faces, scale)?;
                layout.preview = preview_between_arrows(&layout.screen, layout.panel, scale);
                layout.split_half = Some(seat);
                if seat == 1 {
                    layout.title = String::new();
                }
                Some(layout)
            })
            .collect::<Option<_>>()?;
        seats.try_into().ok()
    }

    /// The `<Mode3D>` placement of this screen's preview in `show`, the selected entry's own
    /// `screen.xml`: its `Info` pose, except on a half of the shared two-person page, which
    /// takes `Info0` or `Info1`. A file that authors neither (the PSP pressings' craft, and so
    /// their DLC packs') borrows the PS2's two poses, [`borrow::craft_pose`].
    #[must_use]
    pub fn mode3d_model(&self, show: &Slideshow) -> Option<Model> {
        let Some(seat) = self.split_half else {
            return show.model.clone();
        };
        let grid = [self.scale[0] * PSP_GRID[0], self.scale[1] * PSP_GRID[1]];
        show.seat_model(seat)
            .cloned()
            .or_else(|| borrow::craft_pose(seat, grid))
    }

    /// `source` reduced to one player's widgets, under the single-player names.
    fn half(source: &Screen, seat: usize, second_panel: f32) -> Screen {
        let owns = |name: &Option<String>, y: f32| match named_for(name.as_deref()) {
            Some(named) => named == seat,
            None => (y >= second_panel) == (seat == 1),
        };
        let strip = |name: &mut Option<String>| {
            if named_for(name.as_deref()).is_some()
                && let Some(n) = name
            {
                n.pop();
            }
        };
        let mut screen = source.clone();
        // The online lobby's status line belongs to neither half.
        screen.texts.retain(|text| {
            text.name.as_deref() != Some("netLobbyStatus") && owns(&text.name, text.y)
        });
        screen.images.retain(|image| owns(&image.name, image.y));
        screen.fills.retain(|fill| owns(&fill.name, fill.y));
        screen
            .texts
            .iter_mut()
            .for_each(|text| strip(&mut text.name));
        screen
            .images
            .iter_mut()
            .for_each(|image| strip(&mut image.name));
        screen
            .fills
            .iter_mut()
            .for_each(|fill| strip(&mut fill.name));
        screen
    }
}

/// Where the craft goes: the column between the screen's left edge and the
/// panel, between the up arrow's bottom and the down arrow's top, so the counter
/// beside the down arrow stays clear of the 3D pass.
fn preview_between_arrows(screen: &Screen, panel: [f32; 4], scale: [f32; 2]) -> [f32; 4] {
    let arrow = |name: &str| {
        screen
            .images
            .iter()
            .find(|i| i.name.as_deref() == Some(name))
    };
    let (Some(up), Some(down)) = (arrow("up arrow"), arrow("down arrow")) else {
        return [
            10.0 * scale[0],
            panel[1],
            panel[0] - 20.0 * scale[0],
            panel[3],
        ];
    };
    let top = up.y + up.height.unwrap_or(0.0);
    [
        10.0 * scale[0],
        top,
        panel[0] - 20.0 * scale[0],
        (down.y - top).max(1.0),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::picker::{Details, Entry, Event, Picker};
    use oag_gameplay::input::{Button, Input};

    /// `Team SelectionSplit` in miniature: two sets a panel's height apart, one
    /// title, one unsuffixed rule in each half and the lone `Suggest` line.
    const XML: &str = r#"
<Screen name="Top">
<Screen type="TeamSelection" name="Team SelectionSplit">
<Text idstring="RC_SHIPSEL" font="Title" x="0" y="0"></Text>
<LeftLayer transition="0.5">
<Image name="up arrow0" x="156" y="54" width="23" height="23" U="242" V="71" TxtrWidth="17" TxtrHeight="14" src="a.mip"></Image>
<Image name="down arrow0" x="156" y="194" width="23" height="23" U="242" V="94" TxtrWidth="17" TxtrHeight="14" src="a.mip"></Image>
<Text name="honey0" String="1/1" x="180" y="191"></Text>
<Image name="Infogradient" x="387" y="9" width="227" height="72" Color1="0x2f000000" Color2="0x2f000000" Color3="0x2f000000" Color4="0x2f000000"></Image>
<Image width="113" height="2" Color1="0x00ffffff" Color2="0x00ffffff" Color3="0x3fffffff" Color4="0x3fffffff" x="387" y="63"></Image>
<Image name="up arrow1" x="156" y="230" width="23" height="23" U="242" V="71" TxtrWidth="17" TxtrHeight="14" src="a.mip"></Image>
<Image name="down arrow1" x="156" y="370" width="23" height="23" U="242" V="94" TxtrWidth="17" TxtrHeight="14" src="a.mip"></Image>
<Text name="honey1" String="1/1" x="180" y="367"></Text>
<Image name="Infogradient" x="387" y="204" width="227" height="72" Color1="0x2f000000" Color2="0x2f000000" Color3="0x2f000000" Color4="0x2f000000"></Image>
<Image width="113" height="2" Color1="0x00ffffff" Color2="0x00ffffff" Color3="0x3fffffff" Color4="0x3fffffff" x="387" y="258"></Image>
<Text name="Suggest" String="x" x="406" y="316"></Text>
</LeftLayer>
</Screen>
</Screen>
"#;

    fn halves() -> [Layout; 2] {
        Layout::read_split(
            &Screens::from_xml(XML),
            &StringTable::from_xml(
                r#"<Strings><Entry ID="RC_SHIPSEL" String="SHIP SELECT"></Entry></Strings>"#,
            ),
            FaceScales::default(),
            [640.0, 448.0],
        )
        .expect("two panels")
    }

    #[test]
    fn each_half_keeps_its_own_widgets_under_the_single_player_names() {
        let [first, second] = halves();
        let names = |layout: &Layout| -> Vec<String> {
            let mut out: Vec<String> = layout
                .screen
                .images
                .iter()
                .filter_map(|i| i.name.clone())
                .chain(layout.screen.texts.iter().filter_map(|t| t.name.clone()))
                .collect();
            out.sort();
            out
        };
        assert_eq!(names(&first), ["down arrow", "honey", "up arrow"]);
        assert_eq!(
            names(&second),
            ["Suggest", "down arrow", "honey", "up arrow"]
        );
        assert_eq!(first.panel[1], 9.0);
        assert_eq!(second.panel[1], 204.0);
        // The unnamed rule at y 63 is the first set's, the one at 258 the second's.
        assert_eq!(first.screen.fills.len(), 2, "the panel and its rule");
        assert_eq!(second.screen.fills.len(), 2);
        assert!(first.screen.fills.iter().all(|f| f.y < 200.0));
        assert!(second.screen.fills.iter().all(|f| f.y >= 200.0));
    }

    #[test]
    fn one_title_and_a_craft_between_each_pair_of_arrows() {
        let [first, second] = halves();
        assert_eq!(first.title, "SHIP SELECT");
        assert_eq!(second.title, "");
        assert_eq!(first.preview[1], 54.0 + 23.0);
        assert_eq!(first.preview[3], 194.0 - (54.0 + 23.0));
        assert_eq!(second.preview[1], 230.0 + 23.0);
    }

    #[test]
    fn a_source_with_no_split_screen_reads_none() {
        let screens = Screens::from_xml(
            r#"<Screen name="Top"><Screen name="Team Selection"></Screen></Screen>"#,
        );
        assert!(
            Layout::read_split(
                &screens,
                &StringTable::default(),
                FaceScales::default(),
                [640.0, 448.0]
            )
            .is_none()
        );
    }

    /// Each half takes the team file's own state where it authors one, and the PS2's poses
    /// where it does not, as far across the PSP's wider grid as they are across the PS2's.
    #[test]
    fn a_half_is_placed_by_its_own_state_and_borrows_the_ps2s_where_the_file_has_none() {
        let show = |states: &str| {
            let state = |name: &str, x: &str| {
                format!(
                    r#"<Screen name="{name}"><Mode3D><Model><Values Src="a.vex" x="{x}" y="0" z="-30"></Values></Model></Mode3D></Screen>"#
                )
            };
            let xml = format!("<Screen>{}{states}</Screen>", state("Info", "1"));
            Slideshow::read(&xml, "x", "Info", &[], &StringTable::default()).expect("an Info state")
        };
        let authored = r#"<Screen name="Info1"><Mode3D><Model><Values Src="a.vex" x="3" y="0" z="-30"></Values></Model></Mode3D></Screen>"#;
        let [first, second] = halves();
        assert_eq!(
            second.mode3d_model(&show(authored)).map(|m| m.position[0]),
            Some(3.0),
            "the file's own Info1"
        );
        let borrowed = first.mode3d_model(&show("")).expect("a borrowed pose");
        assert_eq!(borrowed.position, borrow::PS2_CRAFT_POSES[0].0);
        let psp = borrow::craft_pose(0, PSP_GRID).expect("a borrowed pose");
        let across = |x: f32, grid: [f32; 2]| x / (grid[0] / grid[1]);
        assert!(
            (across(psp.position[0], PSP_GRID) - across(borrowed.position[0], borrow::PS2_GRID))
                .abs()
                < 1e-4,
            "{} on the PSP",
            psp.position[0]
        );
        let single = Layout {
            split_half: None,
            ..first
        };
        assert_eq!(
            single.mode3d_model(&show(authored)).map(|m| m.position[0]),
            Some(1.0),
            "the single-player page keeps Info"
        );
    }

    fn team(id: &str) -> Entry {
        Entry {
            id: id.to_string(),
            label: id.to_string(),
            details: Details::Ship {
                rating: None,
                variants: Vec::new(),
                stats: Vec::new(),
                loyalty: None,
                logo: None,
                models: Vec::new(),
            },
        }
    }

    fn press(button: Button) -> Input {
        let mut input = Input::new();
        input.begin_frame(1 << button as u32);
        input
    }

    /// A confirmed half draws its up and down arrows and its counter at vertex alpha
    /// `0x1f`, and adds no draw of its own (`docs/ui/selection-screens.md`, "A confirmed half").
    #[test]
    fn a_confirmed_half_greys_its_arrows_and_counter_and_writes_nothing() {
        use oag_ui::frontend::{Draw, Placed};

        let [first, _] = halves();
        let skin = oag_ui::menu::Skin::new(
            oag_pulse::FRONT_END.menu.unwrap(),
            oag_display::space::Space::PSP,
            22.0,
        );
        let placed = Placed {
            x: 0,
            y: 0,
            width: 17,
            height: 14,
            quad_extent: None,
            quad_centre: None,
            blend: None,
            scale: [1.0, 1.0],
        };
        let drawn = |locked: bool| {
            let mut picker = Picker::new(Kind::Ship, vec![team("a"), team("b")], None, None);
            picker.tick(1.0);
            if locked {
                picker.lock();
            }
            crate::picker::body::body(&picker, &first, &skin, &|_| Some(placed), &|_| 0.0)
        };
        let (open, held) = (drawn(false), drawn(true));
        assert_eq!(held.len(), open.len(), "a hold adds no draw");
        let dimmed = |from: &[f32; 4], to: &[f32; 4]| {
            assert_eq!(to[..3], from[..3], "the colour stays");
            assert!((to[3] - from[3] * 31.0 / 255.0).abs() < 1e-6, "{to:?}");
        };
        let mut greyed = Vec::new();
        for (open, held) in open.iter().zip(&held) {
            match (open, held) {
                (Draw::Sprite { color: a, .. }, Draw::Sprite { color: b, .. }) if a != b => {
                    dimmed(a, b);
                    greyed.push("arrow".to_string());
                }
                (Draw::Text { color: a, .. }, Draw::Text { color: b, text, .. }) if a != b => {
                    dimmed(a, b);
                    greyed.push(text.clone());
                }
                _ => assert_eq!(format!("{open:?}"), format!("{held:?}")),
            }
        }
        greyed.sort();
        assert_eq!(greyed, ["1 / 2", "arrow", "arrow"]);
    }

    /// A confirmed seat holds its pick: nothing moves it, and cross and back are reported for
    /// the session to decide.
    #[test]
    fn a_locked_picker_hears_only_cross_and_back() {
        let mut picker = Picker::new(Kind::Ship, vec![team("a"), team("b")], None, None);
        picker.lock();
        assert!(picker.is_locked());
        assert!(picker.update(&mut press(Button::Down)).is_empty());
        assert_eq!(picker.index(), 0);
        assert!(picker.update(&mut press(Button::Start)).is_empty());
        assert_eq!(
            picker.update(&mut press(Button::Cross)),
            vec![Event::Confirmed]
        );
        assert!(
            picker.is_locked(),
            "the model does not take its own hold back"
        );
        assert_eq!(picker.update(&mut press(Button::Circle)), vec![Event::Back]);
        picker.unlock();
        assert_eq!(picker.update(&mut press(Button::Down)), vec![Event::Moved]);
        assert_eq!(picker.index(), 1);
    }

    /// A held half still hears the pointer's two equivalents of cross and Back, and nothing else.
    #[test]
    fn a_locked_picker_hears_a_confirming_click_and_the_secondary_button() {
        use crate::picker::pointer::{Target, What};
        let mut picker = Picker::new(Kind::Ship, vec![team("a"), team("b")], None, None);
        picker.lock();
        let targets = [
            Target {
                what: What::Confirm,
                rect: [0.0, 0.0, 10.0, 10.0],
            },
            Target {
                what: What::Next,
                rect: [20.0, 0.0, 10.0, 10.0],
            },
        ];
        let click = |x| oag_ui::pointer::Pointer {
            at: Some((x, 5.0)),
            clicked: true,
            ..Default::default()
        };
        assert_eq!(
            picker.pointer(&click(5.0), &targets),
            vec![Event::Confirmed]
        );
        assert!(picker.pointer(&click(25.0), &targets).is_empty());
        assert_eq!(picker.index(), 0);
        let secondary = oag_ui::pointer::Pointer {
            back: true,
            ..Default::default()
        };
        assert_eq!(picker.pointer(&secondary, &targets), vec![Event::Back]);
        assert!(picker.is_locked());
    }
}
