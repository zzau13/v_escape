use super::*;
use crate::{
    predicate::{Comparison, Predicate::*, Transform},
    switch::Masking,
};

#[test]
fn signed_vector_semantics() {
    // All ternary patterns, including the zero-mask Equal cases, and every
    // representable range. Compare the lowered instructions against byte sets.
    let all: Bytes = (0..=255).collect();
    let predicates = candidates(all);
    assert_eq!(predicates.len(), 3usize.pow(8) + 256 * 255 / 2 - 1);
    for p in predicates {
        let expected = p.coverage();
        let (transform, cmp) = p.lower();
        for x in 0..=255u8 {
            let input = match transform {
                None => x,
                Some(Transform::Add(c)) => x.wrapping_add(c),
                Some(Transform::Or(c)) => x | c,
            };
            let actual = match cmp {
                Comparison::Equal(c) => input == c,
                Comparison::Greater(c) => (input as i8) > (c as i8),
            };
            assert_eq!(expected.contains(x), actual, "{p:?} at {x}");
        }
    }
}

#[test]
fn html5() {
    let target = [34, 38, 39, 60, 62].into_iter().collect();
    let costs = Costs::default();
    for _ in 0..2 {
        let best = optimize(target, Limits::default(), costs).unwrap();
        assert_eq!(best.predicates, [OrEqual(5, 39), OrEqual(2, 62)]);
        assert_eq!(best.usage.operations, 5);
        assert_eq!(best.usage.constants.count(), 4);
        assert_eq!(best.usage.false_positives, 1);
        assert_eq!(best.usage.score(costs), 65);
        assert!(Masking::from(best).false_positive);
    }
    let exact = optimize(
        target,
        Limits::default(),
        Costs {
            verification: 100,
            ..costs
        },
    )
    .unwrap();
    assert!(!Masking::from(exact).false_positive);
}

#[test]
fn union_and_resource_limits() {
    let target = [0, 4].into_iter().collect();
    let solve = |limits| {
        search(
            target,
            vec![Range(0, 3), Range(2, 4)],
            limits,
            Costs::default(),
        )
    };
    let limits = Limits::default();
    let best = solve(limits).unwrap();
    assert_eq!(best.usage.false_positives, 3);
    assert_eq!(best.usage.operations, 5);
    assert_eq!(best.usage.constants.count(), 2);
    assert!(
        solve(Limits {
            max_predicates: 1,
            ..limits
        })
        .is_none()
    );
    assert!(
        solve(Limits {
            max_operations: 4,
            ..limits
        })
        .is_none()
    );
    assert!(
        solve(Limits {
            max_constants: 1,
            ..limits
        })
        .is_none()
    );
    assert!(search(target, vec![Equal(0)], limits, Costs::default()).is_none());
}

#[test]
fn shared_input_and_splats() {
    let target = [0, 1, 8, 9].into_iter().collect();
    let best = search(
        target,
        vec![OrEqual(1, 1), OrEqual(1, 9)],
        Limits::default(),
        Costs::default(),
    )
    .unwrap();
    assert_eq!(best.usage.constants.count(), 2);
    assert_eq!(best.usage.operations, 4);
    assert_eq!(best.usage.input_ors, 1);
    let code = Masking::from(best);
    assert!(!code.false_positive);
    assert_eq!(code.build.to_string().matches("splat").count(), 2);
    assert_eq!(code.mask_body.to_string().matches("let input").count(), 1);
}

#[test]
fn matches_exhaustive_search() {
    // Exhaust every combination of up to three predicates on a tiny domain.
    let pool: Vec<_> = candidates((0..8).collect())
        .into_iter()
        .filter(|p| !matches!(p, OrEqual(_, key) if *key >= 8))
        .collect();
    // Every nonempty subset of four bytes, plus sparse targets spanning all eight.
    for bits in (1..16).chain([0b01001011, 0b10010110, 0b00100101, 0b10101010]) {
        let target: Bytes = (0..8).filter(|x| bits & (1 << x) != 0).collect();
        for costs in [
            Costs::default(),
            Costs {
                operation: 1,
                input_or: 2,
                frequent_hit: 3,
                constant: 5,
                verification: 0,
                false_positive: 1,
                pressure: 8,
            },
        ] {
            let limits = Limits {
                max_predicates: 3,
                ..Limits::default()
            };
            let mut min = u64::MAX;
            for (i, &a) in pool.iter().enumerate() {
                for j in i..pool.len() {
                    for k in j..pool.len() {
                        let mut path = vec![];
                        let mut covered = Bytes::default();
                        let mut usage = Usage::default();
                        for p in [a, pool[j], pool[k]] {
                            if path.contains(&p) {
                                continue;
                            }
                            usage = usage.extend(&path, p);
                            path.push(p);
                            covered = covered | p.coverage();
                        }
                        if (target - covered).count() == 0 {
                            usage.set_extras(covered - target);
                            min = min.min(usage.score(costs));
                        }
                    }
                }
            }
            let best = search(target, pool.clone(), limits, costs).unwrap();
            assert_eq!(best.usage.score(costs), min);
        }
    }
}

#[test]
fn four_predicates_fit_the_default_budget() {
    let predicates = [
        OrEqual(1, 3),
        OrEqual(4, 12),
        OrEqual(16, 48),
        OrEqual(64, 192),
    ];
    let target = predicates
        .iter()
        .fold(Bytes::default(), |acc, p| acc | p.coverage());
    let best = search(
        target,
        predicates.to_vec(),
        Limits::default(),
        Costs::default(),
    )
    .unwrap();
    assert_eq!(best.usage.operations, 11);
    assert_eq!(best.usage.constants.count(), 8);
    assert_eq!(best.usage.false_positives, 0);
    assert_eq!(best.usage.score(Costs::default()), 186);
}

#[test]
fn html() {
    let target = [34, 38, 39, 47, 60, 62].into_iter().collect();
    let costs = Costs::default();
    let best = optimize(target, Limits::default(), costs).unwrap();
    // Do not match '=' between '<' and '>'. It is common in markup and URLs.
    assert_eq!(
        best.predicates,
        [Range(34, 39), Equal(47), Equal(60), Equal(62)]
    );
    assert_eq!(best.usage.operations, 8);
    assert_eq!(best.usage.constants.count(), 5);
    assert_eq!(best.usage.false_positives, 3);
    assert_eq!(best.usage.score(costs), 110);
}

#[test]
fn frequent_false_positives_cost_more() {
    let mut usage = Usage::default();
    let costs = Costs::default();
    usage.set_extras(Bytes::from_slice(&[0x1c]));
    let rare = usage.score(costs);
    for byte in 0..=255u8 {
        usage.set_extras(Bytes::from_slice(&[byte]));
        if byte.is_ascii_alphanumeric() || b" \t\n\r./=:@_?&".contains(&byte) {
            assert_eq!(
                usage.score(costs),
                rare + u64::from(costs.frequent_hit),
                "{byte}"
            );
        } else if !byte.is_ascii() {
            assert_eq!(usage.score(costs), rare);
        }
        assert_eq!(usage.false_positives, 1);
    }
}

#[test]
fn final_candidate_must_cover_the_interior_too() {
    // The OR covers both endpoints but misses the pivot's interior neighbor.
    let target = Bytes::from_slice(&[0, 1, 4]);
    let limits = Limits {
        max_predicates: 1,
        ..Limits::default()
    };
    assert!(search(target, vec![OrEqual(4, 4)], limits, Costs::default()).is_none());
    let best = search(
        target,
        vec![OrEqual(4, 4), Range(0, 4)],
        limits,
        Costs::default(),
    )
    .unwrap();
    assert_eq!(best.predicates, [Range(0, 4)]);
    assert_eq!(best.usage.false_positives, 2);
}

#[test]
fn tied_scores_are_independent_of_candidate_order() {
    let target = Bytes::from_slice(&[4, 5]);
    let mut pool = vec![Range(4, 5), OrEqual(1, 5)];
    for _ in 0..2 {
        let best = search(target, pool.clone(), Limits::default(), Costs::default()).unwrap();
        assert_eq!(best.predicates, [Range(4, 5)]);
        pool.reverse();
    }
}
