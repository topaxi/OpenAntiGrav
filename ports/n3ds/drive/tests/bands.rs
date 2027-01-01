//! A menu's sheet cut into bands: each picture is read from its own band, at its place in it.

use n3ds_drive::painter::{Fit, Page, Pictures, Vertex, lay_menu};
use n3ds_drive::ui::Screen;
use oag_ui::font::builtin;
use oag_ui::frontend::Draw;
use oag_ui::prompt::Substitution;
use oag_ui::quads::{Faces, HudStretch};

#[test]
fn a_picture_far_down_the_sheet_is_read_from_its_band() {
    let none = Substitution::none();
    let atlas = builtin();
    let faces = Faces {
        atlas,
        face_atlas: None,
        face_role: None,
        buttons_atlas: None,
        buttons_role: "",
        substitution: &none,
        hud: HudStretch::default(),
    };
    let pictures = Pictures {
        sheet: (400, 3000),
        cuts: &[(0, 1000), (1000, 2000), (2000, 3000)],
        faces: [(atlas.width, atlas.height); 3],
        widths: &[],
    };
    let list = [Draw::Sprite {
        rect: [0.0, 0.0, 100.0, 50.0],
        uv: [0.0, 2100.0, 400.0, 200.0],
        color: [1.0; 4],
    }];
    let mut into = vec![Vertex::default(); 64];
    let mut runs = Vec::new();
    let fit = Fit::of((480.0, 272.0), (400.0, 240.0));
    let used = lay_menu(
        &mut Screen::default(),
        &list,
        &faces,
        &pictures,
        fit,
        &mut into,
        &mut runs,
    );
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].page, Page::Band(2));
    // Rows 100..300 of a 1000-row band padded to 1024, and the whole 400 of 512 across.
    for vertex in &into[..used] {
        let [u, v] = vertex.uv;
        assert!(
            [0.0, 400.0 / 512.0].iter().any(|e| (u - e).abs() < 1e-4),
            "u {u}"
        );
        let rows = (1.0 - v) * 1024.0;
        assert!(
            [100.0, 300.0].iter().any(|e| (rows - e).abs() < 1e-2),
            "row {rows}"
        );
    }
}

#[test]
fn a_band_of_its_own_texture_is_read_across_its_own_width() {
    let none = Substitution::none();
    let atlas = builtin();
    let faces = Faces {
        atlas,
        face_atlas: None,
        face_role: None,
        buttons_atlas: None,
        buttons_role: "",
        substitution: &none,
        hud: HudStretch::default(),
    };
    // A sheet of 512 rows, with a picture of 128 by 64 standing below it.
    let pictures = Pictures {
        sheet: (512, 512),
        cuts: &[(0, 512), (512, 576)],
        widths: &[512, 128],
        faces: [(atlas.width, atlas.height); 3],
    };
    let list = [Draw::Sprite {
        rect: [0.0, 0.0, 128.0, 64.0],
        uv: [0.0, 512.0, 128.0, 64.0],
        color: [1.0; 4],
    }];
    let mut into = vec![Vertex::default(); 64];
    let mut runs = Vec::new();
    let fit = Fit::of((480.0, 272.0), (400.0, 240.0));
    let used = lay_menu(
        &mut Screen::default(),
        &list,
        &faces,
        &pictures,
        fit,
        &mut into,
        &mut runs,
    );
    assert_eq!(runs[0].page, Page::Band(1));
    for vertex in &into[..used] {
        let [u, v] = vertex.uv;
        assert!([0.0, 1.0].iter().any(|e| (u - e).abs() < 1e-4), "u {u}");
        assert!([0.0, 1.0].iter().any(|e| (v - e).abs() < 1e-4), "v {v}");
    }
}
