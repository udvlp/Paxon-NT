//! Reed-Solomon codes over GF(2^8) with the field polynomial x^8 + x^4 + x^3 + x^2 + 1
//! (0x11D), as FX.25 and IL2P use them: systematic, the check bytes after the data, the first
//! byte the highest power. Shortened codes (fewer than 255 bytes) are the full code with
//! zeros in front that are not sent.
//!
//! Decoding is the textbook way: syndromes, the error locator by Berlekamp-Massey, its roots
//! by a Chien search, the error values by Forney's formula.

/// The field polynomial without x^8.
const POLY: u16 = 0x11D;

/// Powers of the primitive element 2 (twice, to spare the modulo in products) and the
/// logarithms.
struct Tables {
    exp: [u8; 512],
    log: [u8; 256],
}

const fn tables() -> Tables {
    let mut exp = [0u8; 512];
    let mut log = [0u8; 256];
    let mut x: u16 = 1;
    let mut i = 0;
    while i < 255 {
        exp[i] = x as u8;
        exp[i + 255] = x as u8;
        log[x as usize] = i as u8;
        x <<= 1;
        if x & 0x100 != 0 {
            x ^= POLY;
        }
        i += 1;
    }
    exp[510] = exp[0];
    exp[511] = exp[1];
    Tables { exp, log }
}

const T: Tables = tables();

fn mul(a: u8, b: u8) -> u8 {
    if a == 0 || b == 0 {
        0
    } else {
        T.exp[usize::from(T.log[usize::from(a)]) + usize::from(T.log[usize::from(b)])]
    }
}

fn div(a: u8, b: u8) -> u8 {
    debug_assert!(b != 0);
    if a == 0 {
        0
    } else {
        T.exp[usize::from(T.log[usize::from(a)]) + 255 - usize::from(T.log[usize::from(b)])]
    }
}

/// The primitive element to the power `e` (any integer).
fn pow(e: i64) -> u8 {
    T.exp[e.rem_euclid(255) as usize]
}

/// p(x) at `x`, the coefficients lowest power first.
fn eval(p: &[u8], x: u8) -> u8 {
    p.iter().rev().fold(0, |acc, &c| mul(acc, x) ^ c)
}

/// A code with `nroots` check bytes whose generator has the roots α^first .. α^(first +
/// nroots - 1).
#[derive(Debug, Clone)]
pub(crate) struct Code {
    nroots: usize,
    first: i64,
    /// The generator, highest power first, without its leading 1.
    generator: Vec<u8>,
}

/// Why a block could not be corrected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Uncorrectable;

impl Code {
    pub(crate) fn new(nroots: usize, first: u8) -> Code {
        // g(x) = (x - α^first) (x - α^(first+1)) ..., lowest power first while building
        let mut g = vec![1u8];
        for i in 0..nroots {
            let root = pow(i64::from(first) + i as i64);
            let mut next = vec![0u8; g.len() + 1];
            for (k, &c) in g.iter().enumerate() {
                next[k + 1] ^= c;
                next[k] ^= mul(c, root);
            }
            g = next;
        }
        // highest power first, the leading 1 dropped
        let generator: Vec<u8> = g.iter().rev().skip(1).copied().collect();
        Code { nroots, first: i64::from(first), generator }
    }

    /// The check bytes of `data` (at most 255 - nroots bytes).
    pub(crate) fn encode(&self, data: &[u8]) -> Vec<u8> {
        debug_assert!(data.len() + self.nroots <= 255);
        // the remainder of data(x) x^nroots divided by g(x), by long division
        let mut rem = vec![0u8; self.nroots];
        for &d in data {
            let factor = d ^ rem[0];
            rem.rotate_left(1);
            rem[self.nroots - 1] = 0;
            if factor != 0 {
                for (r, &g) in rem.iter_mut().zip(&self.generator) {
                    *r ^= mul(factor, g);
                }
            }
        }
        rem
    }

    /// Corrects `block` (data and check bytes, at most 255) in place; the number of bytes
    /// corrected.
    pub(crate) fn decode(&self, block: &mut [u8]) -> Result<usize, Uncorrectable> {
        let n = block.len();
        if n <= self.nroots || n > 255 {
            return Err(Uncorrectable);
        }
        // block[j] is the coefficient of x^(n-1-j)
        let syndromes: Vec<u8> = (0..self.nroots)
            .map(|i| {
                let x = pow(self.first + i as i64);
                block.iter().fold(0, |acc, &c| mul(acc, x) ^ c)
            })
            .collect();
        if syndromes.iter().all(|&s| s == 0) {
            return Ok(0);
        }
        let lambda = berlekamp_massey(&syndromes);
        let errors = lambda.len() - 1;
        if errors == 0 || 2 * errors > self.nroots {
            return Err(Uncorrectable);
        }
        // Ω(x) = S(x) Λ(x) mod x^nroots
        let mut omega = vec![0u8; self.nroots];
        for (i, &s) in syndromes.iter().enumerate() {
            for (k, &l) in lambda.iter().enumerate() {
                if i + k < self.nroots {
                    omega[i + k] ^= mul(s, l);
                }
            }
        }
        // Λ'(x): the odd powers, one lower
        let derivative: Vec<u8> = lambda
            .iter()
            .enumerate()
            .skip(1)
            .map(|(i, &l)| if i % 2 == 1 { l } else { 0 })
            .collect();
        let mut found = Vec::with_capacity(errors);
        for j in 0..n {
            let power = (n - 1 - j) as i64;
            let inv = pow(-power);
            if eval(&lambda, inv) != 0 {
                continue;
            }
            let den = eval(&derivative, inv);
            if den == 0 {
                return Err(Uncorrectable);
            }
            // e = X^(1-first) Ω(X^-1) / Λ'(X^-1), X = α^power
            let value = mul(pow(power * (1 - self.first)), div(eval(&omega, inv), den));
            found.push((j, value));
        }
        // a root among the zeros in front of a shortened block, or too few roots
        if found.len() != errors {
            return Err(Uncorrectable);
        }
        for &(j, v) in &found {
            block[j] ^= v;
        }
        Ok(errors)
    }
}

/// The error locator Λ(x) of the syndromes, lowest power first, trimmed to its degree.
fn berlekamp_massey(s: &[u8]) -> Vec<u8> {
    let mut c = vec![0u8; s.len() + 1];
    let mut b = vec![0u8; s.len() + 1];
    c[0] = 1;
    b[0] = 1;
    let (mut l, mut m, mut last) = (0usize, 1usize, 1u8);
    for n in 0..s.len() {
        let mut d = s[n];
        for i in 1..=l {
            d ^= mul(c[i], s[n - i]);
        }
        if d == 0 {
            m += 1;
            continue;
        }
        let factor = div(d, last);
        let before = c.clone();
        for i in 0..c.len() - m {
            c[i + m] ^= mul(factor, b[i]);
        }
        if 2 * l <= n {
            l = n + 1 - l;
            b = before;
            last = d;
            m = 1;
        } else {
            m += 1;
        }
    }
    c.truncate(l + 1);
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data(n: usize, seed: u8) -> Vec<u8> {
        (0..n).map(|i| (i as u8).wrapping_mul(37).wrapping_add(seed)).collect()
    }

    #[test]
    fn encoded_blocks_have_no_syndromes_and_errors_up_to_half_the_check_bytes_are_corrected() {
        for (nroots, first) in [(16, 1), (32, 1), (64, 1), (2, 0), (16, 0)] {
            let code = Code::new(nroots, first);
            for len in [1, 13, 50, 255 - nroots] {
                let d = data(len, nroots as u8);
                let mut block = d.clone();
                block.extend(code.encode(&d));
                assert_eq!(code.decode(&mut block.clone()), Ok(0));
                let t = nroots / 2;
                let n = block.len();
                let mut bad = block.clone();
                for k in 0..t.min(n) {
                    let at = (k * 7 + 3) % n;
                    bad[at] ^= 0x5A ^ k as u8 | 1;
                }
                let wrong = bad.iter().zip(&block).filter(|(a, b)| a != b).count();
                assert_eq!(code.decode(&mut bad), Ok(wrong), "{nroots} {first} {len}");
                assert_eq!(bad, block);
            }
        }
    }

    #[test]
    fn too_many_errors_are_reported_not_miscorrected_here() {
        let code = Code::new(16, 1);
        let d = data(100, 9);
        let mut block = d.clone();
        block.extend(code.encode(&d));
        let mut bad = block.clone();
        for k in 0..12 {
            bad[k * 9] ^= 0xFF;
        }
        let r = code.decode(&mut bad);
        assert!(r.is_err() || bad != block);
        assert!(r.is_err());
    }
}
