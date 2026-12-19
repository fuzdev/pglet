//! Tests for `InSet`'s probe: a scan at the first probe, the hash from the second where
//! every non-NULL value and the operand are of one hashed kind, and the hash's answer
//! always the scan's.

use super::super::compare::values_equal;
use super::super::env::{InProbe, InSet};
use crate::types::{Infinite, PgNumeric, Value};
use time::macros::{date, datetime};

/// The hashed answer for `val` at a set's second probe, `None` where it scans.
fn second_probe(values: Vec<Value>, val: &Value) -> Option<(bool, bool)> {
    let set = InSet::new(values);
    assert!(
        matches!(set.probe(val), InProbe::Scan(_)),
        "the first probe scans"
    );
    match set.probe(val) {
        InProbe::Hashed {
            found, has_null, ..
        } => Some((found, has_null)),
        InProbe::Scan(_) => None,
    }
}

#[test]
fn every_hashed_kind_answers_from_the_hash() {
    let ts = |d| Value::Timestamp(Infinite::Finite(d));
    let cases: Vec<(Vec<Value>, Value, bool)> = vec![
        (vec![Value::Int4(1), Value::Int4(2)], Value::Int8(2), true),
        (vec![Value::Int2(1), Value::Int8(5)], Value::Int4(3), false),
        (vec![Value::Bool(true)], Value::Bool(false), false),
        (
            vec![Value::Text("a".into()), Value::Text("b".into())],
            Value::Text("b".into()),
            true,
        ),
        (
            vec![Value::Bytea(vec![1, 2])],
            Value::Bytea(vec![1, 2]),
            true,
        ),
        (vec![Value::Uuid([7; 16])], Value::Uuid([8; 16]), false),
        (
            vec![Value::Date(Infinite::Finite(date!(2026 - 12 - 18)))],
            Value::Date(Infinite::Infinity),
            false,
        ),
        (vec![Value::Time(5), Value::Time(6)], Value::Time(6), true),
        (
            vec![
                ts(datetime!(2026-12-18 1:00 UTC)),
                ts(datetime!(2026-12-18 2:00 UTC)),
            ],
            ts(datetime!(2026-12-18 3:00 UTC)),
            false,
        ),
        (
            vec![ts(datetime!(2026-12-18 1:00 UTC))],
            ts(datetime!(2026-12-18 3:00 +02:00)),
            true,
        ),
    ];
    for (values, val, expected) in cases {
        let scanned = values.iter().any(|v| values_equal(&val, v) == Some(true));
        assert_eq!(
            scanned, expected,
            "the case's own answer: {val:?} in {values:?}"
        );
        let hashed = second_probe(values.clone(), &val);
        assert_eq!(hashed, Some((expected, false)), "{val:?} in {values:?}");
    }
}

#[test]
fn a_null_in_the_set_is_reported_beside_the_answer() {
    let values = vec![Value::Int4(1), Value::Null];
    assert_eq!(
        second_probe(values.clone(), &Value::Int4(1)),
        Some((true, true))
    );
    assert_eq!(second_probe(values, &Value::Int4(2)), Some((false, true)));
}

#[test]
fn a_set_or_an_operand_of_no_one_hashed_kind_scans() {
    let one = PgNumeric::from_i128(1);
    for (values, val) in [
        // two kinds in the set
        (
            vec![Value::Int4(1), Value::Text("1".into())],
            Value::Int4(1),
        ),
        // `date = timestamp` compares across kinds
        (
            vec![Value::Date(Infinite::Finite(date!(2026 - 12 - 18)))],
            Value::Timestamp(Infinite::Finite(datetime!(2026-12-18 0:00 UTC))),
        ),
        // a kind that is not hashed: `1.0 = 1`
        (vec![Value::Numeric(one.clone())], Value::Numeric(one)),
        (vec![Value::Float8(0.0)], Value::Float8(-0.0)),
        // an operand of another kind than the set's
        (
            vec![Value::Int4(1)],
            Value::Numeric(PgNumeric::from_i128(1)),
        ),
        // nothing non-NULL to hash
        (vec![Value::Null, Value::Null], Value::Int4(1)),
    ] {
        assert_eq!(
            second_probe(values.clone(), &val),
            None,
            "{val:?} in {values:?}"
        );
    }
}
