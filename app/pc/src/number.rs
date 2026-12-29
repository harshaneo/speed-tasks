//! The number that belongs to exactly one file (SHA-256). It also serves as honest work for the test of the processor.

const K: [u32; 64] = {
    // The first bits behind the point of the cube roots of the first 64 primes, worked out here with whole numbers.
    let (mut k, mut n, mut p) = ([0; 64], 0, 2u128);
    while n < 64 {
        let (mut d, mut prime) = (2, true);
        while d * d <= p {
            if p % d == 0 { prime = false }
            d += 1;
        }
        if prime {
            let (mut low, mut high) = (0u128, 1 << 40);
            while high - low > 1 {
                let mid = (low + high) / 2;
                if mid * mid * mid <= p << 96 { low = mid } else { high = mid }
            }
            k[n] = low as u32;
            n += 1;
        }
        p += 1;
    }
    k
};

pub struct Number {
    state: [u32; 8],
    rest: Vec<u8>,
    long: u64,
}

impl Default for Number {
    fn default() -> Self {
        Number { state: [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19], rest: Vec::new(), long: 0 }
    }
}

impl Number {
    fn block(state: &mut [u32; 8], block: &[u8]) {
        let mut w = [0u32; 64];
        for (n, b) in block.chunks_exact(4).enumerate() {
            w[n] = u32::from_be_bytes([b[0], b[1], b[2], b[3]]);
        }
        for n in 16..64 {
            let (a, b) = (w[n - 15], w[n - 2]);
            w[n] = w[n - 16].wrapping_add(a.rotate_right(7) ^ a.rotate_right(18) ^ a >> 3).wrapping_add(w[n - 7]).wrapping_add(b.rotate_right(17) ^ b.rotate_right(19) ^ b >> 10);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
        for n in 0..64 {
            let x = h.wrapping_add(e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25)).wrapping_add(e & f ^ !e & g).wrapping_add(K[n]).wrapping_add(w[n]);
            let y = (a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22)).wrapping_add(a & b ^ a & c ^ b & c);
            (h, g, f, e, d, c, b, a) = (g, f, e, d.wrapping_add(x), c, b, a, x.wrapping_add(y));
        }
        for (s, v) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *s = s.wrapping_add(v);
        }
    }

    pub fn add(&mut self, mut bytes: &[u8]) {
        self.long += bytes.len() as u64;
        if !self.rest.is_empty() {
            let take = (64 - self.rest.len()).min(bytes.len());
            self.rest.extend_from_slice(&bytes[..take]);
            bytes = &bytes[take..];
            if self.rest.len() < 64 {
                return;
            }
            Self::block(&mut self.state, &self.rest);
            self.rest.clear();
        }
        let blocks = bytes.chunks_exact(64);
        self.rest.extend_from_slice(blocks.remainder());
        for block in blocks {
            Self::block(&mut self.state, block);
        }
    }

    pub fn done(mut self) -> [u8; 32] {
        let bits = self.long * 8;
        let mut end = vec![0x80];
        end.resize(1 + (119 - self.rest.len() % 64) % 64, 0);
        end.extend(bits.to_be_bytes());
        self.add(&end);
        let mut all = [0; 32];
        self.state.iter().enumerate().for_each(|(n, s)| all[n * 4..n * 4 + 4].copy_from_slice(&s.to_be_bytes()));
        all
    }
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn of_file(path: &str) -> std::io::Result<String> {
    use std::io::Read;
    let (mut file, mut number, mut space) = (std::fs::File::open(path)?, Number::default(), vec![0; 1 << 20]);
    loop {
        match file.read(&mut space)? {
            0 => return Ok(hex(&number.done())),
            n => number.add(&space[..n]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The examples from the standard itself (FIPS 180-4).
    #[test]
    fn known_numbers() {
        let of = |t: &[u8]| {
            let mut n = Number::default();
            n.add(t);
            hex(&n.done())
        };
        assert_eq!(of(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(of(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(of(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"), "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1");
        // In pieces of any size it is the same.
        let all: Vec<u8> = (0..1000u32).map(|n| n as u8).collect();
        for size in [1, 7, 63, 64, 65, 200] {
            let mut n = Number::default();
            all.chunks(size).for_each(|c| n.add(c));
            assert_eq!(hex(&n.done()), of(&all), "{size}");
        }
    }
}
