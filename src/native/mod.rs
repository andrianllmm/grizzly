//! Functions built into the interpreter rather than written in Grizzly.
//!
//! Each native is one `const` [`Native`] next to the function that runs it,
//! so its parameters and body stay together. [`ALL`] lists them.

mod access;
mod aggregates;
mod columns;
mod files;
mod groups;
mod joins;
mod rows;
mod values;

use crate::callable::Callable;
use crate::evaluator::{Interpreter, RuntimeError, RuntimeErrorKind};
use crate::params::{Arg, Arguments, Param};
use crate::table::Table;
use crate::token::Token;
use crate::value::{Value, is_equal};
use std::rc::Rc;

/// What a native does once its arguments are matched and checked.
type Run = fn(&mut Interpreter, &Token, &Arguments) -> Result<Value, RuntimeError>;

/// A built-in function.
pub struct Native {
    pub name: &'static str,
    /// How each parameter takes its argument. The call path matches and
    /// checks arguments against these before `run` is called.
    pub params: &'static [Param],
    /// The parameters inside a `summarize` argument, for an aggregate, which
    /// there runs its argument once per row of the group instead of taking a
    /// list. `None` for every other native.
    pub group_params: Option<&'static [Param]>,
    /// Runs host code. Errors point at the `Token`, the call site.
    pub run: Run,
}

impl Native {
    /// A native with the same parameters wherever it's called.
    const fn new(name: &'static str, params: &'static [Param], run: Run) -> Native {
        Native {
            name,
            params,
            group_params: None,
            run,
        }
    }
}

impl std::fmt::Debug for Native {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Native({})", self.name)
    }
}

/// Natives are unique by name, so that is how they compare.
impl PartialEq for Native {
    fn eq(&self, other: &Native) -> bool {
        self.name == other.name
    }
}

impl Callable for Native {
    fn call(
        &self,
        interpreter: &mut Interpreter,
        paren: &Token,
        arguments: Arguments,
    ) -> Result<Value, RuntimeError> {
        (self.run)(interpreter, paren, &arguments)
    }
}

/// Every built-in, so each can be bound in the global environment.
pub static ALL: [&Native; 34] = [
    &values::PRINT,
    &values::TO_STRING,
    &values::LENGTH,
    &values::TO_INT,
    &values::TO_FLOAT,
    &values::APPEND,
    &values::FILL_NULL,
    &rows::FILTER,
    &rows::SORT,
    &rows::HEAD,
    &rows::TAIL,
    &rows::SLICE,
    &rows::DISTINCT,
    &columns::SELECT,
    &columns::DROP,
    &columns::ADD_COL,
    &columns::UPDATE_COL,
    &columns::RENAME,
    &access::PULL,
    &access::FIRST_ROW,
    &access::GET,
    &files::READ_CSV,
    &files::WRITE_CSV,
    &files::WRITE_JSON,
    &groups::GROUP_BY,
    &groups::SUMMARIZE,
    &joins::JOIN,
    &joins::CONCAT,
    &aggregates::SUM,
    &aggregates::MEAN,
    &aggregates::MEDIAN,
    &aggregates::MIN,
    &aggregates::MAX,
    &aggregates::COUNT,
];

/// The table passed as the first argument, or `Argument must be a table`.
fn table_argument<'a>(
    arguments: &'a Arguments,
    paren: &Token,
) -> Result<&'a Rc<Table>, RuntimeError> {
    match arguments.value(0) {
        Value::Table(table) => Ok(table),
        _ => Err(RuntimeError::new(paren, wrong_type("a table"))),
    }
}

/// The rows of `table` grouped by their cells in the `keys` columns, groups
/// in order of their first row and rows in table order.
///
/// By the equality rules, so `1` and `1.0` share a group, as do `null`s.
/// Values don't hash, so each row is checked against each group so far:
/// quadratic, fine at this scale.
fn group_rows(table: &Table, keys: &[usize]) -> Vec<Vec<usize>> {
    let columns = table.columns();
    let same = |a: usize, b: usize| {
        keys.iter()
            .all(|&k| is_equal(&columns[k][a], &columns[k][b]))
    };
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for row in 0..table.len() {
        match groups.iter_mut().find(|group| same(group[0], row)) {
            Some(group) => group.push(row),
            None => groups.push(vec![row]),
        }
    }
    groups
}

/// The identifiers of a variadic column parameter's arguments.
fn column_names(args: &[Arg]) -> impl Iterator<Item = &Token> {
    args.iter().map(|arg| match arg {
        Arg::Column(name) => name,
        _ => unreachable!("a column parameter takes column names"),
    })
}

fn wrong_type(expected: &'static str) -> RuntimeErrorKind {
    RuntimeErrorKind::WrongArgumentType { expected }
}
