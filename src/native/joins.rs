//! Natives that combine tables: `join` and `concat`.

use super::{Native, table_argument, wrong_type};
use crate::evaluator::{Interpreter, RuntimeError, RuntimeErrorKind, column_index};
use crate::params::{Arg, Arguments, Param};
use crate::table::Table;
use crate::token::{Token, TokenType};
use crate::value::{Value, is_equal};
use std::rc::Rc;

/// `join(t, other, on: col, how: inner | left)`: the rows of `t` with the
/// matching rows of `other`.
pub const JOIN: Native = Native::new(
    "join",
    &[
        Param::value("t"),
        Param::value("other"),
        Param::named_column("on", true),
        Param::named_option("how", &["inner", "left"]),
    ],
    join,
);

fn join(_: &mut Interpreter, paren: &Token, arguments: &Arguments) -> Result<Value, RuntimeError> {
    let left = table_argument(arguments, paren)?;
    let right = match arguments.value(1) {
        Value::Table(table) => table,
        _ => return Err(RuntimeError::new(paren, wrong_type("a table"))),
    };
    let on = arguments.column(2).expect("`on` is required");
    let left_key = column_index(left, on)?;
    let right_key = column_index(right, on)?;
    let keep_unmatched = arguments.option(3) == Some("left");

    // `other`'s columns after the key; a name `t` has too would be repeated.
    let right_columns: Vec<usize> = (0..right.names().len())
        .filter(|&i| i != right_key)
        .collect();
    for &i in &right_columns {
        let name = &right.names()[i];
        if left.index_of(name).is_some() {
            let token = Token::new(TokenType::Identifier, name, paren.line());
            return Err(RuntimeError::new(&token, RuntimeErrorKind::ColumnExists));
        }
    }

    // Each output row as a row of `t` and, if any, a row of `other`.
    // A `null` key matches nothing. Values don't hash, so each row scans
    // `other`: quadratic, fine at this scale.
    let (left_cells, right_cells) = (&left.columns()[left_key], &right.columns()[right_key]);
    let mut pairs: Vec<(usize, Option<usize>)> = Vec::new();
    for (i, key) in left_cells.iter().enumerate() {
        let before = pairs.len();
        if !matches!(key, Value::Null) {
            for (j, other) in right_cells.iter().enumerate() {
                if is_equal(key, other) {
                    pairs.push((i, Some(j)));
                }
            }
        }
        if keep_unmatched && pairs.len() == before {
            pairs.push((i, None));
        }
    }

    let mut names = left.names().to_vec();
    let mut columns: Vec<Rc<Vec<Value>>> = left
        .columns()
        .iter()
        .map(|column| Rc::new(pairs.iter().map(|&(i, _)| column[i].clone()).collect()))
        .collect();
    for &c in &right_columns {
        names.push(right.names()[c].clone());
        let column = &right.columns()[c];
        columns.push(Rc::new(
            pairs
                .iter()
                .map(|&(_, j)| j.map_or(Value::Null, |j| column[j].clone()))
                .collect(),
        ));
    }
    let table = Table::new(names, columns)
        .map_err(|e| RuntimeError::new(paren, RuntimeErrorKind::InvalidTable(e)))?;
    Ok(Value::Table(Rc::new(table)))
}

/// `concat(t...)`: the rows of each table, one after another. Every table
/// needs the first one's column names, in the same order.
pub const CONCAT: Native = Native::new("concat", &[Param::values("tables")], concat);

fn concat(
    _: &mut Interpreter,
    paren: &Token,
    arguments: &Arguments,
) -> Result<Value, RuntimeError> {
    let mut tables = Vec::new();
    for arg in arguments.many(0) {
        match arg {
            Arg::Value(Value::Table(table)) => tables.push(table),
            _ => return Err(RuntimeError::new(paren, wrong_type("a table"))),
        }
    }
    let first = tables[0];
    if tables.iter().any(|table| table.names() != first.names()) {
        return Err(RuntimeError::new(
            paren,
            RuntimeErrorKind::MismatchedColumns,
        ));
    }
    let columns = (0..first.names().len())
        .map(|c| {
            Rc::new(
                tables
                    .iter()
                    .flat_map(|table| table.columns()[c].iter().cloned())
                    .collect(),
            )
        })
        .collect();
    let table = Table::new(first.names().to_vec(), columns)
        .map_err(|e| RuntimeError::new(paren, RuntimeErrorKind::InvalidTable(e)))?;
    Ok(Value::Table(Rc::new(table)))
}
