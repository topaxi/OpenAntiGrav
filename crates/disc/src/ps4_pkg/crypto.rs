//! The primitives a PS4 package needs beyond AES: SHA-256, HMAC-SHA-256, the RSA
//! unwrap and AES-XTS. Written here rather than pulled in: SHA-256 runs over a few
//! hundred bytes per package, and XTS is a loop over the `aes` block cipher this
//! crate already uses for the PS3 layer.

use aes::Aes128;
use aes::cipher::array::Array;
use aes::cipher::inout::InOutBuf;
use aes::cipher::{BlockCipherDecrypt, BlockCipherEncrypt, KeyInit};
use num_bigint::BigUint;

use crate::sha256::sha256;

/// HMAC-SHA-256 of `data` under `key`.
pub fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut k = [0u8; 64];
    if key.len() > 64 {
        k[..32].copy_from_slice(&sha256(key));
    } else {
        k[..key.len()].copy_from_slice(key);
    }
    let mut inner: Vec<u8> = k.iter().map(|b| b ^ 0x36).collect();
    inner.extend_from_slice(data);
    let mut outer: Vec<u8> = k.iter().map(|b| b ^ 0x5c).collect();
    outer.extend_from_slice(&sha256(&inner));
    sha256(&outer)
}

/// Raw RSA with a big-endian private exponent and modulus, then PKCS#1 v1.5
/// type-2 unpadding (`00 02 <nonzero> 00 payload`). `None` when the padding is
/// wrong, which is how a wrong key or a damaged entry shows.
pub fn rsa_decrypt(ciphertext: &[u8], d: &[u8], n: &[u8]) -> Option<Vec<u8>> {
    let n = BigUint::from_bytes_be(n);
    let m = BigUint::from_bytes_be(ciphertext).modpow(&BigUint::from_bytes_be(d), &n);
    let width = 256;
    let raw = m.to_bytes_be();
    if raw.len() > width {
        return None;
    }
    let mut em = vec![0u8; width - raw.len()];
    em.extend_from_slice(&raw);
    if em[0] != 0 || em[1] != 2 {
        return None;
    }
    let sep = em[2..].iter().position(|&b| b == 0)? + 2;
    if sep < 10 {
        return None;
    }
    Some(em[sep + 1..].to_vec())
}

/// `m^e mod n`, for the self-checks of a transcribed key.
pub fn rsa_public(m: &[u8], n: &[u8]) -> Vec<u8> {
    BigUint::from_bytes_be(m)
        .modpow(&BigUint::from(65_537u32), &BigUint::from_bytes_be(n))
        .to_bytes_be()
}

/// AES-128-CBC decryption, no padding.
pub fn aes_cbc_decrypt(data: &mut [u8], key: &[u8; 16], iv: &[u8; 16]) {
    let cipher = Aes128::new(Array::cast_from_core(key));
    let mut prev = *iv;
    for block in data.as_chunks_mut::<16>().0 {
        let cipher_block = *block;
        cipher.decrypt_block(Array::cast_from_core_mut(block));
        for (b, p) in block.iter_mut().zip(prev) {
            *b ^= p;
        }
        prev = cipher_block;
    }
}

/// Blocks in the largest sector `Xts::decrypt_sector` is given.
const XTS_BLOCKS: usize = 0x1000 / 16;

/// One AES-XTS-128 key pair, decrypting 4 KiB sectors the way the PS4's PFS does.
pub struct Xts {
    data: Aes128,
    tweak: Aes128,
}

impl std::fmt::Debug for Xts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Xts(keys redacted)")
    }
}

impl Xts {
    /// `tweak_key` encrypts the sector number, `data_key` the data.
    pub fn new(tweak_key: &[u8; 16], data_key: &[u8; 16]) -> Self {
        Self {
            data: Aes128::new(Array::cast_from_core(data_key)),
            tweak: Aes128::new(Array::cast_from_core(tweak_key)),
        }
    }

    /// Decrypts `sector` in place; `number` is the sector's index in the image.
    pub fn decrypt_sector(&self, sector: &mut [u8], number: u64) {
        let mut t = [0u8; 16];
        t[..8].copy_from_slice(&number.to_le_bytes());
        self.tweak.encrypt_block(Array::cast_from_core_mut(&mut t));
        // The tweak sequence is data-independent, so the whole sector is masked,
        // decrypted as one batch (the cipher pipelines blocks) and unmasked.
        assert!(
            sector.len() <= XTS_BLOCKS * 16,
            "sector longer than {} bytes",
            XTS_BLOCKS * 16
        );
        let mut tweak = u128::from_le_bytes(t);
        let mut masks = [0u128; XTS_BLOCKS];
        for (block, mask) in sector
            .as_chunks_mut::<16>()
            .0
            .iter_mut()
            .zip(masks.iter_mut())
        {
            *mask = tweak;
            *block = (u128::from_le_bytes(*block) ^ tweak).to_le_bytes();
            let carry = tweak >> 127;
            tweak = (tweak << 1) ^ (carry * 0x87);
        }
        let (batch, _) = InOutBuf::from(&mut sector[..]).into_chunks();
        self.data.decrypt_blocks_inout(batch);
        for (block, mask) in sector.as_chunks_mut::<16>().0.iter_mut().zip(masks) {
            *block = (u128::from_le_bytes(*block) ^ mask).to_le_bytes();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ps4_pkg::keys;

    fn hex(b: &[u8]) -> String {
        b.iter().map(|x| format!("{x:02x}")).collect()
    }

    #[test]
    fn hmac_rfc4231_case_2() {
        assert_eq!(
            hex(&hmac_sha256(b"Jefe", b"what do ya want for nothing?")),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
    }

    #[test]
    fn xts_ieee_vector_1() {
        let xts = Xts::new(&[0; 16], &[0; 16]);
        let mut ct = [
            0x91, 0x7c, 0xf6, 0x9e, 0xbd, 0x68, 0xb2, 0xec, 0x9b, 0x9f, 0xe9, 0xa3, 0xea, 0xdd,
            0xa6, 0x92, 0xcd, 0x43, 0xd2, 0xf5, 0x95, 0x98, 0xed, 0x85, 0x8c, 0x02, 0xc2, 0x65,
            0x2f, 0xbf, 0x92, 0x2e,
        ];
        xts.decrypt_sector(&mut ct, 0);
        assert_eq!(ct, [0u8; 32]);
    }

    #[test]
    fn transcribed_keys_round_trip() {
        for (d, n) in [
            (&keys::IMAGE_KEY_D, &keys::IMAGE_KEY_N),
            (&keys::ENTRY_KEY3_D, &keys::ENTRY_KEY3_N),
        ] {
            let m: Vec<u8> = (0..255u32).map(|i| (i * 7 + 3) as u8).collect();
            let c = rsa_public(&m, n);
            let mut padded = vec![0u8; 256 - c.len()];
            padded.extend_from_slice(&c);
            let back = BigUint::from_bytes_be(&padded)
                .modpow(&BigUint::from_bytes_be(d), &BigUint::from_bytes_be(n));
            assert_eq!(back, BigUint::from_bytes_be(&m));
        }
    }
}
