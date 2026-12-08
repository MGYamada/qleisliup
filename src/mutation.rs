//! Deterministic input mutation for the in-tree robustness tests. Fixed seeds
//! make every run explore the same inputs. This module exists only in test
//! builds; the product has no fuzzing switch, hook, or environment override.

pub(crate) struct Mutator(u64);

const INTERESTING: [u8; 16] = [
    0x00, 0x01, 0x7f, 0x80, 0xff, b'/', b'\\', b'.', b'-', b'+', b'0', b'7', b'8', b' ', b'\n',
    b'"',
];

impl Mutator {
    pub(crate) fn new(seed: u64) -> Self {
        // xorshift has a single fixed point at zero.
        Self(seed | 1)
    }

    pub(crate) fn word(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    /// A value in `0..bound`. `bound` must be positive.
    pub(crate) fn below(&mut self, bound: usize) -> usize {
        (self.word() % bound as u64) as usize
    }

    pub(crate) fn byte(&mut self) -> u8 {
        if self.below(2) == 0 {
            INTERESTING[self.below(INTERESTING.len())]
        } else {
            self.word() as u8
        }
    }

    /// Apply one structural or byte-level change.
    pub(crate) fn mutate(&mut self, bytes: &mut Vec<u8>) {
        if bytes.is_empty() {
            bytes.push(self.byte());
            return;
        }
        let at = self.below(bytes.len());
        match self.below(7) {
            0 => bytes[at] ^= 1 << self.below(8),
            1 => bytes[at] = self.byte(),
            2 => bytes.insert(at, self.byte()),
            3 => {
                let end = (at + 1 + self.below(16)).min(bytes.len());
                bytes.drain(at..end);
            }
            4 => {
                let end = (at + 1 + self.below(64)).min(bytes.len());
                let copy = bytes[at..end].to_vec();
                bytes.splice(at..at, copy);
            }
            5 => bytes.truncate(at),
            _ => {
                let value = self.byte();
                let end = (at + 1 + self.below(32)).min(bytes.len());
                bytes[at..end].fill(value);
            }
        }
    }

    /// Apply between one and `most` changes.
    pub(crate) fn mutated(&mut self, original: &[u8], most: usize) -> Vec<u8> {
        let mut bytes = original.to_vec();
        for _ in 0..=self.below(most) {
            self.mutate(&mut bytes);
        }
        bytes
    }
}
