//! The aggregates: `sum`, `mean`, `median`, `min`, `max`, and `count`.
//!
//! Each reduces values to one. The values come from a `List`, or from a row
//! expression run over a `summarize` group (see README Group context), so
//! these never see where they came from. `null`s are missing values, so every
//! aggregate skips them.

use crate::evaluator::{RuntimeErrorKind, ordering};
use crate::value::Value;
use std::cmp::Ordering;

/// Which aggregate to apply.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Aggregate {
    Sum,
    Mean,
    Median,
    Min,
    Max,
    Count,
}

impl Aggregate {
    /// Reduces `values` to one value.
    pub fn apply(self, values: &[Value]) -> Result<Value, RuntimeErrorKind> {
        let values: Vec<&Value> = values
            .iter()
            .filter(|v| !matches!(v, Value::Null))
            .collect();
        match self {
            Aggregate::Sum => sum(&numbers(&values)?),
            Aggregate::Mean => Ok(mean(&numbers(&values)?)),
            Aggregate::Median => Ok(median(numbers(&values)?)),
            Aggregate::Min => extreme(&values, Ordering::Less),
            Aggregate::Max => extreme(&values, Ordering::Greater),
            Aggregate::Count => Ok(Value::Int(values.len() as i64)),
        }
    }
}

/// `values` if each is a number, else `Values must be numbers`.
fn numbers<'a>(values: &[&'a Value]) -> Result<Vec<&'a Value>, RuntimeErrorKind> {
    if values
        .iter()
        .all(|v| matches!(v, Value::Int(_) | Value::Float(_)))
    {
        Ok(values.to_vec())
    } else {
        Err(RuntimeErrorKind::NotNumbers)
    }
}

/// Exact while every value is an `Int`, so an `Int` total can overflow like
/// `+`. With any `Float`, the total is a `Float`. `0` for no values.
fn sum(numbers: &[&Value]) -> Result<Value, RuntimeErrorKind> {
    let mut ints = Some(0i64);
    for number in numbers {
        ints = match (ints, number) {
            (Some(total), Value::Int(n)) => Some(
                total
                    .checked_add(*n)
                    .ok_or(RuntimeErrorKind::IntegerOverflow)?,
            ),
            _ => None,
        };
    }
    Ok(match ints {
        Some(total) => Value::Int(total),
        None => Value::Float(numbers.iter().map(|n| float(n)).sum()),
    })
}

/// Always a `Float`, so `mean([1, 2])` is `1.5`. `null` for no values.
fn mean(numbers: &[&Value]) -> Value {
    if numbers.is_empty() {
        return Value::Null;
    }
    let total: f64 = numbers.iter().map(|n| float(n)).sum();
    Value::Float(total / numbers.len() as f64)
}

/// The middle value, kept as is; for an even count, the mean of the two
/// middle ones. `null` for no values.
fn median(mut numbers: Vec<&Value>) -> Value {
    // A `NaN` has no place in the order, so the median is unknown.
    if numbers.iter().any(|n| float(n).is_nan()) {
        return Value::Float(f64::NAN);
    }
    numbers.sort_by(|a, b| float(a).total_cmp(&float(b)));
    let middle = numbers.len() / 2;
    match numbers.len() {
        0 => Value::Null,
        n if n % 2 == 1 => numbers[middle].clone(),
        _ => Value::Float((float(numbers[middle - 1]) + float(numbers[middle])) / 2.0),
    }
}

/// The value furthest toward `toward` by the comparison rules, so `min` and
/// `max` work on strings too. `null` for no values.
fn extreme(values: &[&Value], toward: Ordering) -> Result<Value, RuntimeErrorKind> {
    let Some(&first) = values.first() else {
        return Ok(Value::Null);
    };
    // Checked against `first` too, so a lone `Bool` doesn't pass.
    if values.iter().any(|v| ordering(first, v).is_err()) {
        return Err(RuntimeErrorKind::NotOrderable);
    }
    // As in `median`, a `NaN` makes the answer unknown.
    if values
        .iter()
        .any(|v| matches!(v, Value::Float(n) if n.is_nan()))
    {
        return Ok(Value::Float(f64::NAN));
    }
    let mut best = first;
    for &value in values {
        if matches!(ordering(value, best), Ok(Some(o)) if o == toward) {
            best = value;
        }
    }
    Ok(best.clone())
}

/// A number as a `Float`, for arithmetic that mixes types.
fn float(number: &Value) -> f64 {
    match *number {
        Value::Int(n) => n as f64,
        Value::Float(n) => n,
        _ => unreachable!("checked by `numbers`"),
    }
}
