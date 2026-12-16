use std::ops::{BitAnd, BitOr, Sub};

#[derive(Clone, Copy, Default)]
pub(crate) struct Bytes([u64; 4]);

impl Bytes {
    pub const fn from_slice(values: &[u8]) -> Self {
        let mut bytes = Self([0; 4]);
        let mut i = 0;
        while i < values.len() {
            bytes.insert(values[i]);
            i += 1;
        }
        bytes
    }

    pub const fn insert(&mut self, x: u8) {
        self.0[(x / 64) as usize] |= 1 << (x % 64);
    }

    pub fn contains(self, x: u8) -> bool {
        self.0[usize::from(x / 64)] & (1 << (x % 64)) != 0
    }

    pub fn count(self) -> usize {
        self.0.iter().map(|w| w.count_ones() as usize).sum()
    }

    pub fn last(self) -> Option<u8> {
        self.0
            .iter()
            .enumerate()
            .rev()
            .find(|(_, w)| **w != 0)
            .map(|(i, w)| (64 * i + 63) as u8 - w.leading_zeros() as u8)
    }

    pub fn first(self) -> Option<u8> {
        self.0
            .iter()
            .enumerate()
            .find(|(_, w)| **w != 0)
            .map(|(i, w)| (64 * i) as u8 + w.trailing_zeros() as u8)
    }
}

impl FromIterator<u8> for Bytes {
    fn from_iter<I: IntoIterator<Item = u8>>(iter: I) -> Self {
        let mut bytes = Self::default();
        for x in iter {
            bytes.insert(x);
        }
        bytes
    }
}

impl BitAnd for Bytes {
    type Output = Self;
    fn bitand(self, rhs: Self) -> Self {
        Self(std::array::from_fn(|i| self.0[i] & rhs.0[i]))
    }
}

impl BitOr for Bytes {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self {
        Self(std::array::from_fn(|i| self.0[i] | rhs.0[i]))
    }
}

impl Sub for Bytes {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self(std::array::from_fn(|i| self.0[i] & !rhs.0[i]))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(test, derive(Debug))]
pub(crate) enum Predicate {
    Equal(u8),
    Range(u8, u8),
    OrEqual(u8, u8),
}

// Costing and emission use the same decomposition into reusable inputs and comparisons.
#[derive(PartialEq)]
pub(crate) enum Transform {
    Add(u8),
    Or(u8),
}

impl Transform {
    pub fn constant(&self) -> u8 {
        match *self {
            Self::Add(x) | Self::Or(x) => x,
        }
    }
}

pub(crate) enum Comparison {
    Equal(u8),
    Greater(u8),
}

impl Comparison {
    pub fn constant(&self) -> u8 {
        match *self {
            Self::Equal(x) | Self::Greater(x) => x,
        }
    }
}

impl Predicate {
    pub fn lower(self) -> (Option<Transform>, Comparison) {
        match self {
            Self::Equal(x) => (None, Comparison::Equal(x)),
            Self::OrEqual(mask, key) => (Some(Transform::Or(mask)), Comparison::Equal(key)),
            Self::Range(lo, hi) => {
                // Map hi to signed MAX and lo to one above the signed threshold.
                // A strict comparison can represent at most 255 consecutive values.
                assert!(lo <= hi && hi - lo < 255);
                (
                    Some(Transform::Add(127u8.wrapping_sub(hi))),
                    Comparison::Greater(126u8.wrapping_sub(hi - lo)),
                )
            }
        }
    }

    pub fn coverage(self) -> Bytes {
        match self {
            Self::Equal(x) => [x].into_iter().collect(),
            Self::Range(lo, hi) => (lo..=hi).collect(),
            Self::OrEqual(mask, key) => {
                // Enumerate the free bits only. Across all ternary patterns this
                // visits 4^8 bytes, independent of the number of escape mappings.
                debug_assert_eq!(mask & key, mask);
                let mut bytes = Bytes::default();
                let mut bits = mask;
                loop {
                    bytes.insert((key & !mask) | bits);
                    if bits == 0 {
                        return bytes;
                    }
                    bits = (bits - 1) & mask;
                }
            }
        }
    }
}

pub(crate) fn candidates(target: Bytes) -> Vec<Predicate> {
    let mut result = Vec::new();
    let values: Vec<_> = (0..=255).filter(|&x| target.contains(x)).collect();
    for (i, &lo) in values.iter().enumerate() {
        result.push(Predicate::Equal(lo));
        // Use target bytes as endpoints so ranges have no exterior padding.
        for &hi in &values[i + 1..] {
            if hi - lo < 255 {
                result.push(Predicate::Range(lo, hi));
            }
        }
    }
    // Each bit is fixed zero, fixed one, or free (mask and key both one).
    // For each key, enumerate its nonempty submasks. Mask zero is Equal.
    for key in 1..=255u8 {
        let mut mask = key;
        while mask != 0 {
            result.push(Predicate::OrEqual(mask, key));
            mask = (mask - 1) & key;
        }
    }
    result
}
