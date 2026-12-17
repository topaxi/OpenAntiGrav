use super::*;
use oag_title::prompts::Prompt;

const PROMPTS: Prompts = Prompts {
    scope: Scope::AnyFace,
    glyphs: &[('A', Prompt::Cross), ('B', Prompt::L)],
};

#[test]
fn every_art_cell_has_ink_and_a_name() {
    assert_eq!(names().len() * ART_CELL * ART_CELL, ART.len());
    for index in 0..names().len() {
        assert!(art(index).iter().any(|&a| a > 128), "{}", names()[index]);
    }
    assert!(names().len() <= 64);
}

#[test]
fn a_substitute_takes_the_disc_glyphs_box_and_advance() {
    let atlas = Atlas::build();
    let original = atlas.cell('A').unwrap();
    let swapped = atlas.with_prompts(&PROMPTS);
    let cross = art_index("xbox-a").unwrap();
    let cell = swapped.cell(sub_char(0, cross)).expect("a cell was added");
    assert_eq!((cell.width, cell.height), (original.width, original.height));
    assert_eq!(cell.advance, original.advance);
    let ink: u32 = (0..cell.height)
        .flat_map(|y| (0..cell.width).map(move |x| (x, y)))
        .map(|(x, y)| {
            u32::from(swapped.coverage[((cell.y + y) * swapped.width + cell.x + x) as usize])
        })
        .sum();
    assert!(ink > 0, "the substitute is drawn into the atlas");
}

/// An outlined face takes opacity from the body mask alone (`ui.wesl`, the two passes), so an added
/// cell whose mask were solid would draw as a filled box. Pulse PS2's menu face is one.
#[test]
fn an_outlined_face_keeps_a_substitutes_empty_pixels_empty() {
    let font = oag_texture::fnt::Font {
        kerning: Vec::new(),
        line_height: 8,
        unknown: 0,
        width: 8,
        height: 8,
        palette: vec![[0, 0, 0, 0], [255, 255, 255, 255], [0, 0, 0, 255]],
        indices: vec![1; 64],
        glyphs: vec![oag_texture::fnt::Glyph {
            codepoint: u16::from(b'A'),
            width: 8,
            height: 8,
            u0: 0,
            u1: 8,
            v0: 0,
            v1: 8,
            advance: 8,
            bearing: 0,
        }],
    };
    assert!(font.is_outlined(), "the fixture must be an outlined font");
    let swapped = Atlas::from_font(&font).with_prompts(&PROMPTS);
    let cell = swapped
        .cell(sub_char(0, art_index("xbox-a").unwrap()))
        .expect("a cell was added");
    for y in 0..cell.height {
        for x in 0..cell.width {
            let at = ((cell.y + y) * swapped.width + cell.x + x) as usize;
            assert_eq!(swapped.luma[at], swapped.coverage[at], "at +{x},+{y}");
        }
    }
    let at = (cell.y * swapped.width + cell.x) as usize;
    assert_eq!(swapped.coverage[at], 0, "the fixture's corner is empty");
}

#[test]
fn a_stand_in_the_atlas_lacks_gets_no_cells() {
    let swapped = Atlas::build().with_prompts(&Prompts {
        scope: Scope::AnyFace,
        glyphs: &[('\u{3b5}', Prompt::Cross)],
    });
    assert!(swapped.cell(sub_char(0, 0)).is_none());
}

#[test]
fn applying_a_substitution_swaps_only_the_stand_ins() {
    let cross = art_index("sony-a").unwrap();
    let substitution = Substitution::none().with(&PROMPTS, 0, Some(cross), Prompt::Cross);
    let out = substitution.apply("PRESS A TO GO", false);
    assert_eq!(out.chars().filter(|c| *c == 'A').count(), 0);
    assert_eq!(out.chars().count(), "PRESS A TO GO".chars().count());
    assert!(out.contains(sub_char(0, cross)));
    assert!(matches!(
        Substitution::none().apply("PRESS A", false),
        Cow::Borrowed(_)
    ));
}

#[test]
fn a_buttons_face_table_leaves_other_faces_alone() {
    const TABLE: Prompts = Prompts {
        scope: Scope::ButtonsFace,
        glyphs: &[('A', Prompt::Cross)],
    };
    let substitution = Substitution::none().with(&TABLE, 0, art_index("xbox-a"), Prompt::Cross);
    assert_eq!(substitution.apply("A", false), "A");
    assert_ne!(substitution.apply("A", true), "A");
}

#[test]
fn the_button_a_glyph_depicts_is_the_one_drawn_not_the_one_written() {
    const TABLE: Prompts = Prompts {
        scope: Scope::AnyFace,
        glyphs: &[('A', Prompt::Circle), ('B', Prompt::Triangle)],
    };
    let reading = Substitution::reading(&TABLE);
    assert!(reading.is_none() && reading.reads_prompts());
    assert_eq!(reading.button_drawn('A', false), Some(Prompt::Circle));
    assert_eq!(reading.button_drawn('Z', false), None);
    let swapped = Substitution::exchanging(&TABLE, Prompt::Circle, Prompt::Triangle);
    assert_eq!(swapped.button_drawn('A', false), Some(Prompt::Triangle));
    assert_eq!(swapped.button_drawn('B', false), Some(Prompt::Circle));
    let art = Substitution::reading(&TABLE).with(&TABLE, 0, art_index("xbox-a"), Prompt::Triangle);
    assert_eq!(art.button_drawn('A', false), Some(Prompt::Triangle));
    assert_eq!(
        art.button_drawn('B', false),
        Some(Prompt::Triangle),
        "a stand-in this substitution does not redraw is the disc's own"
    );
    assert!(!Substitution::none().reads_prompts());
}

/// A title with no button glyphs in any face (2048) gets PromptFont's PlayStation cells under its
/// stand-ins, and the substitutes beside them; a face that carries none under another scope is
/// left alone.
#[test]
fn a_drawn_scope_gives_a_face_without_the_glyph_its_stand_in() {
    const DRAWN: Prompts = Prompts {
        scope: Scope::Drawn,
        glyphs: &[('ε', Prompt::Cross)],
    };
    let atlas = Atlas::build();
    let line = atlas.cell('H').unwrap().height;
    let drawn = atlas.with_prompts(&DRAWN);
    let cell = drawn.cell('ε').expect("a stand-in cell was made");
    assert_eq!(cell.height, line, "a box the face's line high");
    let ink: u32 = (0..cell.height)
        .flat_map(|y| (0..cell.width).map(move |x| (x, y)))
        .map(|(x, y)| u32::from(drawn.coverage[((cell.y + y) * drawn.width + cell.x + x) as usize]))
        .sum();
    assert!(ink > 0);
    assert!(
        drawn
            .cell(sub_char(0, art_index("xbox-a").unwrap()))
            .is_some()
    );
    let plain = Atlas::build().with_prompts(&Prompts {
        scope: Scope::AnyFace,
        ..DRAWN
    });
    assert_eq!(plain.height, Atlas::build().height);
}
