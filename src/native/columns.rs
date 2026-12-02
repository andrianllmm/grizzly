//! Natives that choose or change a table's columns: `select`, `drop`,
//! `add_col`, `update_col`, and `rename`.

use super::{Native, column_names, table_argument};
use crate::evaluator::{Interpreter, RuntimeError, RuntimeErrorKind, column_index};
use crate::params::{Arg, Arguments, Param};
use crate::table::{Table, TableError};
use crate::token::Token;
use crate::value::Value;
use std::rc::Rc;

const COLUMNS: &[Param] = &[Param::value("t"), Param::columns("cols")];
const PAIRS: &[Param] = &[Param::value("t"), Param::named_columns("cols")];
const NAMED_ROWS: &[Param] = &[Param::value("t"), Param::named_rows("cols")];

/// `select(t, col...)`: those columns of `t`, in the order given.
pub const SELECT: Native = Native::new("select", COLUMNS, select);

fn select(
    _: &mut Interpreter,
    paren: &Token,
    arguments: &Arguments,
) -> Result<Value, RuntimeError> {
    let table = table_argument(arguments, paren)?;
    let mut picked = Vec::new();
    for name in column_names(arguments.many(1)) {
        let index = column_index(table, name)?;
        if picked.contains(&index) {
            return Err(RuntimeError::new(
                name,
                RuntimeErrorKind::InvalidTable(TableError::DuplicateColumn(
                    name.lexeme().to_string(),
                )),
            ));
        }
        picked.push(index);
    }
    Ok(Value::Table(Rc::new(table.pick(&picked))))
}

/// `drop(t, col...)`: every other column of `t`, in table order.
pub const DROP: Native = Native::new("drop", COLUMNS, drop);

fn drop(_: &mut Interpreter, paren: &Token, arguments: &Arguments) -> Result<Value, RuntimeError> {
    let table = table_argument(arguments, paren)?;
    let mut dropped = Vec::new();
    for name in column_names(arguments.many(1)) {
        dropped.push(column_index(table, name)?);
    }
    let kept: Vec<usize> = (0..table.names().len())
        .filter(|i| !dropped.contains(i))
        .collect();
    Ok(Value::Table(Rc::new(table.pick(&kept))))
}

/// `add_col(t, name: expr, ...)`: new columns at the end of `t`.
pub const ADD_COL: Native = Native::new("add_col", NAMED_ROWS, add_col);

fn add_col(
    interpreter: &mut Interpreter,
    paren: &Token,
    arguments: &Arguments,
) -> Result<Value, RuntimeError> {
    set_columns(interpreter, paren, arguments, |table, name| {
        match table.index_of(name.lexeme()) {
            Some(_) => Err(RuntimeError::new(name, RuntimeErrorKind::ColumnExists)),
            None => Ok(None),
        }
    })
}

/// `update_col(t, name: expr, ...)`: replaces columns of `t` in place.
pub const UPDATE_COL: Native = Native::new("update_col", NAMED_ROWS, update_col);

fn update_col(
    interpreter: &mut Interpreter,
    paren: &Token,
    arguments: &Arguments,
) -> Result<Value, RuntimeError> {
    set_columns(interpreter, paren, arguments, |table, name| {
        column_index(table, name).map(Some)
    })
}

/// `rename(t, old: new, ...)`: `t` with those columns renamed, in place.
pub const RENAME: Native = Native::new("rename", PAIRS, rename);

fn rename(
    _: &mut Interpreter,
    paren: &Token,
    arguments: &Arguments,
) -> Result<Value, RuntimeError> {
    let table = table_argument(arguments, paren)?;
    let mut names = table.names().to_vec();
    // In the order written, so a later pair sees the names made before it.
    for (old, arg) in arguments.pairs(1) {
        let Arg::Column(new) = arg else {
            unreachable!("a named column parameter takes column names")
        };
        let index = names
            .iter()
            .position(|name| name == old.lexeme())
            .ok_or_else(|| RuntimeError::new(old, RuntimeErrorKind::UnknownColumn))?;
        if names.iter().any(|name| name == new.lexeme()) {
            return Err(RuntimeError::new(new, RuntimeErrorKind::ColumnExists));
        }
        names[index] = new.lexeme().to_string();
    }
    // Same columns, shared, under the new names.
    let table = Table::new(names, table.columns().to_vec())
        .map_err(|e| RuntimeError::new(paren, RuntimeErrorKind::InvalidTable(e)))?;
    Ok(Value::Table(Rc::new(table)))
}

/// Where a column goes: `None` appends it, `Some` replaces that one.
type Target = fn(&Table, &Token) -> Result<Option<usize>, RuntimeError>;

/// What `add_col` and `update_col` share: runs each `name: expr` over the
/// rows and puts the result where `target` says.
fn set_columns(
    interpreter: &mut Interpreter,
    paren: &Token,
    arguments: &Arguments,
    target: Target,
) -> Result<Value, RuntimeError> {
    // In the order written, so each expression sees the columns made before it.
    let mut table = Rc::clone(table_argument(arguments, paren)?);
    for (name, arg) in arguments.pairs(1) {
        let Arg::Row(row) = arg else {
            unreachable!("a named row parameter takes row expressions")
        };
        // Checked before any row runs, so a bad name never evaluates the
        // expression.
        let index = target(&table, name)?;
        let mut column = Vec::with_capacity(table.len());
        interpreter.eval_rows(row, &table, |_, value| {
            column.push(value);
            Ok(())
        })?;
        // Copies `Rc`s, not cells, so untouched columns are shared.
        let mut names = table.names().to_vec();
        let mut columns = table.columns().to_vec();
        match index {
            Some(index) => columns[index] = Rc::new(column),
            None => {
                names.push(name.lexeme().to_string());
                columns.push(Rc::new(column));
            }
        }
        // `Table::new` rejects a non-scalar cell.
        table = Rc::new(
            Table::new(names, columns)
                .map_err(|e| RuntimeError::new(name, RuntimeErrorKind::InvalidTable(e)))?,
        );
    }
    Ok(Value::Table(table))
}
