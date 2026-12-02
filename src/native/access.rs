//! Natives that take values out of a table: `pull`, `first_row`, and `get`.

use super::{Native, table_argument};
use crate::evaluator::{Interpreter, RuntimeError, RuntimeErrorKind, column_index};
use crate::params::{Arguments, Param};
use crate::token::Token;
use crate::value::Value;
use std::rc::Rc;

const COLUMN: &[Param] = &[Param::value("t"), Param::column("col")];

/// `pull(t, col)`: the column as a list.
pub const PULL: Native = Native::new("pull", COLUMN, pull);

fn pull(_: &mut Interpreter, paren: &Token, arguments: &Arguments) -> Result<Value, RuntimeError> {
    let table = table_argument(arguments, paren)?;
    let index = column_index(table, column(arguments))?;
    // Lists and columns are both shared and never changed, so no copy.
    Ok(Value::List(Rc::clone(&table.columns()[index])))
}

/// `first_row(t)`: a table of the first row, or of no rows if `t` has none.
pub const FIRST_ROW: Native = Native::new("first_row", &[Param::value("t")], first_row);

fn first_row(
    _: &mut Interpreter,
    paren: &Token,
    arguments: &Arguments,
) -> Result<Value, RuntimeError> {
    let table = table_argument(arguments, paren)?;
    let rows: &[usize] = if table.is_empty() { &[] } else { &[0] };
    Ok(Value::Table(Rc::new(table.rows(rows))))
}

/// `get(t, col)`: the cell of a table with exactly one row.
pub const GET: Native = Native::new("get", COLUMN, get);

fn get(_: &mut Interpreter, paren: &Token, arguments: &Arguments) -> Result<Value, RuntimeError> {
    let table = table_argument(arguments, paren)?;
    let index = column_index(table, column(arguments))?;
    if table.len() != 1 {
        return Err(RuntimeError::new(
            paren,
            RuntimeErrorKind::NotOneRow { found: table.len() },
        ));
    }
    Ok(table.columns()[index][0].clone())
}

/// The column name argument of `pull` and `get`.
fn column(arguments: &Arguments) -> &Token {
    arguments.column(1).expect("`col` is required")
}
