//! Natives that choose or order a table's rows: `filter`, `sort`, `head`,
//! `tail`, `slice`, and `distinct`.

use super::{Native, column_names, group_rows, table_argument, wrong_type};
use crate::evaluator::{Interpreter, RuntimeError, RuntimeErrorKind, column_index};
use crate::params::{Arguments, Param};
use crate::token::Token;
use crate::value::{Value, is_truthy, ordering};
use std::cmp::Ordering;
use std::rc::Rc;

/// `filter(t, expr)`: the rows of `t` where `expr` is truthy.
pub const FILTER: Native = Native::new(
    "filter",
    &[Param::value("t"), Param::row("condition")],
    filter,
);

fn filter(
    interpreter: &mut Interpreter,
    paren: &Token,
    arguments: &Arguments,
) -> Result<Value, RuntimeError> {
    let table = table_argument(arguments, paren)?;
    // Top to bottom, so the condition sees rows in order; with no rows it
    // never runs.
    let mut kept = Vec::new();
    interpreter.eval_rows(arguments.row(1), table, |row, value| {
        if is_truthy(&value) {
            kept.push(row);
        }
        Ok(())
    })?;
    Ok(Value::Table(Rc::new(table.rows(&kept))))
}

/// `sort(t, col, asc | desc)`: the rows of `t`, stably ordered by `col`.
pub const SORT: Native = Native::new(
    "sort",
    &[
        Param::value("t"),
        Param::column("col"),
        Param::option("direction", &["asc", "desc"]),
    ],
    sort,
);

fn sort(_: &mut Interpreter, paren: &Token, arguments: &Arguments) -> Result<Value, RuntimeError> {
    let table = table_argument(arguments, paren)?;
    let name = arguments.column(1).expect("a required column");
    let column = &table.columns()[column_index(table, name)?];
    // Checked before sorting, since `sort_by`'s comparison can't fail.
    if !is_sortable(column) {
        return Err(RuntimeError::new(name, RuntimeErrorKind::UnsortableColumn));
    }
    let descending = arguments.option(2) == Some("desc");
    let mut order: Vec<usize> = (0..table.len()).collect();
    // `sort_by` is stable, so ties keep their order.
    order.sort_by(|&a, &b| sort_order(&column[a], &column[b], descending));
    Ok(Value::Table(Rc::new(table.rows(&order))))
}

/// Whether every cell orders against every other: all numbers or all
/// strings, ignoring `null`s.
fn is_sortable(column: &[Value]) -> bool {
    let mut cells = column.iter().filter(|cell| !matches!(cell, Value::Null));
    // `first` against itself too, so a lone `Bool` doesn't pass.
    let Some(first) = cells.clone().next() else {
        return true;
    };
    cells.all(|cell| ordering(first, cell).is_ok())
}

/// How two cells of a sortable column order. `null` and `NaN` have no
/// ordering, so they go last in either direction.
fn sort_order(a: &Value, b: &Value, descending: bool) -> Ordering {
    let unordered = |cell: &Value| match cell {
        Value::Null => true,
        Value::Float(n) => n.is_nan(),
        _ => false,
    };
    match (unordered(a), unordered(b)) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Greater,
        (false, true) => Ordering::Less,
        (false, false) => {
            let ordering = ordering(a, b)
                .ok()
                .flatten()
                .expect("a sortable column's ordered cells compare");
            if descending {
                ordering.reverse()
            } else {
                ordering
            }
        }
    }
}

const COUNT: &[Param] = &[Param::value("t"), Param::value("n")];

/// `head(t, n)`: the first `n` rows of `t`.
pub const HEAD: Native = Native::new("head", COUNT, head);

fn head(_: &mut Interpreter, paren: &Token, arguments: &Arguments) -> Result<Value, RuntimeError> {
    let table = table_argument(arguments, paren)?;
    let to = row_bound(arguments, 1, table.len(), paren)?;
    Ok(row_range(table, 0, to))
}

/// `tail(t, n)`: the last `n` rows of `t`.
pub const TAIL: Native = Native::new("tail", COUNT, tail);

fn tail(_: &mut Interpreter, paren: &Token, arguments: &Arguments) -> Result<Value, RuntimeError> {
    let table = table_argument(arguments, paren)?;
    let len = table.len();
    let n = row_bound(arguments, 1, len, paren)?;
    Ok(row_range(table, len - n, len))
}

/// `slice(t, from, to)`: rows `from` up to but not including `to`.
pub const SLICE: Native = Native::new(
    "slice",
    &[Param::value("t"), Param::value("from"), Param::value("to")],
    slice,
);

fn slice(_: &mut Interpreter, paren: &Token, arguments: &Arguments) -> Result<Value, RuntimeError> {
    let table = table_argument(arguments, paren)?;
    let len = table.len();
    let from = row_bound(arguments, 1, len, paren)?;
    let to = row_bound(arguments, 2, len, paren)?;
    // `from` past `to` is an empty range, not an error.
    Ok(row_range(table, from.min(to), to))
}

/// The rows `from` up to but not including `to`, as a table.
fn row_range(table: &crate::table::Table, from: usize, to: usize) -> Value {
    let rows: Vec<usize> = (from..to).collect();
    Value::Table(Rc::new(table.rows(&rows)))
}

/// The row count or index argument at `index`, clamped to `len`, so any
/// count past the end means all rows.
fn row_bound(
    arguments: &Arguments,
    index: usize,
    len: usize,
    paren: &Token,
) -> Result<usize, RuntimeError> {
    let kind = match *arguments.value(index) {
        Value::Int(n) if n < 0 => RuntimeErrorKind::NegativeArgument,
        // Too big for `usize` is past the end anyway.
        Value::Int(n) => return Ok(usize::try_from(n).map_or(len, |n| n.min(len))),
        _ => wrong_type("an integer"),
    };
    Err(RuntimeError::new(paren, kind))
}

/// `distinct(t, col...)`: the first row of each combination of `col`s.
pub const DISTINCT: Native = Native::new(
    "distinct",
    &[Param::value("t"), Param::any_columns("cols")],
    distinct,
);

fn distinct(
    _: &mut Interpreter,
    paren: &Token,
    arguments: &Arguments,
) -> Result<Value, RuntimeError> {
    let table = table_argument(arguments, paren)?;
    // No columns means the whole row is the combination.
    let names = arguments.many(1);
    let keys: Vec<usize> = if names.is_empty() {
        (0..table.names().len()).collect()
    } else {
        column_names(names)
            .map(|name| column_index(table, name))
            .collect::<Result<_, _>>()?
    };
    let first_rows: Vec<usize> = group_rows(table, &keys)
        .iter()
        .map(|rows| rows[0])
        .collect();
    Ok(Value::Table(Rc::new(table.rows(&first_rows))))
}
