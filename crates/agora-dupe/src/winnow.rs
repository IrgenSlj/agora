//! Fingerprints by winnowing.

use crate::lexer::{Kind, Token};

const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const PRIME: u64 = 0x0000_0100_0000_01b3;

/// FNV-1a over bytes, continuing from `h`.
fn fnv(mut h: u64, bytes: &[u8]) -> u64 {
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(PRIME);
    }
    h
}

fn token_hash(kind: Kind) -> u64 {
    match kind {
        Kind::Ident => fnv(OFFSET, b"i"),
        Kind::Literal => fnv(OFFSET, b"l"),
        Kind::Lifetime => fnv(OFFSET, b"t"),
        Kind::Keyword(k) => fnv(fnv(OFFSET, b"k"), k.as_bytes()),
        Kind::Punct(c) => {
            let mut buf = [0u8; 4];
            fnv(fnv(OFFSET, b"p"), c.encode_utf8(&mut buf).as_bytes())
        }
    }
}

/// The fingerprints of a token list: pairs of a hash and the index of the first token.
///
/// Every run of `k` tokens is hashed. In every window of `w` hashes the smallest is kept;
/// on a tie the rightmost. Each kept hash appears once. A run of at least `w + k - 1`
/// tokens that two lists share always gives them a fingerprint in common.
/// A `k` or `w` of 0 counts as 1.
pub fn fingerprints(tokens: &[Token], k: usize, w: usize) -> Vec<(u64, usize)> {
    let (k, w) = (k.max(1), w.max(1));
    if tokens.len() < k {
        return Vec::new();
    }
    let each: Vec<u64> = tokens.iter().map(|t| token_hash(t.kind)).collect();
    let grams: Vec<u64> = each
        .windows(k)
        .map(|run| run.iter().fold(OFFSET, |h, t| fnv(h, &t.to_le_bytes())))
        .collect();
    let width = w.min(grams.len());
    let mut out: Vec<(u64, usize)> = Vec::new();
    for start in 0..=(grams.len() - width) {
        let mut best = start;
        for i in start..start + width {
            if grams[i] <= grams[best] {
                best = i;
            }
        }
        if out.last().map(|l| l.1) != Some(best) {
            out.push((grams[best], best));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::tokens;

    /// A stream of punctuation tokens from a simple generator.
    fn noise(seed: u64, n: usize) -> Vec<Token> {
        let mut x = seed;
        (0..n)
            .map(|_| {
                x = x
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                let c = char::from(b'!' + ((x >> 33) % 60) as u8);
                Token {
                    kind: Kind::Punct(c),
                    line: 1,
                }
            })
            .collect()
    }

    #[test]
    fn a_shared_run_of_w_plus_k_minus_one_is_found() {
        let (k, w) = (8, 5);
        let shared = noise(1, w + k - 1);
        for (pa, pb) in [(0, 0), (3, 17), (20, 1), (7, 7)] {
            let mut a = noise(2, pa);
            a.extend(&shared);
            a.extend(noise(3, 12));
            let mut b = noise(4, pb);
            b.extend(&shared);
            b.extend(noise(5, 9));
            let fa = fingerprints(&a, k, w);
            let fb = fingerprints(&b, k, w);
            assert!(
                fa.iter().any(|x| fb.iter().any(|y| x.0 == y.0)),
                "no shared fingerprint at offsets {pa}, {pb}"
            );
        }
    }

    #[test]
    fn short_input_gives_nothing_and_each_position_once() {
        assert!(fingerprints(&tokens("fn f() {}"), 30, 20).is_empty());
        let t = noise(9, 200);
        let f = fingerprints(&t, 5, 4);
        let mut pos: Vec<usize> = f.iter().map(|x| x.1).collect();
        let n = pos.len();
        pos.dedup();
        assert_eq!(n, pos.len());
        assert!(!f.is_empty());
    }
}
