//! How a native's parameters take their arguments, and the arguments it gets.
//!
//! A native declares a `Param` per parameter. The call path reads them, so
//! every verb gets the same matching, the same conversions, and the same
//! errors, and no verb looks at its arguments' syntax.

use crate::ast::Expr;
use crate::environment::Environment;
use crate::token::Token;
use crate::value::Value;
use std::cell::RefCell;
use std::rc::Rc;

/// One parameter of a native.
#[derive(Debug, Clone, Copy)]
pub struct Param {
    /// What a named argument writes before `:`. Only `Shape::Named` uses it.
    pub name: &'static str,
    pub kind: Kind,
    pub shape: Shape,
}

impl Param {
    /// A required positional parameter taking an evaluated value.
    pub const fn value(name: &'static str) -> Param {
        Param {
            name,
            kind: Kind::Value,
            shape: Shape::Required,
        }
    }

    /// A required positional parameter taking a row expression.
    pub const fn row(name: &'static str) -> Param {
        Param {
            name,
            kind: Kind::Row,
            shape: Shape::Required,
        }
    }

    /// A required positional parameter taking a column name.
    pub const fn column(name: &'static str) -> Param {
        Param {
            name,
            kind: Kind::Column,
            shape: Shape::Required,
        }
    }

    /// An optional positional parameter taking one of `words`.
    pub const fn option(name: &'static str, words: &'static [&'static str]) -> Param {
        Param {
            name,
            kind: Kind::Option(words),
            shape: Shape::Optional,
        }
    }

    /// A variadic positional parameter taking at least one value.
    pub const fn values(name: &'static str) -> Param {
        Param {
            name,
            kind: Kind::Value,
            shape: Shape::Variadic { min: 1 },
        }
    }

    /// A variadic positional parameter taking at least one column name.
    pub const fn columns(name: &'static str) -> Param {
        Param {
            name,
            kind: Kind::Column,
            shape: Shape::Variadic { min: 1 },
        }
    }

    /// A variadic positional parameter taking any number of column names.
    pub const fn any_columns(name: &'static str) -> Param {
        Param {
            name,
            kind: Kind::Column,
            shape: Shape::Variadic { min: 0 },
        }
    }

    /// A named parameter taking a column name, e.g. `on: dept`.
    pub const fn named_column(name: &'static str, required: bool) -> Param {
        Param {
            name,
            kind: Kind::Column,
            shape: Shape::Named { required },
        }
    }

    /// An optional named parameter taking one of `words`, e.g. `how: left`.
    pub const fn named_option(name: &'static str, words: &'static [&'static str]) -> Param {
        Param {
            name,
            kind: Kind::Option(words),
            shape: Shape::Named { required: false },
        }
    }

    /// Any number of `old: new` pairs of column names, e.g. `dept: department`.
    pub const fn named_columns(name: &'static str) -> Param {
        Param {
            name,
            kind: Kind::Column,
            shape: Shape::NamedRest,
        }
    }

    /// Any number of `name: row` pairs, e.g. `bonus: salary * 0.1`.
    pub const fn named_rows(name: &'static str) -> Param {
        Param {
            name,
            kind: Kind::Row,
            shape: Shape::NamedRest,
        }
    }
}

/// What the native receives for an argument.
#[derive(Debug, Clone, Copy)]
pub enum Kind {
    /// The evaluated argument, as for any call.
    Value,
    /// The unevaluated expression, run later once per row.
    Row,
    /// A bare identifier, used as a column name and never looked up.
    Column,
    /// One of these bare words, never looked up, e.g. `asc` or `desc`.
    Option(&'static [&'static str]),
}

/// How arguments are matched to a parameter.
///
/// Positional shapes come first, in order: `Required`, then `Optional`, then
/// at most one `Variadic`. The first parameter takes a `Value`, since a piped
/// value always lands there.
#[derive(Debug, Clone, Copy)]
pub enum Shape {
    /// Exactly one positional argument.
    Required,
    /// Zero or one positional argument.
    Optional,
    /// Every remaining positional argument, at least `min` of them.
    Variadic { min: usize },
    /// `name: arg`, matched by the parameter's name.
    Named { required: bool },
    /// Every named argument no `Named` parameter takes, as `name: arg` pairs,
    /// e.g. `bonus: salary * 0.1` in `add_col`.
    NamedRest,
}

/// An argument, converted by its parameter's kind.
#[derive(Debug, Clone)]
pub enum Arg {
    Value(Value),
    Row(RowExpr),
    /// The identifier, so a later `Unknown column` can point at its line.
    Column(Token),
    Option(Token),
}

/// A row expression: the syntax plus the call site's environment, so it can
/// run once per row, or be handed on, after the call that captured it.
#[derive(Debug, Clone)]
pub struct RowExpr {
    pub expr: Rc<Expr>,
    pub environment: Rc<RefCell<Environment>>,
}

/// What a parameter got.
#[derive(Debug, Clone)]
pub enum Slot {
    One(Arg),
    /// An `Optional` or `Named` parameter the call left out.
    Absent,
    /// A `Variadic` parameter's arguments, in order.
    Many(Vec<Arg>),
    /// A `NamedRest` parameter's pairs, in the order written.
    Pairs(Vec<(Token, Arg)>),
}

/// The arguments of a call, one slot per parameter, in parameter order.
#[derive(Debug, Clone)]
pub struct Arguments {
    slots: Vec<Slot>,
}

impl Arguments {
    pub fn new(slots: Vec<Slot>) -> Self {
        Arguments { slots }
    }

    /// Each slot's value in parameter order, or `None` where it was left out,
    /// for lambdas, which take only values.
    pub fn into_values(self) -> Vec<Option<Value>> {
        self.slots
            .into_iter()
            .map(|slot| match slot {
                Slot::One(Arg::Value(value)) => Some(value),
                Slot::Absent => None,
                _ => unreachable!("lambdas take only values"),
            })
            .collect()
    }

    /// A `Value` parameter's value.
    pub fn value(&self, index: usize) -> &Value {
        match self.one(index) {
            Some(Arg::Value(value)) => value,
            _ => unreachable!("parameter {} is a required value", index),
        }
    }
}

impl Arguments {
    /// A single-argument slot's argument, or `None` if it was left out.
    pub fn one(&self, index: usize) -> Option<&Arg> {
        match &self.slots[index] {
            Slot::One(arg) => Some(arg),
            Slot::Absent => None,
            _ => unreachable!("parameter {} takes one argument", index),
        }
    }

    /// A `Row` parameter's expression.
    pub fn row(&self, index: usize) -> &RowExpr {
        match self.one(index) {
            Some(Arg::Row(row)) => row,
            _ => unreachable!("parameter {} is a required row", index),
        }
    }

    /// A `Column` parameter's identifier, or `None` if it was left out.
    pub fn column(&self, index: usize) -> Option<&Token> {
        match self.one(index)? {
            Arg::Column(name) => Some(name),
            _ => unreachable!("parameter {} is a column", index),
        }
    }

    /// An `Option` parameter's word, or `None` if it was left out.
    pub fn option(&self, index: usize) -> Option<&str> {
        match self.one(index)? {
            Arg::Option(word) => Some(word.lexeme()),
            _ => unreachable!("parameter {} is an option", index),
        }
    }

    /// A `Variadic` parameter's arguments.
    pub fn many(&self, index: usize) -> &[Arg] {
        match &self.slots[index] {
            Slot::Many(args) => args,
            _ => unreachable!("parameter {} is variadic", index),
        }
    }

    /// A `NamedRest` parameter's pairs.
    pub fn pairs(&self, index: usize) -> &[(Token, Arg)] {
        match &self.slots[index] {
            Slot::Pairs(pairs) => pairs,
            _ => unreachable!("parameter {} takes named pairs", index),
        }
    }
}
