use crate::predicate::{Bytes, Predicate, Transform};

/// Hard limits on a generated vector mask.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Maximum comparisons.
    pub max_predicates: usize,
    /// Maximum distinct splats. Reserve eight of sixteen x86 vector registers
    /// for the four inputs, results, temporaries and reduction by default.
    /// This is a pressure estimate, not a register allocation guarantee.
    pub max_constants: usize,
    /// Maximum vector instructions per input, including combining ORs.
    pub max_operations: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_predicates: 4,
            max_constants: 8,
            max_operations: 11,
        }
    }
}

/// Relative costs, in arbitrary units. Nonnegative weights keep partial
/// scores valid lower bounds for every extension.
#[derive(Clone, Copy, Debug)]
pub struct Costs {
    /// Cost per vector operation.
    pub operation: u32,
    /// Extra cost per distinct input OR when more than four splats are live.
    pub input_or: u32,
    /// Cost per distinct vector constant.
    pub constant: u32,
    /// Additional cost per constant beyond four in the unrolled loop.
    pub pressure: u32,
    /// Cost per extra byte value matched.
    pub false_positive: u32,
    /// Additional cost when an extra byte is common in text or structured data.
    pub frequent_hit: u32,
    /// Fixed cost of enabling scalar verification on mask hits.
    pub verification: u32,
}

impl Default for Costs {
    fn default() -> Self {
        Self {
            operation: 10,
            input_or: 15,
            constant: 1,
            pressure: 2,
            false_positive: 6,
            frequent_hit: 30,
            verification: 5,
        }
    }
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Usage {
    pub constants: Bytes,
    pub operations: usize,
    pub input_ors: usize,
    pub false_positives: usize,
    pub frequent_hits: usize,
}

impl Usage {
    pub fn extend(mut self, previous: &[Predicate], next: Predicate) -> Self {
        let (transform, cmp) = next.lower();
        self.constants.insert(cmp.constant());
        self.operations += 1 + usize::from(!previous.is_empty()); // compare and combine
        if let Some(t) = &transform {
            self.constants.insert(t.constant());
            if !previous.iter().any(|p| p.lower().0 == transform) {
                self.operations += 1;
                self.input_ors += usize::from(matches!(t, Transform::Or(_)));
            }
        }
        self
    }

    /// Recompute from the union so overlapping predicates pay once for
    /// each extra byte, regardless of how many comparisons match it.
    pub fn set_extras(&mut self, extras: Bytes) {
        self.false_positives = extras.count();
        self.frequent_hits = (extras & FREQUENT).count();
    }

    /// Every term is monotone as the search adds predicates. The optimizer
    /// relies on that property to prune a branch before it covers all targets.
    pub fn score(self, costs: Costs) -> u64 {
        let constants = self.constants.count();
        // The small two-mask loop benchmarked well. Charge the extra
        // masking work only under increased constant pressure.
        let masked = if constants > 4 { self.input_ors } else { 0 };
        self.operations as u64 * u64::from(costs.operation)
            + masked as u64 * u64::from(costs.input_or)
            + constants as u64 * u64::from(costs.constant)
            + constants.saturating_sub(4) as u64 * u64::from(costs.pressure)
            + self.false_positives as u64 * u64::from(costs.false_positive)
            + self.frequent_hits as u64 * u64::from(costs.frequent_hit)
            + u64::from(self.false_positives != 0) * u64::from(costs.verification)
    }
}

// Broad ASCII prior for text, paths, URLs, markup and logs. A byte is
// charged only if it is an extra match, never when it must be escaped.
const FREQUENT: Bytes = {
    let mut bytes = Bytes::from_slice(b" \t\n\r.,!?:;\"'-_/\\()[]{}<>@&=");
    let mut byte = 0u8;
    while byte < 128 {
        if byte.is_ascii_alphanumeric() {
            bytes.insert(byte);
        }
        byte += 1;
    }
    bytes
};

#[cfg(test)]
mod tests {
    use super::*;
    use Predicate::{Equal, OrEqual};

    #[test]
    fn fifth_splat_charges_pressure_and_shared_input_once() {
        let costs = Costs::default();
        let predicates = [OrEqual(1, 3), OrEqual(1, 9), Equal(20), Equal(30)];
        let mut usage = Usage::default();
        for (i, &predicate) in predicates.iter().enumerate() {
            usage = usage.extend(&predicates[..i], predicate);
            if i == 2 {
                // Three comparisons, two combining ORs and one shared OR.
                assert_eq!(usage.constants.count(), 4);
                assert_eq!(usage.score(costs), 6 * 10 + 4);
            }
        }
        assert_eq!(usage.constants.count(), 5);
        assert_eq!(usage.score(costs), 8 * 10 + 5 + 2 + 15);
    }

    #[test]
    fn verification_is_paid_once_for_the_whole_mask() {
        let costs = Costs::default();
        let mut usage = Usage::default();
        usage.set_extras(Bytes::from_slice(b"AA."));
        assert_eq!(usage.false_positives, 2);
        assert_eq!(usage.score(costs), 5 + 2 * (6 + 30));
        usage.set_extras(Bytes::default());
        assert_eq!(usage.score(costs), 0);
    }
}
