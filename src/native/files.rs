//! Natives that move tables in and out of files: `read_csv`, `write_csv`,
//! and `write_json`.
//!
//! Each is a thin binding of a [`format`](crate::format) to a path, so a new
//! format adds a native here and a module there.

use super::{Native, table_argument, wrong_type};
use crate::evaluator::{Interpreter, RuntimeError, RuntimeErrorKind};
use crate::format::{Csv, Json, Reader, Writer};
use crate::params::{Arguments, Param};
use crate::token::Token;
use crate::value::Value;
use std::rc::Rc;

const READ: &[Param] = &[Param::value("path")];
const WRITE: &[Param] = &[Param::value("t"), Param::value("path")];

/// `read_csv(path)`: the file's rows as a table.
pub const READ_CSV: Native = Native::new("read_csv", READ, read_csv);

fn read_csv(
    interpreter: &mut Interpreter,
    paren: &Token,
    arguments: &Arguments,
) -> Result<Value, RuntimeError> {
    read(&Csv, interpreter, paren, arguments)
}

/// `write_csv(t, path)`: the table as CSV, replacing the file.
pub const WRITE_CSV: Native = Native::new("write_csv", WRITE, write_csv);

fn write_csv(
    interpreter: &mut Interpreter,
    paren: &Token,
    arguments: &Arguments,
) -> Result<Value, RuntimeError> {
    write(&Csv, interpreter, paren, arguments)
}

/// `write_json(t, path)`: the table as an array of row objects, replacing
/// the file.
pub const WRITE_JSON: Native = Native::new("write_json", WRITE, write_json);

fn write_json(
    interpreter: &mut Interpreter,
    paren: &Token,
    arguments: &Arguments,
) -> Result<Value, RuntimeError> {
    write(&Json, interpreter, paren, arguments)
}

/// Reads the file at the first argument with `format`.
fn read(
    format: &dyn Reader,
    interpreter: &Interpreter,
    paren: &Token,
    arguments: &Arguments,
) -> Result<Value, RuntimeError> {
    let path = path_argument(arguments, 0, paren)?;
    let text = std::fs::read_to_string(interpreter.resolve_path(path))
        .map_err(|_| RuntimeError::new(paren, RuntimeErrorKind::CantRead(path.to_string())))?;
    let table = format
        .read(&text)
        .map_err(|error| RuntimeError::new(paren, RuntimeErrorKind::InvalidFile(error)))?;
    Ok(Value::Table(Rc::new(table)))
}

/// Writes the first argument, a table, to the file at the second with
/// `format`. Returns `null`.
fn write(
    format: &dyn Writer,
    interpreter: &Interpreter,
    paren: &Token,
    arguments: &Arguments,
) -> Result<Value, RuntimeError> {
    let table = table_argument(arguments, paren)?;
    let path = path_argument(arguments, 1, paren)?;
    std::fs::write(interpreter.resolve_path(path), format.write(table))
        .map_err(|_| RuntimeError::new(paren, RuntimeErrorKind::CantWrite(path.to_string())))?;
    Ok(Value::Null)
}

fn path_argument<'a>(
    arguments: &'a Arguments,
    index: usize,
    paren: &Token,
) -> Result<&'a str, RuntimeError> {
    match arguments.value(index) {
        Value::Str(path) => Ok(path),
        _ => Err(RuntimeError::new(paren, wrong_type("a string"))),
    }
}
