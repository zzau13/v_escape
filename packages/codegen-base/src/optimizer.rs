use crate::{
    cost::{Costs, Limits, Usage},
    predicate::{Bytes, Predicate, candidates},
};
use std::{collections::BTreeMap, rc::Rc};

pub(crate) struct Strategy {
    pub predicates: Vec<Predicate>,
    pub usage: Usage,
}

struct Candidate {
    predicate: Predicate,
    coverage: Bytes,
    extra: usize,
}

struct Search {
    target: Bytes,
    candidates: Vec<Candidate>,
    last_choices: BTreeMap<(u8, u8), Rc<[usize]>>,
    limits: Limits,
    costs: Costs,
    best: Option<Strategy>,
    best_score: u64,
}

/// Choose a minimum-cost cover. Equal scores keep the first complete
/// strategy in the deterministic candidate order.
pub(crate) fn optimize(target: Bytes, limits: Limits, costs: Costs) -> Option<Strategy> {
    search(target, candidates(target), limits, costs)
}

fn search(
    target: Bytes,
    predicates: Vec<Predicate>,
    limits: Limits,
    costs: Costs,
) -> Option<Strategy> {
    let mut candidates: Vec<_> = predicates
        .into_iter()
        .map(|predicate| {
            let coverage = predicate.coverage();
            Candidate {
                predicate,
                coverage,
                extra: (coverage - target).count(),
            }
        })
        .filter(|c| c.extra < c.coverage.count())
        .collect();
    // Try precise, high-coverage candidates first for a cheap incumbent.
    candidates
        .sort_unstable_by_key(|c| (c.extra, std::cmp::Reverse(c.coverage.count()), c.predicate));
    let mut by_byte = std::array::from_fn(|_| Vec::new());
    for x in 0..=255 {
        if target.contains(x) {
            for (i, c) in candidates.iter().enumerate() {
                if c.coverage.contains(x) {
                    by_byte[x as usize].push(i);
                }
            }
        }
    }
    let mut search = Search {
        target,
        candidates,
        limits,
        costs,
        last_choices: Default::default(),
        best: None,
        best_score: u64::MAX,
    };
    search.visit(
        &by_byte,
        Bytes::default(),
        Usage::default(),
        &mut Vec::new(),
        &mut Vec::new(),
    );
    search.best
}

impl Search {
    fn visit(
        &mut self,
        by_byte: &[Vec<usize>; 256],
        covered: Bytes,
        usage: Usage,
        path: &mut Vec<Predicate>,
        pivots: &mut Vec<(u8, usize)>,
    ) {
        // Keep the entire union, including extra bytes. Two paths covering
        // the same targets may incur different costs after the next predicate.
        let missing = self.target - covered;
        let Some(pivot) = missing.first() else {
            self.best_score = usage.score(self.costs);
            self.best = Some(Strategy {
                predicates: path.clone(),
                usage,
            });
            return;
        };
        if path.len() == self.limits.max_predicates {
            return;
        }
        // The last predicate must cover both extremes. Cache this much
        // shorter list lazily, preserving the same score bound and tie order.
        let final_choices = if path.len() + 1 == self.limits.max_predicates {
            let last = missing.last().unwrap();
            let choices = self.last_choices.entry((pivot, last)).or_insert_with(|| {
                by_byte[pivot as usize]
                    .iter()
                    .copied()
                    .filter(|&i| self.candidates[i].coverage.contains(last))
                    .collect()
            });
            Some(Rc::clone(choices))
        } else {
            None
        };
        let choices = final_choices.as_deref().unwrap_or(&by_byte[pivot as usize]);
        for &i in choices {
            let Candidate {
                predicate,
                coverage,
                extra,
            } = self.candidates[i];
            // Lists are sorted by extra bytes. Even with complete overlap the
            // union must include at least this many false positives.
            let floor = Usage {
                operations: usage.operations + 1 + usize::from(!path.is_empty()),
                false_positives: extra.max(usage.false_positives),
                ..usage
            };
            if floor.score(self.costs) >= self.best_score {
                break;
            }
            // Every completion must cover the pivot. Assign it to the first
            // candidate in that completion covering it, avoiding permutations.
            if pivots
                .iter()
                .any(|&(x, index)| i < index && coverage.contains(x))
            {
                continue;
            }
            let union = covered | coverage;
            let incomplete = (self.target - union).first().is_some();
            if incomplete && path.len() + 1 == self.limits.max_predicates {
                continue;
            }
            let mut next = usage.extend(path, predicate);
            next.set_extras(union - self.target);
            // Even a shared input needs another comparison and combining OR.
            let mut bound = next;
            if incomplete {
                bound.operations += 2;
            }
            if bound.operations > self.limits.max_operations
                || bound.constants.count() > self.limits.max_constants
                || bound.score(self.costs) >= self.best_score
            {
                continue;
            }
            path.push(predicate);
            pivots.push((pivot, i));
            self.visit(by_byte, union, next, path, pivots);
            pivots.pop();
            path.pop();
        }
    }
}

#[cfg(test)]
mod tests;
