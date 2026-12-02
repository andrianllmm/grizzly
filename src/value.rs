//! Runtime values produced by the evaluator.

use crate::ast::LiteralValue;
use crate::function::Function;
use crate::native::Native;
use crate::table::Table;
use std::cmp::Ordering;
use std::fmt;
use std::rc::Rc;

/// A Grizzly value. Grizzly is dynamically typed, so the evaluator matches on
/// the variant to find out what it's holding.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Int(i64),
    Float(f64),
    Str(String),
    Bool(bool),
    Null,
    /// A built-in function, e.g. `print`.
    Native(&'static Native),
    /// A lambda, shared so copies of the value are the same function.
    Function(Rc<Function>),
    /// Lists are immutable, so copies share one `Vec` instead of cloning it.
    List(Rc<Vec<Value>>),
    /// Immutable like lists, so copies share one table.
    Table(Rc<Table>),
}

impl From<LiteralValue> for Value {
    fn from(literal: LiteralValue) -> Self {
        match literal {
            LiteralValue::Int(n) => Value::Int(n),
            LiteralValue::Float(n) => Value::Float(n),
            LiteralValue::Str(s) => Value::Str(s),
            LiteralValue::Bool(b) => Value::Bool(b),
            LiteralValue::Null => Value::Null,
        }
    }
}

/// How `--eval` and the REPL print a value.
impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Value::Int(n) => write!(f, "{}", n),
            // Debug keeps the `.0` on whole floats, so `Float` never prints like an `Int`.
            Value::Float(n) => write!(f, "{:?}", n),
            // Unquoted, so `"hi" ++ " there"` prints `hi there`.
            Value::Str(s) => write!(f, "{}", s),
            Value::Bool(b) => write!(f, "{}", b),
            Value::Null => write!(f, "null"),
            Value::Native(native) => write!(f, "<native fn {}>", native.name),
            Value::Function(_) => write!(f, "<fn>"),
            // Elements print by these same rules, so `["a", 1.0]` prints `[a, 1.0]`.
            Value::List(elements) => {
                write!(f, "[")?;
                for (i, element) in elements.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{}", element)?;
                }
                write!(f, "]")
            }
            Value::Table(table) => write!(f, "{}", table),
        }
    }
}

/// Whether a value counts as true: zero, `null`, `false`, `""`, and `[]` don't.
pub fn is_truthy(val: &Value) -> bool {
    match val {
        Value::Int(n) => *n != 0,
        Value::Float(f) => *f != 0.0,
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Str(s) => !s.is_empty(),
        Value::List(elements) => !elements.is_empty(),
        Value::Table(table) => !table.is_empty(),
        Value::Native(_) | Value::Function(_) => true,
    }
}

/// Whether two values are equal. Numbers compare by value across `Int` and
/// `Float`, so `1 == 1.0`; any other mix of types is unequal. Lists compare
/// element by element by this same rule, so `[1] == [1.0]`.
pub fn is_equal(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::List(l), Value::List(r)) => slices_equal(l, r),
        (Value::Table(l), Value::Table(r)) => {
            l.names() == r.names()
                && l.columns()
                    .iter()
                    .zip(r.columns())
                    .all(|(l, r)| slices_equal(l, r))
        }
        _ => match numbers(left, right) {
            Some(Numbers::Ints(n, m)) => n == m,
            Some(Numbers::Floats(n, m)) => n == m,
            None => left == right,
        },
    }
}

/// Equal lengths and pairwise-equal elements.
fn slices_equal(left: &[Value], right: &[Value]) -> bool {
    left.len() == right.len() && left.iter().zip(right).all(|(l, r)| is_equal(l, r))
}

/// Both operands of an arithmetic operator, promoted to a common type.
pub enum Numbers {
    Ints(i64, i64),
    /// At least one operand was a `Float`, so the `Int` one (if any) is promoted.
    Floats(f64, f64),
}

impl Numbers {
    /// How the two compare. Mixed operands compare as floats.
    pub fn ordering(&self) -> Option<Ordering> {
        match self {
            Numbers::Ints(n, m) => n.partial_cmp(m),
            Numbers::Floats(n, m) => n.partial_cmp(m),
        }
    }
}

/// How two values order by the comparison rules: two `Str`s or two numbers.
/// `Ok(None)` when a `NaN` leaves them unordered.
pub fn ordering(left: &Value, right: &Value) -> Result<Option<Ordering>, Incomparable> {
    match (left, right) {
        // `str`'s order is byte order, which for UTF-8 is code point order.
        (Value::Str(l), Value::Str(r)) => Ok(Some(l.cmp(r))),
        _ => numbers(left, right)
            .map(|numbers| numbers.ordering())
            .ok_or(Incomparable),
    }
}

/// Pairs up two numbers, or `None` if either isn't one.
pub fn numbers(left: &Value, right: &Value) -> Option<Numbers> {
    match (left, right) {
        (&Value::Int(n), &Value::Int(m)) => Some(Numbers::Ints(n, m)),
        (&Value::Int(n), &Value::Float(m)) => Some(Numbers::Floats(n as f64, m)),
        (&Value::Float(n), &Value::Int(m)) => Some(Numbers::Floats(n, m as f64)),
        (&Value::Float(n), &Value::Float(m)) => Some(Numbers::Floats(n, m)),
        _ => None,
    }
}

/// Two values that have no order: not two strings, and not two numbers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Incomparable;
