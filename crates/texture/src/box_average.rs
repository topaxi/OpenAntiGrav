//! A box filter that shrinks an RGBA8888 picture to any smaller size.

/// `src` (`sw`x`sh` RGBA) box-averaged to exactly `dw`x`dh`: each output pixel
/// the mean of the source pixels its cell covers.
pub fn box_average(src: &[u8], sw: u32, sh: u32, dw: u32, dh: u32) -> Vec<u8> {
    let span = |at: u32, from: u32, to: u32| {
        let start = (u64::from(at) * u64::from(from) / u64::from(to)) as u32;
        let end = (u64::from(at + 1) * u64::from(from) / u64::from(to)) as u32;
        start..end.max(start + 1).min(from)
    };
    let mut out = Vec::with_capacity((dw * dh * 4) as usize);
    for y in 0..dh {
        for x in 0..dw {
            let mut sum = [0u32; 4];
            let mut count = 0u32;
            for sy in span(y, sh, dh) {
                for sx in span(x, sw, dw) {
                    let at = ((sy * sw + sx) * 4) as usize;
                    for (total, value) in sum.iter_mut().zip(&src[at..at + 4]) {
                        *total += u32::from(*value);
                    }
                    count += 1;
                }
            }
            out.extend(sum.map(|total| ((total + count / 2) / count) as u8));
        }
    }
    out
}
