//! XXH3-64 (seed 0, default secret): the hash PCSX2's texture replacement names
//! a texture and a palette by.
//!
//! Written out here for the same reason as [`crate::xxhash`]: it is a page of
//! integer arithmetic and `oag-texture` carries no hashing dependency. The tests
//! pin it to reference digests of `xxhash` 0.8 at the length that starts every
//! code path (0, 1-3, 4-8, 9-16, 17-128, 129-240, and the striped loop with and
//! without a partial last block).

const P32_1: u64 = 0x9E37_79B1;
const P32_2: u64 = 0x85EB_CA77;
const P32_3: u64 = 0xC2B2_AE3D;
const P64_1: u64 = 0x9E37_79B1_85EB_CA87;
const P64_2: u64 = 0xC2B2_AE3D_27D4_EB4F;
const P64_3: u64 = 0x1656_67B1_9E37_79F9;
const P64_4: u64 = 0x85EB_CA77_C2B2_AE63;
const P64_5: u64 = 0x27D4_EB2F_1656_67C5;
const MX1: u64 = 0x1656_6791_9E37_79F9;
const MX2: u64 = 0x9FB2_1C65_1E98_DF25;

const SECRET: [u8; 192] = [
    0xb8, 0xfe, 0x6c, 0x39, 0x23, 0xa4, 0x4b, 0xbe, 0x7c, 0x01, 0x81, 0x2c, 0xf7, 0x21, 0xad, 0x1c,
    0xde, 0xd4, 0x6d, 0xe9, 0x83, 0x90, 0x97, 0xdb, 0x72, 0x40, 0xa4, 0xa4, 0xb7, 0xb3, 0x67, 0x1f,
    0xcb, 0x79, 0xe6, 0x4e, 0xcc, 0xc0, 0xe5, 0x78, 0x82, 0x5a, 0xd0, 0x7d, 0xcc, 0xff, 0x72, 0x21,
    0xb8, 0x08, 0x46, 0x74, 0xf7, 0x43, 0x24, 0x8e, 0xe0, 0x35, 0x90, 0xe6, 0x81, 0x3a, 0x26, 0x4c,
    0x3c, 0x28, 0x52, 0xbb, 0x91, 0xc3, 0x00, 0xcb, 0x88, 0xd0, 0x65, 0x8b, 0x1b, 0x53, 0x2e, 0xa3,
    0x71, 0x64, 0x48, 0x97, 0xa2, 0x0d, 0xf9, 0x4e, 0x38, 0x19, 0xef, 0x46, 0xa9, 0xde, 0xac, 0xd8,
    0xa8, 0xfa, 0x76, 0x3f, 0xe3, 0x9c, 0x34, 0x3f, 0xf9, 0xdc, 0xbb, 0xc7, 0xc7, 0x0b, 0x4f, 0x1d,
    0x8a, 0x51, 0xe0, 0x4b, 0xcd, 0xb4, 0x59, 0x31, 0xc8, 0x9f, 0x7e, 0xc9, 0xd9, 0x78, 0x73, 0x64,
    0xea, 0xc5, 0xac, 0x83, 0x34, 0xd3, 0xeb, 0xc3, 0xc5, 0x81, 0xa0, 0xff, 0xfa, 0x13, 0x63, 0xeb,
    0x17, 0x0d, 0xdd, 0x51, 0xb7, 0xf0, 0xda, 0x49, 0xd3, 0x16, 0x55, 0x26, 0x29, 0xd4, 0x68, 0x9e,
    0x2b, 0x16, 0xbe, 0x58, 0x7d, 0x47, 0xa1, 0xfc, 0x8f, 0xf8, 0xb8, 0xd1, 0x7a, 0xd0, 0x31, 0xce,
    0x45, 0xcb, 0x3a, 0x8f, 0x95, 0x16, 0x04, 0x28, 0xaf, 0xd7, 0xfb, 0xca, 0xbb, 0x4b, 0x40, 0x7e,
];

const STRIPE: usize = 64;
const SECRET_CONSUME_RATE: usize = 8;
const BLOCK_STRIPES: usize = (192 - STRIPE) / SECRET_CONSUME_RATE;
const BLOCK_LEN: usize = STRIPE * BLOCK_STRIPES;

fn r32(b: &[u8], at: usize) -> u64 {
    u64::from(u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]))
}

fn r64(b: &[u8], at: usize) -> u64 {
    let mut a = [0u8; 8];
    a.copy_from_slice(&b[at..at + 8]);
    u64::from_le_bytes(a)
}

fn fold(a: u64, b: u64) -> u64 {
    let p = u128::from(a) * u128::from(b);
    (p as u64) ^ ((p >> 64) as u64)
}

fn xxh64_avalanche(mut h: u64) -> u64 {
    h ^= h >> 33;
    h = h.wrapping_mul(P64_2);
    h ^= h >> 29;
    h = h.wrapping_mul(P64_3);
    h ^ (h >> 32)
}

fn avalanche(mut h: u64) -> u64 {
    h ^= h >> 37;
    h = h.wrapping_mul(MX1);
    h ^ (h >> 32)
}

fn rrmxmx(mut h: u64, len: u64) -> u64 {
    h ^= h.rotate_left(49) ^ h.rotate_left(24);
    h = h.wrapping_mul(MX2);
    h ^= (h >> 35).wrapping_add(len);
    h = h.wrapping_mul(MX2);
    h ^ (h >> 28)
}

fn mix16(input: &[u8], at: usize, secret_at: usize) -> u64 {
    fold(
        r64(input, at) ^ r64(&SECRET, secret_at),
        r64(input, at + 8) ^ r64(&SECRET, secret_at + 8),
    )
}

fn accumulate(acc: &mut [u64; 8], input: &[u8], at: usize, secret_at: usize) {
    for i in 0..8 {
        let v = r64(input, at + 8 * i);
        let k = v ^ r64(&SECRET, secret_at + 8 * i);
        acc[i ^ 1] = acc[i ^ 1].wrapping_add(v);
        acc[i] = acc[i].wrapping_add((k & 0xFFFF_FFFF).wrapping_mul(k >> 32));
    }
}

fn scramble(acc: &mut [u64; 8]) {
    for (i, a) in acc.iter_mut().enumerate() {
        let mut v = *a;
        v ^= v >> 47;
        v ^= r64(&SECRET, 192 - STRIPE + 8 * i);
        *a = v.wrapping_mul(P32_1);
    }
}

fn long(input: &[u8]) -> u64 {
    let len = input.len();
    let mut acc = [P32_3, P64_1, P64_2, P64_3, P64_4, P32_2, P64_5, P32_1];
    let blocks = (len - 1) / BLOCK_LEN;
    for n in 0..blocks {
        for s in 0..BLOCK_STRIPES {
            accumulate(
                &mut acc,
                input,
                n * BLOCK_LEN + s * STRIPE,
                s * SECRET_CONSUME_RATE,
            );
        }
        scramble(&mut acc);
    }
    let stripes = ((len - 1) - BLOCK_LEN * blocks) / STRIPE;
    for s in 0..stripes {
        accumulate(
            &mut acc,
            input,
            blocks * BLOCK_LEN + s * STRIPE,
            s * SECRET_CONSUME_RATE,
        );
    }
    accumulate(&mut acc, input, len - STRIPE, 192 - STRIPE - 7);
    let mut r = (len as u64).wrapping_mul(P64_1);
    for i in 0..4 {
        r = r.wrapping_add(fold(
            acc[2 * i] ^ r64(&SECRET, 11 + 16 * i),
            acc[2 * i + 1] ^ r64(&SECRET, 11 + 16 * i + 8),
        ));
    }
    avalanche(r)
}

/// XXH3-64 of `input`, seed 0, the library's default secret.
#[must_use]
pub fn xxh3_64(input: &[u8]) -> u64 {
    let len = input.len();
    let l = len as u64;
    match len {
        0 => xxh64_avalanche(r64(&SECRET, 56) ^ r64(&SECRET, 64)),
        1..=3 => {
            let combined = (u64::from(input[0]) << 16)
                | (u64::from(input[len >> 1]) << 24)
                | u64::from(input[len - 1])
                | (l << 8);
            let flip = (r32(&SECRET, 0) ^ r32(&SECRET, 4)) as u32;
            xxh64_avalanche(u64::from(combined as u32) ^ u64::from(flip))
        }
        4..=8 => {
            let (a, b) = (r32(input, 0), r32(input, len - 4));
            let flip = r64(&SECRET, 8) ^ r64(&SECRET, 16);
            rrmxmx((b.wrapping_add(a << 32)) ^ flip, l)
        }
        9..=16 => {
            let lo = r64(input, 0) ^ (r64(&SECRET, 24) ^ r64(&SECRET, 32));
            let hi = r64(input, len - 8) ^ (r64(&SECRET, 40) ^ r64(&SECRET, 48));
            let acc = l
                .wrapping_add(lo.swap_bytes())
                .wrapping_add(hi)
                .wrapping_add(fold(lo, hi));
            avalanche(acc)
        }
        17..=128 => {
            let mut acc = l.wrapping_mul(P64_1);
            if len > 32 {
                if len > 64 {
                    if len > 96 {
                        acc = acc.wrapping_add(mix16(input, 48, 96));
                        acc = acc.wrapping_add(mix16(input, len - 64, 112));
                    }
                    acc = acc.wrapping_add(mix16(input, 32, 64));
                    acc = acc.wrapping_add(mix16(input, len - 48, 80));
                }
                acc = acc.wrapping_add(mix16(input, 16, 32));
                acc = acc.wrapping_add(mix16(input, len - 32, 48));
            }
            acc = acc.wrapping_add(mix16(input, 0, 0));
            acc = acc.wrapping_add(mix16(input, len - 16, 16));
            avalanche(acc)
        }
        129..=240 => {
            let mut acc = l.wrapping_mul(P64_1);
            for i in 0..8 {
                acc = acc.wrapping_add(mix16(input, 16 * i, 16 * i));
            }
            acc = avalanche(acc);
            for i in 8..len / 16 {
                acc = acc.wrapping_add(mix16(input, 16 * i, 16 * (i - 8) + 3));
            }
            acc = acc.wrapping_add(mix16(input, len - 16, 136 - 17));
            avalanche(acc)
        }
        _ => long(input),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `xxhash.xxh3_64_intdigest(bytes((i * 7 + 3) & 255 for i in range(n)))`.
    const REFERENCE: [(usize, u64); 33] = [
        (0, 0x2D06800538D394C2),
        (1, 0x13E608BC156DEFED),
        (2, 0x1C9074B93943B86C),
        (3, 0xA9088DDA485B481C),
        (4, 0x6D9253B16C8B1ED3),
        (5, 0x998620E10E3A4B37),
        (8, 0x60539DB630471163),
        (9, 0xFEFF668361D723A8),
        (16, 0xB8C859B0F030B585),
        (17, 0x714A04408E79B80F),
        (32, 0x19FF4EE1D6BA1A55),
        (33, 0x3E44983AD21679C8),
        (64, 0x287EB1FA9E4BE2C1),
        (65, 0x829218DE4D798646),
        (96, 0xF084E7CFBC624743),
        (97, 0x1DAA83271A8E7B7C),
        (128, 0x67425A03650261BF),
        (129, 0xC664BF3311C6ABC4),
        (200, 0x746CD0025327BF5B),
        (240, 0x64556DC6B462A6CF),
        (241, 0x8BEADD3A8874FE17),
        (255, 0xB67B6637A76E6C39),
        (256, 0x3C38817F6D79C0DA),
        (1023, 0xD26986A0B85DCC44),
        (1024, 0x9B81661C641C72B1),
        (1025, 0x806C2072ED713576),
        (2047, 0xE36FCECAA2C0ECBA),
        (2048, 0xABE604813BA62ED1),
        (2049, 0x55AED42C9F1554B6),
        (3000, 0xC89178BB873C6B3D),
        (4096, 0xD7428746842BE37E),
        (10000, 0xFCD0ECBA1A48462D),
        (65536, 0x5D03B43B14C75500),
    ];

    fn sample(n: usize) -> Vec<u8> {
        (0..n).map(|i| ((i * 7 + 3) & 255) as u8).collect()
    }

    #[test]
    fn matches_the_reference_digests() {
        for (n, want) in REFERENCE {
            assert_eq!(xxh3_64(&sample(n)), want, "length {n}");
        }
    }
}
