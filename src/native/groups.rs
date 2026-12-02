//! Natives that group a table and reduce each group: `group_by` and
//! `summarize`.

use super::{Native, column_names, group_rows, table_argument};
use crate::evaluator::{Interpreter, RuntimeError, RuntimeErrorKind, column_index};
use crate::params::{Arg, Arguments, Param};
use crate::table::Table;
use crate::token::Token;
use crate::value::Value;
use std::rc::Rc;

/// `group_by(t, col...)`: `t` with those columns marked for `summarize`.
pub const GROUP_BY: Native = Native::new(
    "group_by",
    &[Param::value("t"), Param::columns("cols")],
    group_by,
);

fn group_by(
    _: &mut Interpreter,
    paren: &Token,
    arguments: &Arguments,
) -> Result<Value, RuntimeError> {
    let table = table_argument(arguments, paren)?;
    let mut keys = Vec::new();
    for name in column_names(arguments.many(1)) {
        let index = column_index(table, name)?;
        // Naming a column twice marks it once.
        if !keys.contains(&index) {
            keys.push(index);
        }
    }
    Ok(Value::Table(Rc::new(table.grouped(keys))))
}

/// `summarize(t, name: agg, ...)`: one row per group of `t`.
pub const SUMMARIZE: Native = Native::new(
    "summarize",
    &[Param::value("t"), Param::named_rows("cols")],
    summarize,
);

fn summarize(
    interpreter: &mut Interpreter,
    paren: &Token,
    arguments: &Arguments,
) -> Result<Value, RuntimeError> {
    let table = table_argument(arguments, paren)?;
    let keys = table.group_columns();
    // An ungrouped table is one group, even with no rows, so it summarizes to
    // one row.
    let groups = if keys.is_empty() {
        vec![(0..table.len()).collect()]
    } else {
        group_rows(table, keys)
    };
    let groups: Vec<Rc<Table>> = groups
        .iter()
        .map(|rows| Rc::new(table.rows(rows).grouped(keys.to_vec())))
        .collect();

    // The group columns first, one cell per group.
    let mut names: Vec<String> = keys.iter().map(|&k| table.names()[k].clone()).collect();
    let mut columns: Vec<Rc<Vec<Value>>> = keys
        .iter()
        .map(|&k| Rc::new(groups.iter().map(|g| g.columns()[k][0].clone()).collect()))
        .collect();
    // Then each named column, in the order written.
    for (name, arg) in arguments.pairs(1) {
        let Arg::Row(row) = arg else {
            unreachable!("a named row parameter takes row expressions")
        };
        if names.iter().any(|n| n == name.lexeme()) {
            return Err(RuntimeError::new(name, RuntimeErrorKind::ColumnExists));
        }
        let column = groups
            .iter()
            .map(|group| interpreter.eval_group(row, Rc::clone(group)))
            .collect::<Result<Vec<_>, _>>()?;
        names.push(name.lexeme().to_string());
        columns.push(Rc::new(column));
    }
    // `Table::new` rejects a non-scalar result, e.g. `x: [1]`.
    Table::new(names, columns)
        .map(|table| Value::Table(Rc::new(table)))
        .map_err(|e| RuntimeError::new(paren, RuntimeErrorKind::InvalidTable(e)))
}
