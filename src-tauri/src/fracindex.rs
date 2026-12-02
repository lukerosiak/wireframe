//! Fractional indexing: order keys that always leave room between neighbours,
//! so reordering a topic rewrites only that topic's file.
//!
//! Keys are base-62 fractions (digits `0-9A-Za-z`, which sort the same in
//! ASCII) that never end in `0`. Adapted from the algorithm in
//! <https://observablehq.com/@dgreensp/implementing-fractional-indexing>.

const DIGITS: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

fn digit(c: u8) -> usize {
    DIGITS.iter().position(|&d| d == c).unwrap_or(0)
}

/// Midpoint of fractions `a` (empty = 0) and `b` (None = 1). Requires a < b.
fn midpoint(a: &[u8], b: Option<&[u8]>) -> Vec<u8> {
    if let Some(b) = b {
        // Strip the common prefix (treating missing digits of `a` as 0).
        let mut n = 0;
        while n < b.len() && a.get(n).copied().unwrap_or(b'0') == b[n] {
            n += 1;
        }
        if n > 0 {
            let mut out = b[..n].to_vec();
            out.extend(midpoint(a.get(n..).unwrap_or(&[]), Some(&b[n..])));
            return out;
        }
    }
    let da = a.first().map(|&c| digit(c)).unwrap_or(0);
    let db = b.and_then(|b| b.first()).map(|&c| digit(c)).unwrap_or(DIGITS.len());
    if db - da > 1 {
        vec![DIGITS[(da + db + 1) / 2]]
    } else if let Some(b) = b.filter(|b| b.len() > 1) {
        b[..1].to_vec()
    } else {
        let mut out = vec![DIGITS[da]];
        out.extend(midpoint(a.get(1..).unwrap_or(&[]), None));
        out
    }
}

fn valid(k: &str) -> bool {
    !k.is_empty() && !k.ends_with('0') && k.bytes().all(|c| DIGITS.contains(&c))
}

/// A key strictly between `a` and `b` (either may be None = open end).
///
/// Invalid or out-of-order inputs (e.g. two siblings given the same key by
/// concurrent edits on different machines) degrade gracefully: the result is
/// still a valid key after `a`.
pub fn key_between(a: Option<&str>, b: Option<&str>) -> String {
    let a = a.filter(|k| valid(k)).unwrap_or("");
    let b = b.filter(|k| valid(k) && *k > a);
    String::from_utf8(midpoint(a.as_bytes(), b.map(str::as_bytes))).expect("ascii")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basics() {
        assert_eq!(key_between(None, None), "V");
        assert!(key_between(Some("V"), None).as_str() > "V");
        assert!(key_between(None, Some("V")).as_str() < "V");
        let k = key_between(Some("a"), Some("b"));
        assert!("a" < k.as_str() && k.as_str() < "b", "{k}");
        let k = key_between(Some("zz"), None);
        assert!(k.as_str() > "zz", "{k}");
    }

    #[test]
    fn repeated_inserts_stay_ordered() {
        // Always insert right after the first key: forces keys to grow.
        let first = key_between(None, None);
        let mut next = key_between(Some(&first), None);
        for _ in 0..200 {
            let k = key_between(Some(&first), Some(&next));
            assert!(first < k && k < next, "{first} < {k} < {next}");
            assert!(valid(&k));
            next = k;
        }
        // Always insert at the front.
        let mut head = key_between(None, None);
        for _ in 0..200 {
            let k = key_between(None, Some(&head));
            assert!(k < head && valid(&k), "{k} < {head}");
            head = k;
        }
    }

    #[test]
    fn equal_neighbours_degrade() {
        let k = key_between(Some("a"), Some("a"));
        assert!(k.as_str() > "a");
    }
}
