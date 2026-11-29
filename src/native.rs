//! Functions built into the interpreter rather than written in Grizzly.

use crate::callable::Callable;
use crate::evaluator::{Interpreter, RuntimeError, RuntimeErrorKind, column_index, is_truthy};
use crate::params::{Arg, Arguments, Param};
use crate::table::TableError;
use crate::token::Token;
use crate::value::Value;
use std::rc::Rc;

/// A built-in function.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Native {
    /// `print(value)`: writes the value and a newline to the interpreter's output.
    Print,
    /// `to_string(value)`: the value as text, as `print` would write it.
    ToString,
    /// `length(s)`: the number of characters in a string, or elements in a list.
    Length,
    /// `to_int(s)`: parses a string as an `Int`.
    ToInt,
    /// `to_float(s)`: parses a string as a `Float`.
    ToFloat,
    /// `append(list, value)`: a new list with `value` added at the end.
    Append,
    /// `filter(t, expr)`: the rows of `t` where `expr` is truthy.
    Filter,
    /// `select(t, col...)`: those columns of `t`, in the order given.
    Select,
    /// `drop(t, col...)`: every other column of `t`, in table order.
    Drop,
}

impl Native {
    /// Every built-in, so each can be bound in the global environment.
    pub const ALL: [Native; 9] = [
        Native::Print,
        Native::ToString,
        Native::Length,
        Native::ToInt,
        Native::ToFloat,
        Native::Append,
        Native::Filter,
        Native::Select,
        Native::Drop,
    ];

    pub fn name(&self) -> &'static str {
        match self {
            Native::Print => "print",
            Native::ToString => "to_string",
            Native::Length => "length",
            Native::ToInt => "to_int",
            Native::ToFloat => "to_float",
            Native::Append => "append",
            Native::Filter => "filter",
            Native::Select => "select",
            Native::Drop => "drop",
        }
    }

    /// How each parameter takes its argument. The call path matches and
    /// checks arguments against these before `call` runs.
    pub fn params(&self) -> &'static [Param] {
        const VALUE: &[Param] = &[Param::value("value")];
        const APPEND: &[Param] = &[Param::value("list"), Param::value("value")];
        const FILTER: &[Param] = &[Param::value("t"), Param::row("condition")];
        const COLUMNS: &[Param] = &[Param::value("t"), Param::columns("cols")];
        match self {
            Native::Append => APPEND,
            Native::Filter => FILTER,
            Native::Select | Native::Drop => COLUMNS,
            Native::Print | Native::ToString | Native::Length | Native::ToInt | Native::ToFloat => {
                VALUE
            }
        }
    }
}

impl Callable for Native {
    /// Runs host code. Errors point at `paren`, the call site.
    fn call(
        &self,
        interpreter: &mut Interpreter,
        paren: &Token,
        arguments: Arguments,
    ) -> Result<Value, RuntimeError> {
        let error = |kind| RuntimeError::new(paren, kind);
        let argument = arguments.value(0);
        match self {
            Native::Print => {
                interpreter.print(argument);
                Ok(Value::Null)
            }
            Native::ToString => Ok(Value::Str(argument.to_string())),
            Native::Length => match argument {
                // Characters, not bytes, so `length("é")` is 1.
                Value::Str(s) => Ok(Value::Int(s.chars().count() as i64)),
                Value::List(elements) => Ok(Value::Int(elements.len() as i64)),
                Value::Table(table) => Ok(Value::Int(table.len() as i64)),
                _ => Err(error(wrong_type("a string, list, or table"))),
            },
            Native::ToInt => {
                let s = string_argument(argument).map_err(error)?;
                s.parse()
                    .map(Value::Int)
                    .map_err(|_| error(conversion_failed(s, "Int")))
            }
            Native::ToFloat => {
                let s = string_argument(argument).map_err(error)?;
                s.parse()
                    .map(Value::Float)
                    .map_err(|_| error(conversion_failed(s, "Float")))
            }
            Native::Append => {
                let Value::List(elements) = argument else {
                    return Err(error(wrong_type("a list")));
                };
                // A copy, so the original list is left unchanged.
                let mut elements = elements.as_ref().clone();
                elements.push(arguments.value(1).clone());
                Ok(Value::List(Rc::new(elements)))
            }
            Native::Filter => {
                let Value::Table(table) = argument else {
                    return Err(error(wrong_type("a table")));
                };
                // Top to bottom, so the condition sees rows in order; with no
                // rows it never runs.
                let mut kept = Vec::new();
                interpreter.eval_rows(arguments.row(1), table, |row, value| {
                    if is_truthy(&value) {
                        kept.push(row);
                    }
                    Ok(())
                })?;
                Ok(Value::Table(Rc::new(table.rows(&kept))))
            }
            Native::Select => {
                let Value::Table(table) = argument else {
                    return Err(error(wrong_type("a table")));
                };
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
            Native::Drop => {
                let Value::Table(table) = argument else {
                    return Err(error(wrong_type("a table")));
                };
                let mut dropped = Vec::new();
                for name in column_names(arguments.many(1)) {
                    dropped.push(column_index(table, name)?);
                }
                let kept: Vec<usize> = (0..table.names().len())
                    .filter(|i| !dropped.contains(i))
                    .collect();
                Ok(Value::Table(Rc::new(table.pick(&kept))))
            }
        }
    }
}

/// The identifiers of a variadic column parameter's arguments.
fn column_names(args: &[Arg]) -> impl Iterator<Item = &Token> {
    args.iter().map(|arg| match arg {
        Arg::Column(name) => name,
        _ => unreachable!("a column parameter takes column names"),
    })
}

/// The text of a `Str` argument, or an error for any other type.
fn string_argument(value: &Value) -> Result<&str, RuntimeErrorKind> {
    match value {
        Value::Str(s) => Ok(s),
        _ => Err(wrong_type("a string")),
    }
}

fn wrong_type(expected: &'static str) -> RuntimeErrorKind {
    RuntimeErrorKind::WrongArgumentType { expected }
}

fn conversion_failed(text: &str, target: &'static str) -> RuntimeErrorKind {
    RuntimeErrorKind::ConversionFailed {
        text: text.to_string(),
        target,
    }
}
