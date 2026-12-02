//! Natives that take a plain value: `print`, `to_string`, `length`, `to_int`,
//! `to_float`, `append`, and `fill_null`.

use super::{Native, wrong_type};
use crate::evaluator::{Interpreter, RuntimeError, RuntimeErrorKind};
use crate::params::{Arguments, Param};
use crate::token::Token;
use crate::value::Value;
use std::rc::Rc;

const VALUE: &[Param] = &[Param::value("value")];

/// `print(value)`: writes the value and a newline to the interpreter's output.
pub const PRINT: Native = Native::new("print", VALUE, print);

fn print(
    interpreter: &mut Interpreter,
    _: &Token,
    arguments: &Arguments,
) -> Result<Value, RuntimeError> {
    interpreter.print(arguments.value(0));
    Ok(Value::Null)
}

/// `to_string(value)`: the value as text, as `print` would write it.
pub const TO_STRING: Native = Native::new("to_string", VALUE, to_string);

fn to_string(_: &mut Interpreter, _: &Token, arguments: &Arguments) -> Result<Value, RuntimeError> {
    Ok(Value::Str(arguments.value(0).to_string()))
}

/// `length(s)`: the number of characters in a string, or elements in a list.
pub const LENGTH: Native = Native::new("length", VALUE, length);

fn length(
    _: &mut Interpreter,
    paren: &Token,
    arguments: &Arguments,
) -> Result<Value, RuntimeError> {
    match arguments.value(0) {
        // Characters, not bytes, so `length("é")` is 1.
        Value::Str(s) => Ok(Value::Int(s.chars().count() as i64)),
        Value::List(elements) => Ok(Value::Int(elements.len() as i64)),
        Value::Table(table) => Ok(Value::Int(table.len() as i64)),
        _ => Err(RuntimeError::new(
            paren,
            wrong_type("a string, list, or table"),
        )),
    }
}

/// `to_int(s)`: parses a string as an `Int`.
pub const TO_INT: Native = Native::new("to_int", VALUE, to_int);

fn to_int(
    _: &mut Interpreter,
    paren: &Token,
    arguments: &Arguments,
) -> Result<Value, RuntimeError> {
    let s = string_argument(arguments, paren)?;
    s.parse()
        .map(Value::Int)
        .map_err(|_| conversion_failed(paren, s, "Int"))
}

/// `to_float(s)`: parses a string as a `Float`.
pub const TO_FLOAT: Native = Native::new("to_float", VALUE, to_float);

fn to_float(
    _: &mut Interpreter,
    paren: &Token,
    arguments: &Arguments,
) -> Result<Value, RuntimeError> {
    let s = string_argument(arguments, paren)?;
    s.parse()
        .map(Value::Float)
        .map_err(|_| conversion_failed(paren, s, "Float"))
}

/// `append(list, value)`: a new list with `value` added at the end.
pub const APPEND: Native = Native::new(
    "append",
    &[Param::value("list"), Param::value("value")],
    append,
);

fn append(
    _: &mut Interpreter,
    paren: &Token,
    arguments: &Arguments,
) -> Result<Value, RuntimeError> {
    let Value::List(elements) = arguments.value(0) else {
        return Err(RuntimeError::new(paren, wrong_type("a list")));
    };
    // A copy, so the original list is left unchanged.
    let mut elements = elements.as_ref().clone();
    elements.push(arguments.value(1).clone());
    Ok(Value::List(Rc::new(elements)))
}

/// `fill_null(x, default)`: `default` when `x` is `null`, else `x`.
pub const FILL_NULL: Native = Native::new(
    "fill_null",
    &[Param::value("x"), Param::value("default")],
    fill_null,
);

// Takes any value, not just a cell, so it also works outside row context,
// e.g. on a variable.
fn fill_null(_: &mut Interpreter, _: &Token, arguments: &Arguments) -> Result<Value, RuntimeError> {
    match arguments.value(0) {
        Value::Null => Ok(arguments.value(1).clone()),
        value => Ok(value.clone()),
    }
}

/// The text of the first argument, or an error for any other type.
fn string_argument<'a>(arguments: &'a Arguments, paren: &Token) -> Result<&'a str, RuntimeError> {
    match arguments.value(0) {
        Value::Str(s) => Ok(s),
        _ => Err(RuntimeError::new(paren, wrong_type("a string"))),
    }
}

fn conversion_failed(paren: &Token, text: &str, target: &'static str) -> RuntimeError {
    RuntimeError::new(
        paren,
        RuntimeErrorKind::ConversionFailed {
            text: text.to_string(),
            target,
        },
    )
}
