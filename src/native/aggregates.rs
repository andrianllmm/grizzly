//! The aggregate natives: `sum`, `mean`, `median`, `min`, `max`, and `count`.
//! What each computes is in `crate::aggregate`; this is how they take their
//! argument.

use super::{Native, wrong_type};
use crate::aggregate::Aggregate;
use crate::evaluator::{Interpreter, RuntimeError};
use crate::params::{Arg, Arguments, Param};
use crate::token::Token;
use crate::value::Value;

const VALUES: &[Param] = &[Param::value("values")];

/// Inside a `summarize` argument, an aggregate runs its argument once per
/// row of the group instead of taking a list.
const GROUP_VALUES: &[Param] = &[Param::row("values")];

const fn aggregate(name: &'static str, run: super::Run) -> Native {
    Native {
        name,
        params: VALUES,
        group_params: Some(GROUP_VALUES),
        run,
    }
}

/// `sum(values)`: the total of the numbers.
pub const SUM: Native = aggregate("sum", |i, p, a| reduce(i, p, a, Aggregate::Sum));

/// `mean(values)`: the average of the numbers, as a `Float`.
pub const MEAN: Native = aggregate("mean", |i, p, a| reduce(i, p, a, Aggregate::Mean));

/// `median(values)`: the middle number.
pub const MEDIAN: Native = aggregate("median", |i, p, a| reduce(i, p, a, Aggregate::Median));

/// `min(values)`: the smallest value, by the comparison rules.
pub const MIN: Native = aggregate("min", |i, p, a| reduce(i, p, a, Aggregate::Min));

/// `max(values)`: the largest value, by the comparison rules.
pub const MAX: Native = aggregate("max", |i, p, a| reduce(i, p, a, Aggregate::Max));

/// `count(values)`: how many values there are.
pub const COUNT: Native = aggregate("count", |i, p, a| reduce(i, p, a, Aggregate::Count));

/// Applies `aggregate` to the argument: a row expression in a group, a list
/// anywhere else.
fn reduce(
    interpreter: &mut Interpreter,
    paren: &Token,
    arguments: &Arguments,
    aggregate: Aggregate,
) -> Result<Value, RuntimeError> {
    let error = |kind| RuntimeError::new(paren, kind);
    let values = match arguments.one(0) {
        Some(Arg::Row(row)) => interpreter.eval_aggregate(row)?,
        Some(Arg::Value(Value::List(values))) => values.to_vec(),
        _ => return Err(error(wrong_type("a list"))),
    };
    aggregate.apply(&values).map_err(error)
}
