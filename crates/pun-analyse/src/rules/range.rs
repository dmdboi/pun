//! PHPStan's `RangeFunctionReturnTypeExtension`: `range()` returns one item at least, or throws a `ValueError`. With
//! constant arguments it is the list `range()` returns, up to 50 items, each combination of the arguments' constants
//! that does not throw giving one; a longer range is a non-empty list of its integer range, of floats, or of what its
//! arguments generalize to. Other arguments give a non-empty list of `int` (or of the integer range of both),
//! `float`, `float|int` for numbers or numeric strings, `string`, or else the benevolent `float|int|string`.
//!
//! PHPStan calls `range()` for the constant case; Pun does not run PHP, so [`php_range`] follows `PHP_FUNCTION(range)`
//! of PHP 8.3's ext/standard/array.c.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use mago_analyzer::plugin::context::{InvocationInfo, ProviderContext};
use mago_analyzer::plugin::provider::function::{FunctionReturnTypeProvider, FunctionTarget};
use mago_analyzer::plugin::provider::{Provider, ProviderMeta};
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::array::list::TList;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::int::TInteger;
use mago_codex::ttype::atomic::scalar::string::{TString, TStringCasing, TStringLiteral};
use mago_codex::ttype::combiner::CombinerOptions;
use mago_codex::ttype::union::TUnion;
use mago_codex::ttype::{
    combine_union_types, get_float, get_int, get_int_range, get_literal_float, get_literal_int,
    get_literal_string, get_non_empty_list, get_string,
};
use pun_phpstan::value::{Value, numeric};

static META: ProviderMeta = ProviderMeta::new("pun-range", "pun", "PHPStan's range() return type");

/// RangeFunctionReturnTypeExtension::RANGE_LENGTH_THRESHOLD: the most items a constant list holds.
const RANGE_LENGTH_THRESHOLD: usize = 50;

/// ConstantArrayTypeBuilder::ARRAY_COUNT_LIMIT: a range longer than this is not called at all.
const ARRAY_COUNT_LIMIT: f64 = 256.0;

/// HT_MAX_SIZE of a 64-bit PHP: `range()` throws for a range of this many items or more.
const HT_MAX_SIZE: u64 = 0x4000_0000;

pub(super) struct Range;

impl Provider for Range {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

impl FunctionReturnTypeProvider for Range {
    fn targets() -> FunctionTarget {
        FunctionTarget::Exact(b"range")
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let start = context.get_expression_type(invocation.get_argument(0, &[b"start"])?)?;
        let end = context.get_expression_type(invocation.get_argument(1, &[b"end"])?)?;
        let step = match invocation.get_argument(2, &[b"step"]) {
            Some(step) => context.get_expression_type(step)?.clone(),
            None => get_literal_int(1),
        };
        let union =
            || combine_union_types(start, end, context.codebase(), CombinerOptions::default());
        Some(return_type(start, end, &step, union))
    }
}

/// A constant argument of `range()`: what PHPStan's `getConstantScalarTypes()` gives that it reads.
#[derive(Clone, Debug, PartialEq)]
enum Scalar {
    Int(i64),
    Float(f64),
    String(Vec<u8>),
}

/// An item `range()` returns: an integer, a float, or a one-byte string of a range of characters.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Item {
    Int(i64),
    Float(f64),
    Char(u8),
}

fn return_type(start: &TUnion, end: &TUnion, step: &TUnion, union: impl Fn() -> TUnion) -> TUnion {
    let mut lists: Vec<TAtomic> = Vec::new();
    for start_constant in constants(start) {
        for end_constant in constants(end) {
            for step_constant in constants(step) {
                if matches!(step_constant, Scalar::String(_)) {
                    continue;
                }
                // range() would allocate every item before the length could be checked
                if length(&start_constant, &end_constant, &step_constant)
                    .is_some_and(|length| length > ARRAY_COUNT_LIMIT)
                {
                    return long(&start_constant, &end_constant, &step_constant, step);
                }
                let Some(items) = php_range(&start_constant, &end_constant, &step_constant) else {
                    continue;
                };
                if items.len() > RANGE_LENGTH_THRESHOLD {
                    return long(&start_constant, &end_constant, &step_constant, step);
                }
                let list = constant_list(&items);
                if !lists.contains(&list) {
                    lists.push(list);
                }
            }
        }
    }
    if !lists.is_empty() {
        return TUnion::from_vec(lists);
    }
    general(&union(), step)
}

/// `getConstantScalarTypes()`: the constants a type is, none when one of its members is not a constant. `true`,
/// `false` and `null` are constants that `range()` does not read, so they are left out.
fn constants(t: &TUnion) -> Vec<Scalar> {
    let mut out = Vec::new();
    for atomic in t.types.iter() {
        match atomic {
            TAtomic::Scalar(TScalar::Integer(TInteger::Literal(value))) => {
                out.push(Scalar::Int(*value));
            }
            TAtomic::Scalar(TScalar::Float(float))
                if let Some(value) = float.get_literal_value() =>
            {
                out.push(Scalar::Float(value));
            }
            TAtomic::Scalar(TScalar::String(TString {
                literal: Some(TStringLiteral::Value(value)),
                ..
            })) => out.push(Scalar::String(value.as_bytes().to_vec())),
            TAtomic::Scalar(TScalar::Bool(_)) | TAtomic::Null => {}
            _ => return Vec::new(),
        }
    }
    out
}

/// `getRangeLength()`: how many items `range()` creates for numeric arguments, or `None` when only calling it tells,
/// for a range of characters, which has 256 items at most, and for a zero, infinite or NAN argument, which throws.
fn length(start: &Scalar, end: &Scalar, step: &Scalar) -> Option<f64> {
    if let (Scalar::String(start), Scalar::String(end)) = (start, end)
        && number(start).is_none()
        && number(end).is_none()
    {
        return None;
    }
    // a non-numeric string next to a number is 0
    let value = |scalar: &Scalar| match scalar {
        Scalar::Int(value) => *value as f64,
        Scalar::Float(value) => *value,
        Scalar::String(value) => number(value).unwrap_or(0.0),
    };
    let step = value(step).abs();
    if step == 0.0 {
        return None;
    }
    let length = (value(end) - value(start)).abs() / step;
    length.is_finite().then(|| length.floor() + 1.0)
}

/// `is_numeric($value) ? (float) $value : null` for a string.
fn number(value: &[u8]) -> Option<f64> {
    match numeric(std::str::from_utf8(value).ok()?)? {
        Value::Int(value) => Some(value as f64),
        Value::Float(value) => Some(value),
        _ => None,
    }
}

/// `getLongRangeType()`: integers between the two ends, floats for a float step, or else what the three arguments
/// generalize to.
fn long(start: &Scalar, end: &Scalar, step: &Scalar, step_type: &TUnion) -> TUnion {
    if let (Scalar::Int(start), Scalar::Int(end), Scalar::Int(_)) = (start, end, step) {
        return get_non_empty_list(get_int_range(Some(*start.min(end)), Some(*start.max(end))));
    }
    if !step_type.types.is_empty()
        && step_type
            .types
            .iter()
            .all(|atomic| matches!(atomic, TAtomic::Scalar(TScalar::Float(_))))
    {
        return get_non_empty_list(get_float());
    }
    let mut types = vec![generalized(start), generalized(end)];
    for atomic in step_type.types.iter() {
        types.push(match atomic {
            TAtomic::Scalar(TScalar::Integer(TInteger::Literal(value))) => {
                generalized(&Scalar::Int(*value))
            }
            TAtomic::Scalar(TScalar::Float(float))
                if let Some(value) = float.get_literal_value() =>
            {
                generalized(&Scalar::Float(value))
            }
            other => other.clone(),
        });
    }
    let mut unique: Vec<TAtomic> = Vec::new();
    for atomic in types {
        if !unique.contains(&atomic) {
            unique.push(atomic);
        }
    }
    get_non_empty_list(TUnion::from_vec(unique))
}

/// A constant generalized with `GeneralizePrecision::moreSpecific()`: `int`, `float`, or a literal string that keeps
/// whether it is numeric, non-falsy or non-empty, and lowercase or uppercase.
fn generalized(scalar: &Scalar) -> TAtomic {
    match scalar {
        Scalar::Int(_) => get_int().types[0].clone(),
        Scalar::Float(_) => get_float().types[0].clone(),
        Scalar::String(value) if value.is_empty() => TAtomic::Scalar(TScalar::String(TString {
            literal: Some(TStringLiteral::Unspecified),
            ..TString::general()
        })),
        Scalar::String(value) => {
            let lowercase = value.to_ascii_lowercase() == *value;
            let uppercase = value.to_ascii_uppercase() == *value;
            TAtomic::Scalar(TScalar::String(TString {
                literal: Some(TStringLiteral::Unspecified),
                is_numeric: number(value).is_some(),
                is_truthy: value.as_slice() != b"0",
                is_non_empty: true,
                casing: match (lowercase, uppercase) {
                    (true, true) => TStringCasing::Both,
                    (true, false) => TStringCasing::Lowercase,
                    (false, true) => TStringCasing::Uppercase,
                    (false, false) => TStringCasing::Unspecified,
                },
                ..TString::general()
            }))
        }
    }
}

/// The non-empty list PHPStan gives arguments that are not constants, or whose constants all throw.
fn general(argument: &TUnion, step: &TUnion) -> TUnion {
    fn all(t: &TUnion, is: fn(&TAtomic) -> bool) -> bool {
        !t.types.is_empty() && t.types.iter().all(is)
    }
    fn integer(atomic: &TAtomic) -> bool {
        matches!(atomic, TAtomic::Scalar(TScalar::Integer(_)))
    }
    fn float(atomic: &TAtomic) -> bool {
        matches!(atomic, TAtomic::Scalar(TScalar::Float(_)))
    }
    fn number(atomic: &TAtomic) -> bool {
        integer(atomic) || float(atomic)
    }
    fn numeric_string(atomic: &TAtomic) -> bool {
        matches!(atomic, TAtomic::Scalar(TScalar::String(s)) if s.is_numeric)
    }
    fn string(atomic: &TAtomic) -> bool {
        matches!(atomic, TAtomic::Scalar(TScalar::String(_)))
    }
    if all(argument, integer) && all(step, integer) {
        if let [
            TAtomic::Scalar(TScalar::Integer(
                TInteger::Range(..) | TInteger::From(_) | TInteger::To(_),
            )),
        ] = argument.types.as_ref()
        {
            return get_non_empty_list(argument.clone());
        }
        return get_non_empty_list(get_int());
    }
    if all(argument, float) {
        return get_non_empty_list(get_float());
    }
    if all(argument, number) || all(argument, numeric_string) {
        return get_non_empty_list(TUnion::from_vec(vec![
            get_float().types[0].clone(),
            get_int().types[0].clone(),
        ]));
    }
    if all(argument, string) {
        return get_non_empty_list(get_string());
    }
    get_non_empty_list(super::return_types::benevolent(TUnion::from_vec(vec![
        get_float().types[0].clone(),
        get_int().types[0].clone(),
        get_string().types[0].clone(),
    ])))
}

/// The constant list of the items `range()` returns.
fn constant_list(items: &[Item]) -> TAtomic {
    let elements: BTreeMap<usize, (bool, TUnion)> = items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let value = match item {
                Item::Int(value) => get_literal_int(*value),
                Item::Float(value) => get_literal_float(*value),
                Item::Char(byte) => get_literal_string(mago_word::word([*byte])),
            };
            (index, (false, value))
        })
        .collect();
    TAtomic::Array(TArray::List(TList::from_known_elements(elements)))
}

/// How `php_range_process_input()` reads `$start` or `$end`: as a number, a numeric string of one digit (which may
/// still give a range of characters), or another string, whose first byte is read.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Kind {
    Long,
    Double,
    String,
    Digit,
}

/// An argument read by `php_range_process_input()`: its kind, its integer and float values, and its first byte.
#[derive(Clone, Copy)]
struct Input {
    kind: Kind,
    long: i64,
    double: f64,
    byte: u8,
}

/// `php_range_process_input()`: `None` for an infinite or NAN float, which throws. An empty string is 0, and a
/// string that is not numeric is 0 next to a number.
fn input(scalar: &Scalar) -> Option<Input> {
    let read = |kind, long, double, byte| {
        Some(Input {
            kind,
            long,
            double,
            byte,
        })
    };
    match scalar {
        Scalar::Int(value) => read(Kind::Long, *value, *value as f64, 0),
        Scalar::Float(value) => value.is_finite().then_some(Input {
            kind: Kind::Double,
            long: 0,
            double: *value,
            byte: 0,
        }),
        Scalar::String(value) if value.is_empty() => read(Kind::Long, 0, 0.0, 0),
        Scalar::String(value) => match std::str::from_utf8(value).ok().and_then(numeric) {
            Some(Value::Float(double)) => double.is_finite().then_some(Input {
                kind: Kind::Double,
                long: 0,
                double,
                byte: value[0],
            }),
            Some(Value::Int(long)) => {
                let kind = if value.len() == 1 {
                    Kind::Digit
                } else {
                    Kind::Long
                };
                read(kind, long, long as f64, value[0])
            }
            _ => read(Kind::String, 0, 0.0, value[0]),
        },
    }
}

/// `PHP_FUNCTION(range)` of PHP 8.3, its warnings silenced as PHPStan's `@range()` does: the items, or `None` where
/// it throws a `ValueError`.
fn php_range(start: &Scalar, end: &Scalar, step: &Scalar) -> Option<Vec<Item>> {
    let (step_long, step_double, negative, step_is_double) = match step {
        Scalar::Float(value) => {
            if !value.is_finite() {
                return None;
            }
            let double = value.abs();
            // zend_dval_to_lval() and zend_is_long_compatible()
            let fits = double < 9_223_372_036_854_775_808.0;
            let long = if fits { double as i64 } else { 0 };
            (long, double, *value < 0.0, !(fits && long as f64 == double))
        }
        Scalar::Int(value) => {
            if *value == i64::MIN {
                return None;
            }
            (value.abs(), value.unsigned_abs() as f64, *value < 0, false)
        }
        Scalar::String(_) => return None,
    };
    if step_double == 0.0 {
        return None;
    }
    let mut start = input(start)?;
    let mut end = input(end)?;
    if start.kind >= Kind::String || end.kind >= Kind::String {
        if start.kind < Kind::String || end.kind < Kind::String {
            if start.kind < Kind::String {
                end.kind = Kind::Long;
            } else {
                start.kind = Kind::Long;
            }
        } else if step_is_double {
            start.kind = Kind::Long;
            end.kind = Kind::Long;
        } else {
            return characters(start.byte, end.byte, step_long, negative);
        }
    }
    if start.kind == Kind::Double || end.kind == Kind::Double || step_is_double {
        return floats(start.double, end.double, step_double, negative);
    }
    integers(start.long, end.long, step_long.unsigned_abs(), negative)
}

/// The range of characters between the first bytes of two strings.
fn characters(mut low: u8, high: u8, step: i64, negative: bool) -> Option<Vec<Item>> {
    let mut items = Vec::new();
    match low.cmp(&high) {
        Ordering::Greater => {
            if i64::from(low - high) < step {
                return None;
            }
            while low >= high {
                items.push(Item::Char(low));
                if i64::from(low) - step < 0 {
                    break;
                }
                low -= step as u8;
            }
        }
        Ordering::Less => {
            if negative || i64::from(high - low) < step {
                return None;
            }
            while low <= high {
                items.push(Item::Char(low));
                if i64::from(low) + step > 255 {
                    break;
                }
                low += step as u8;
            }
        }
        Ordering::Equal => items.push(Item::Char(low)),
    }
    Some(items)
}

/// The range of floats, its size rounded half up as `RANGE_CHECK_DOUBLE_INIT_ARRAY` does, which throws from
/// `HT_MAX_SIZE` items, an infinite size too.
fn floats(start: f64, end: f64, step: f64, negative: bool) -> Option<Vec<Item>> {
    let mut items = Vec::new();
    if start > end {
        if start - end < step {
            return None;
        }
        let size = size(start - end, step)?;
        for i in 0..size {
            // the first item is `$start` itself, -0.0 included
            let element = if i == 0 {
                start
            } else {
                start - (i as f64 * step)
            };
            if element < end {
                break;
            }
            items.push(Item::Float(element));
        }
    } else if end > start {
        if negative {
            return None;
        }
        if end - start < step {
            return None;
        }
        let size = size(end - start, step)?;
        for i in 0..size {
            let element = if i == 0 {
                start
            } else {
                start + (i as f64 * step)
            };
            if element > end {
                break;
            }
            items.push(Item::Float(element));
        }
    } else {
        items.push(Item::Float(start));
    }
    Some(items)
}

/// `RANGE_CHECK_DOUBLE_INIT_ARRAY`: the number of floats a span holds, or `None` where it throws.
fn size(span: f64, step: f64) -> Option<u64> {
    let size = (span / step) + 1.0;
    (size < HT_MAX_SIZE as f64).then(|| size.round() as u64)
}

/// The range of integers, counted in unsigned arithmetic as `RANGE_CHECK_LONG_INIT_ARRAY` does, which throws from
/// `HT_MAX_SIZE` items.
fn integers(start: i64, end: i64, step: u64, negative: bool) -> Option<Vec<Item>> {
    let mut items = Vec::new();
    match start.cmp(&end) {
        Ordering::Greater => {
            let span = (start as u64).wrapping_sub(end as u64);
            if span < step || span / step >= HT_MAX_SIZE - 1 {
                return None;
            }
            for i in 0..=span / step {
                items.push(Item::Int(start.wrapping_sub((i * step) as i64)));
            }
        }
        Ordering::Less => {
            let span = (end as u64).wrapping_sub(start as u64);
            if negative || span < step || span / step >= HT_MAX_SIZE - 1 {
                return None;
            }
            for i in 0..=span / step {
                items.push(Item::Int(start.wrapping_add((i * step) as i64)));
            }
        }
        Ordering::Equal => items.push(Item::Int(start)),
    }
    Some(items)
}
