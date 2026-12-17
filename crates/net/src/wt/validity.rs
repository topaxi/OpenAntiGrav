//! When a certificate ends: the `notAfter` of an X.509 certificate's `TBSCertificate`
//! (RFC 5280, 4.1.2.5), the one field the status file needs of it.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

const SEQUENCE: u8 = 0x30;
const INTEGER: u8 = 0x02;
const VERSION: u8 = 0xa0;
const UTC_TIME: u8 = 0x17;
const GENERALIZED_TIME: u8 = 0x18;

/// The first element of `der` as `(tag, content, what follows)`.
fn element(der: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let (&tag, rest) = der.split_first()?;
    let (&first, rest) = rest.split_first()?;
    let (length, rest) = if first < 0x80 {
        (usize::from(first), rest)
    } else {
        let count = usize::from(first & 0x7f);
        if count == 0 || count > 4 || rest.len() < count {
            return None;
        }
        let (bytes, rest) = rest.split_at(count);
        let length = bytes.iter().fold(0usize, |n, &b| (n << 8) | usize::from(b));
        (length, rest)
    };
    let (content, after) = rest.split_at_checked(length)?;
    Some((tag, content, after))
}

/// The content of the element `tag` at the front of `der`, and what follows it.
fn take(der: &[u8], tag: u8) -> Option<(&[u8], &[u8])> {
    element(der).and_then(|(found, content, after)| (found == tag).then_some((content, after)))
}

/// When the DER certificate `der` stops being valid.
pub(super) fn not_after(der: &[u8]) -> Option<SystemTime> {
    let (certificate, _) = take(der, SEQUENCE)?;
    let (mut tbs, _) = take(certificate, SEQUENCE)?;
    if let Some((_, rest)) = take(tbs, VERSION) {
        tbs = rest;
    }
    let (_serial, tbs) = take(tbs, INTEGER)?;
    let (_algorithm, tbs) = take(tbs, SEQUENCE)?;
    let (_issuer, tbs) = take(tbs, SEQUENCE)?;
    let (validity, _) = take(tbs, SEQUENCE)?;
    let (_, _, not_after) = element(validity)?;
    let (tag, text, _) = element(not_after)?;
    time(tag, std::str::from_utf8(text).ok()?)
}

/// `YYMMDDHHMMSSZ` or `YYYYMMDDHHMMSSZ`, the two forms RFC 5280 allows.
fn time(tag: u8, text: &str) -> Option<SystemTime> {
    let digits = text.strip_suffix('Z')?;
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let (year, rest) = match (tag, digits.len()) {
        (UTC_TIME, 12) => {
            let year: u32 = digits[..2].parse().ok()?;
            (
                if year < 50 { 2000 + year } else { 1900 + year },
                &digits[2..],
            )
        }
        (GENERALIZED_TIME, 14) => (digits[..4].parse().ok()?, &digits[4..]),
        _ => return None,
    };
    let stamp = format!(
        "{year:04}-{}-{}T{}:{}:{}.000Z",
        &rest[..2],
        &rest[2..4],
        &rest[4..6],
        &rest[6..8],
        &rest[8..10]
    );
    // A certificate with no end says 9999-12-31, past what some systems' clocks hold.
    oag_log::stamp::parse(&stamp)
        .or_else(|| UNIX_EPOCH.checked_add(Duration::from_secs(u64::MAX >> 30)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn certificate(not_after: (i32, u8, u8)) -> Vec<u8> {
        let key = rcgen::KeyPair::generate().expect("a key");
        let mut params = rcgen::CertificateParams::new(vec!["localhost".into()]).expect("params");
        params.not_after = rcgen::date_time_ymd(not_after.0, not_after.1, not_after.2);
        params.self_signed(&key).expect("signs").der().to_vec()
    }

    #[test]
    fn the_end_of_a_certificate_is_read_in_both_time_forms() {
        for (date, expected) in [
            ((2031, 3, 4), "2031-03-04T00:00:00.000Z"),
            // From 2050 on the field is a GeneralizedTime.
            ((2071, 12, 31), "2071-12-31T00:00:00.000Z"),
        ] {
            let end = not_after(&certificate(date)).expect("read");
            assert_eq!(oag_log::stamp::format(end), expected);
        }
    }

    #[test]
    fn bytes_that_are_no_certificate_have_no_end() {
        assert_eq!(not_after(&[]), None);
        assert_eq!(not_after(b"not a certificate"), None);
        let cut = certificate((2031, 3, 4));
        assert_eq!(not_after(&cut[..cut.len() / 2]), None);
    }
}
