//! Unpacks what was packed the way gzip does it.

struct Bits<'a> {
    from: &'a [u8],
    at: usize,
    held: u64,
    count: u32,
}

impl Bits<'_> {
    fn need(&mut self, many: u32) -> Option<()> {
        while self.count < many {
            self.held |= u64::from(*self.from.get(self.at)?) << self.count;
            self.at += 1;
            self.count += 8;
        }
        Some(())
    }
    fn take(&mut self, many: u32) -> Option<u32> {
        self.need(many)?;
        let bits = (self.held & ((1 << many) - 1)) as u32;
        self.held >>= many;
        self.count -= many;
        Some(bits)
    }
}

/// Which word stands for which bits: how many words each length has, and the words in order.
struct Code {
    counts: [u16; 16],
    words: Vec<u16>,
}

impl Code {
    fn new(lengths: &[u8]) -> Code {
        let mut counts = [0u16; 16];
        lengths.iter().for_each(|&l| counts[l as usize] += 1);
        counts[0] = 0;
        let mut words: Vec<u16> = (0..lengths.len() as u16).filter(|&n| lengths[n as usize] > 0).collect();
        words.sort_by_key(|&n| lengths[n as usize]);
        Code { counts, words }
    }
    fn read(&self, bits: &mut Bits) -> Option<u16> {
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for long in 1..16 {
            code |= bits.take(1)? as i32;
            let count = i32::from(self.counts[long]);
            if code - count < first {
                return self.words.get((index + code - first) as usize).copied();
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        None
    }
}

const LONG: [(u16, u8); 29] = [(3, 0), (4, 0), (5, 0), (6, 0), (7, 0), (8, 0), (9, 0), (10, 0), (11, 1), (13, 1), (15, 1), (17, 1), (19, 2), (23, 2), (27, 2), (31, 2), (35, 3), (43, 3), (51, 3), (59, 3), (67, 4), (83, 4), (99, 4), (115, 4), (131, 5), (163, 5), (195, 5), (227, 5), (258, 0)];
const FAR: [(u16, u8); 30] = [(1, 0), (2, 0), (3, 0), (4, 0), (5, 1), (7, 1), (9, 2), (13, 2), (17, 3), (25, 3), (33, 4), (49, 4), (65, 5), (97, 5), (129, 6), (193, 6), (257, 7), (385, 7), (513, 8), (769, 8), (1025, 9), (1537, 9), (2049, 10), (3073, 10), (4097, 11), (6145, 11), (8193, 12), (12289, 12), (16385, 13), (24577, 13)];

/// None if it is broken, or larger than `most`.
pub fn gzip(from: &[u8], most: usize) -> Option<Vec<u8>> {
    if from.get(..3)? != [31, 139, 8] {
        return None;
    }
    let (flags, mut at) = (*from.get(3)?, 10);
    if flags & 4 != 0 {
        at += 2 + usize::from(u16::from_le_bytes([*from.get(at)?, *from.get(at + 1)?]));
    }
    for flag in [8, 16] {
        if flags & flag != 0 {
            at += from.get(at..)?.iter().position(|&b| b == 0)? + 1;
        }
    }
    at += if flags & 2 != 0 { 2 } else { 0 };
    let mut bits = Bits { from, at, held: 0, count: 0 };
    let mut out: Vec<u8> = Vec::new();
    loop {
        let last = bits.take(1)? == 1;
        let (words, fars) = match bits.take(2)? {
            0 => {
                bits.take(bits.count % 8)?;
                let (long, not) = (bits.take(16)?, bits.take(16)?);
                if long != !not & 0xFFFF || out.len() + long as usize > most {
                    return None;
                }
                for _ in 0..long {
                    out.push(bits.take(8)? as u8);
                }
                if last { break } else { continue }
            }
            1 => {
                let lengths: Vec<u8> = (0..288).map(|n| match n { 0..144 => 8, 144..256 => 9, 256..280 => 7, _ => 8 }).collect();
                (Code::new(&lengths), Code::new(&[5; 30]))
            }
            2 => {
                let (many, far, small) = (bits.take(5)? as usize + 257, bits.take(5)? as usize + 1, bits.take(4)? as usize + 4);
                let mut lengths = [0u8; 19];
                for &n in &[16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15][..small] {
                    lengths[n] = bits.take(3)? as u8;
                }
                let code = Code::new(&lengths);
                let mut all: Vec<u8> = Vec::with_capacity(320);
                while all.len() < many + far {
                    let (what, times) = match code.read(&mut bits)? {
                        n @ 0..16 => (n as u8, 1),
                        16 => (*all.last()?, bits.take(2)? + 3),
                        17 => (0, bits.take(3)? + 3),
                        _ => (0, bits.take(7)? + 11),
                    };
                    all.extend(std::iter::repeat_n(what, times as usize));
                }
                (Code::new(&all[..many]), Code::new(all.get(many..many + far)?))
            }
            _ => return None,
        };
        loop {
            match words.read(&mut bits)? {
                n @ 0..256 => out.push(n as u8),
                256 => break,
                n => {
                    let &(long, more) = LONG.get(n as usize - 257)?;
                    let long = usize::from(long) + bits.take(more.into())? as usize;
                    let &(far, more) = FAR.get(fars.read(&mut bits)? as usize)?;
                    let from = out.len().checked_sub(usize::from(far) + bits.take(more.into())? as usize)?;
                    for n in from..from + long {
                        out.push(out[n]);
                    }
                }
            }
            if out.len() > most {
                return None;
            }
        }
        if last {
            break;
        }
    }
    // How long it should be stands at the very end.
    let end = bits.at - (bits.count / 8) as usize + 4;
    let said = u32::from_le_bytes(from.get(end..end + 4)?.try_into().ok()?);
    (said == out.len() as u32).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comes_back_whole() {
        // Made with `gzip`: a short one, and one with every kind of block's own code.
        let short = [31u8, 139, 8, 0, 0, 0, 0, 0, 0, 10, 203, 72, 205, 201, 201, 87, 200, 0, 145, 0, 64, 166, 45, 1, 11, 0, 0, 0];
        assert_eq!(gzip(&short, 100).as_deref(), Some(&b"hello hello"[..]));
        assert_eq!(gzip(&short, 5), None);
        assert_eq!(gzip(&short[..20], 100), None);
        assert_eq!(gzip(b"nothing", 100), None);
        let long: String = (0..3000u32).map(|n| format!("{}.{}\t{}\n", n % 223, n * 7919 % 255, n * n)).collect();
        assert_eq!(gzip(include_bytes!("unpack-test.gz"), 1 << 20).as_deref(), Some(long.as_bytes()));
    }
}
