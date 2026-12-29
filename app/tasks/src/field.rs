//! The words being typed over the title.

#[derive(Clone, Default, PartialEq)]
pub struct Field {
    text: Vec<u16>,
    /// The caret, and the other end of what is marked. The same if nothing is.
    at: usize,
    from: usize,
}

const SPACE: u16 = 32;
/// More than this is no password that anybody types.
const LONGEST: usize = 256;

/// It may hold a password.
impl std::fmt::Debug for Field {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("Field")
    }
}

impl Field {
    /// For a password: it never moves in the memory while it is typed, so no piece of it stays behind anywhere.
    pub fn secret() -> Field {
        Field { text: Vec::with_capacity(LONGEST * 4), at: 0, from: 0 }
    }

    /// The same with a dot for each letter.
    pub fn dots(&self) -> Field {
        Field { text: vec![0x25CF; self.text.len()], ..*self }
    }

    pub fn wipe(&mut self) {
        self.text.iter_mut().for_each(|c| *c = 0);
        std::hint::black_box(&self.text);
        self.text.clear();
        (self.at, self.from) = (0, 0);
    }

    pub fn text(&self) -> &[u16] {
        &self.text
    }
    pub fn caret(&self) -> usize {
        self.at
    }
    pub fn marked(&self) -> std::ops::Range<usize> {
        self.at.min(self.from)..self.at.max(self.from)
    }
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }
    /// Nothing but spaces finds nothing.
    pub fn is_blank(&self) -> bool {
        self.text.iter().all(|&c| c == SPACE)
    }

    pub fn put(&mut self, words: &[u16]) {
        let marked = self.marked();
        let clean = words.iter().map(|&c| if c < SPACE { SPACE } else { c }).take(500);
        let before = self.text.len() - marked.len();
        self.text.splice(marked.clone(), clean);
        self.at = marked.start + self.text.len() - before;
        self.from = self.at;
    }

    /// Letters outside the oldest set take two places, and the caret never stands between them.
    fn step(&self, from: usize, right: bool, word: bool) -> usize {
        let half = |i: usize| self.text.get(i).is_some_and(|c| (0xDC00..0xE000).contains(c));
        let one = |i: usize| {
            if right {
                let i = (i + 1).min(self.text.len());
                if half(i) { i + 1 } else { i }
            } else {
                let i = i.saturating_sub(1);
                if half(i) { i.saturating_sub(1) } else { i }
            }
        };
        let mut i = one(from);
        if word {
            // To the start of the next word, or of this one.
            let edge = |i: usize| i == 0 || i >= self.text.len() || (self.text[i - 1] == SPACE && self.text[i] != SPACE);
            while !edge(i) {
                i = one(i);
            }
        }
        i
    }

    pub fn go(&mut self, right: bool, word: bool, mark: bool) {
        let marked = self.marked();
        self.at = if !mark && !marked.is_empty() && !word { if right { marked.end } else { marked.start } } else { self.step(self.at, right, word) };
        if !mark {
            self.from = self.at;
        }
    }

    pub fn go_to(&mut self, at: usize, mark: bool) {
        self.at = at.min(self.text.len());
        if self.text.get(self.at).is_some_and(|c| (0xDC00..0xE000).contains(c)) {
            self.at -= 1;
        }
        if !mark {
            self.from = self.at;
        }
    }

    pub fn mark_all(&mut self) {
        (self.from, self.at) = (0, self.text.len());
    }

    pub fn delete(&mut self, right: bool, word: bool) {
        if self.marked().is_empty() {
            self.from = self.step(self.at, right, word);
        }
        self.put(&[]);
    }
}

#[cfg(test)]
mod tests {
    use super::Field;

    #[test]
    fn typing() {
        let wide = |t: &str| t.encode_utf16().collect::<Vec<_>>();
        let mut f = Field::default();
        f.put(&wide("old plan 😀"));
        f.delete(false, false);
        assert_eq!(f.text(), wide("old plan "));
        f.delete(false, true);
        assert_eq!((f.text(), f.caret()), (&wide("old ")[..], 4));
        f.go(false, true, true);
        f.put(&wide("new\n"));
        assert_eq!((f.text(), f.caret()), (&wide("new ")[..], 4));
        f.go_to(0, false);
        f.go(false, false, false);
        f.delete(true, false);
        assert_eq!((f.text(), f.caret()), (&wide("ew ")[..], 0));
        f.mark_all();
        f.go(true, false, false);
        assert_eq!((f.caret(), f.marked().is_empty()), (3, true));
        f.mark_all();
        f.delete(true, false);
        assert!(f.is_empty() && f.is_blank());
        f.go(true, true, false);
        f.delete(false, true);
    }
}
