use super::*;

#[test]
fn a_stills_view_is_named_by_its_file() {
    let view = |name: &str| View::of(&format!(r"Data\Ships\Feisar\Images\{name}"));
    assert_eq!(view("feisar3D.mip"), Some(View::ThreeQuarter));
    assert_eq!(view("agsside.mip"), Some(View::Side));
    assert_eq!(view("Medieviltop.mip"), Some(View::Top));
    assert_eq!(view("logo.mip"), None);
}

#[test]
fn a_sample_covered_reads_the_same_over_both_colours() {
    let (width, height) = (SIZE.0 * SAMPLES, SIZE.1 * SAMPLES);
    let texels = (width * height) as usize;
    let mut on_black = [0, 0, 0, 255].repeat(texels);
    let mut on_white = [255, 255, 255, 255].repeat(texels);
    // Half of the first pixel's samples are the hull's.
    for sy in 0..SAMPLES {
        for sx in 0..SAMPLES / 2 {
            let at = (sy * width + sx) as usize * 4;
            for buffer in [&mut on_black, &mut on_white] {
                buffer[at..at + 3].copy_from_slice(&[10, 20, 30]);
            }
        }
    }

    let out = resolve(&on_black, &on_white);

    assert_eq!(out[..4], [10, 20, 30, 127]);
    assert_eq!(out[4..8], [0, 0, 0, 0]);
}

#[test]
fn the_outline_is_the_drawn_extent() {
    let mut picture = vec![0u8; 8 * 4 * 4];
    for (x, y) in [(2, 1), (5, 2)] {
        picture[(y * 8 + x) * 4 + 3] = 255;
    }
    assert_eq!(outline(&picture, 8), Some([2.0, 1.0, 6.0, 3.0]));
    assert_eq!(outline(&[0; 16], 2), None);
}
