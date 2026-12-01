//! Functions built into the interpreter rather than written in Grizzly.

use crate::aggregate::Aggregate;
use crate::callable::Callable;
use crate::evaluator::{
    Interpreter, RuntimeError, RuntimeErrorKind, column_index, is_equal, is_truthy, ordering,
};
use crate::params::{Arg, Arguments, Param};
use crate::table::{Table, TableError};
use crate::token::Token;
use crate::value::Value;
use std::cmp::Ordering;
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
    /// `add_col(t, name: expr, ...)`: new columns at the end of `t`.
    AddCol,
    /// `update_col(t, name: expr, ...)`: replaces columns of `t` in place.
    UpdateCol,
    /// `fill_null(x, default)`: `default` when `x` is `null`, else `x`.
    FillNull,
    /// `sort(t, col, asc | desc)`: the rows of `t`, stably ordered by `col`.
    Sort,
    /// `head(t, n)`: the first `n` rows of `t`.
    Head,
    /// `tail(t, n)`: the last `n` rows of `t`.
    Tail,
    /// `slice(t, from, to)`: rows `from` up to but not including `to`.
    Slice,
    /// `distinct(t, col...)`: the first row of each combination of `col`s.
    Distinct,
    /// `group_by(t, col...)`: `t` with those columns marked for `summarize`.
    GroupBy,
    /// `sum(values)`: the total of the numbers.
    Sum,
    /// `mean(values)`: the average of the numbers, as a `Float`.
    Mean,
    /// `median(values)`: the middle number.
    Median,
    /// `min(values)`: the smallest value, by the comparison rules.
    Min,
    /// `max(values)`: the largest value, by the comparison rules.
    Max,
    /// `count(values)`: how many values there are.
    Count,
    /// `summarize(t, name: agg, ...)`: one row per group of `t`.
    Summarize,
}

impl Native {
    /// Every built-in, so each can be bound in the global environment.
    pub const ALL: [Native; 25] = [
        Native::Print,
        Native::ToString,
        Native::Length,
        Native::ToInt,
        Native::ToFloat,
        Native::Append,
        Native::Filter,
        Native::Select,
        Native::Drop,
        Native::AddCol,
        Native::UpdateCol,
        Native::FillNull,
        Native::Sort,
        Native::Head,
        Native::Tail,
        Native::Slice,
        Native::Distinct,
        Native::GroupBy,
        Native::Sum,
        Native::Mean,
        Native::Median,
        Native::Min,
        Native::Max,
        Native::Count,
        Native::Summarize,
    ];

    /// An aggregate's parameters inside a `summarize` argument, where it runs
    /// its argument once per row of the group instead of taking a list.
    pub const GROUP_AGGREGATE_PARAMS: &'static [Param] = &[Param::row("values")];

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
            Native::AddCol => "add_col",
            Native::UpdateCol => "update_col",
            Native::FillNull => "fill_null",
            Native::Sort => "sort",
            Native::Head => "head",
            Native::Tail => "tail",
            Native::Slice => "slice",
            Native::Distinct => "distinct",
            Native::GroupBy => "group_by",
            Native::Sum => "sum",
            Native::Mean => "mean",
            Native::Median => "median",
            Native::Min => "min",
            Native::Max => "max",
            Native::Count => "count",
            Native::Summarize => "summarize",
        }
    }

    /// The aggregate this native applies, or `None` if it isn't one.
    pub fn aggregate(&self) -> Option<Aggregate> {
        match self {
            Native::Sum => Some(Aggregate::Sum),
            Native::Mean => Some(Aggregate::Mean),
            Native::Median => Some(Aggregate::Median),
            Native::Min => Some(Aggregate::Min),
            Native::Max => Some(Aggregate::Max),
            Native::Count => Some(Aggregate::Count),
            _ => None,
        }
    }

    /// How each parameter takes its argument. The call path matches and
    /// checks arguments against these before `call` runs.
    pub fn params(&self) -> &'static [Param] {
        const VALUE: &[Param] = &[Param::value("value")];
        const APPEND: &[Param] = &[Param::value("list"), Param::value("value")];
        const FILTER: &[Param] = &[Param::value("t"), Param::row("condition")];
        const COLUMNS: &[Param] = &[Param::value("t"), Param::columns("cols")];
        const NAMED_ROWS: &[Param] = &[Param::value("t"), Param::named_rows("cols")];
        const FILL_NULL: &[Param] = &[Param::value("x"), Param::value("default")];
        const SORT: &[Param] = &[
            Param::value("t"),
            Param::column("col"),
            Param::option("direction", &["asc", "desc"]),
        ];
        const COUNT: &[Param] = &[Param::value("t"), Param::value("n")];
        const SLICE: &[Param] = &[Param::value("t"), Param::value("from"), Param::value("to")];
        const DISTINCT: &[Param] = &[Param::value("t"), Param::any_columns("cols")];
        match self {
            Native::Sort => SORT,
            Native::Distinct => DISTINCT,
            Native::Head | Native::Tail => COUNT,
            Native::Slice => SLICE,
            Native::Append => APPEND,
            Native::AddCol | Native::UpdateCol | Native::Summarize => NAMED_ROWS,
            Native::FillNull => FILL_NULL,
            Native::Filter => FILTER,
            Native::Select | Native::Drop | Native::GroupBy => COLUMNS,
            Native::Print
            | Native::ToString
            | Native::Length
            | Native::ToInt
            | Native::ToFloat
            | Native::Sum
            | Native::Mean
            | Native::Median
            | Native::Min
            | Native::Max
            | Native::Count => VALUE,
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
        // Before `argument`, since in a group an aggregate's argument is a
        // row expression, not a value.
        if let Some(aggregate) = self.aggregate() {
            let values = match arguments.one(0) {
                Some(Arg::Row(row)) => interpreter.eval_aggregate(row)?,
                Some(Arg::Value(Value::List(values))) => values.to_vec(),
                _ => return Err(error(wrong_type("a list"))),
            };
            return aggregate.apply(&values).map_err(error);
        }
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
            Native::AddCol | Native::UpdateCol => {
                let Value::Table(table) = argument else {
                    return Err(error(wrong_type("a table")));
                };
                // In the order written, so each expression sees the columns
                // made before it.
                let mut table = Rc::clone(table);
                for (name, arg) in arguments.pairs(1) {
                    let Arg::Row(row) = arg else {
                        unreachable!("a named row parameter takes row expressions")
                    };
                    // Where the column goes: `None` appends it, `Some` replaces
                    // that one. Checked before any row runs, so a bad name
                    // never evaluates the expression.
                    let index = match (self, table.index_of(name.lexeme())) {
                        (Native::AddCol, Some(_)) => {
                            return Err(RuntimeError::new(name, RuntimeErrorKind::ColumnExists));
                        }
                        (Native::AddCol, None) => None,
                        _ => Some(column_index(&table, name)?),
                    };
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
                    table =
                        Rc::new(Table::new(names, columns).map_err(|e| {
                            RuntimeError::new(name, RuntimeErrorKind::InvalidTable(e))
                        })?);
                }
                Ok(Value::Table(table))
            }
            // Takes any value, not just a cell, so it also works outside
            // row context, e.g. on a variable.
            Native::FillNull => match argument {
                Value::Null => Ok(arguments.value(1).clone()),
                value => Ok(value.clone()),
            },
            Native::Sort => {
                let Value::Table(table) = argument else {
                    return Err(error(wrong_type("a table")));
                };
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
            Native::Head | Native::Tail | Native::Slice => {
                let Value::Table(table) = argument else {
                    return Err(error(wrong_type("a table")));
                };
                // Each bound clamped to the row count, so any count past the
                // end means all rows.
                let len = table.len();
                let bound = |index| row_bound(arguments.value(index), len).map_err(error);
                let (from, to) = match self {
                    Native::Head => (0, bound(1)?),
                    Native::Tail => (len - bound(1)?, len),
                    _ => {
                        let (from, to) = (bound(1)?, bound(2)?);
                        // `from` past `to` is an empty range, not an error.
                        (from.min(to), to)
                    }
                };
                let rows: Vec<usize> = (from..to).collect();
                Ok(Value::Table(Rc::new(table.rows(&rows))))
            }
            Native::Distinct => {
                let Value::Table(table) = argument else {
                    return Err(error(wrong_type("a table")));
                };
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
            Native::GroupBy => {
                let Value::Table(table) = argument else {
                    return Err(error(wrong_type("a table")));
                };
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
            Native::Sum
            | Native::Mean
            | Native::Median
            | Native::Min
            | Native::Max
            | Native::Count => unreachable!("aggregates return above"),
            Native::Summarize => {
                let Value::Table(table) = argument else {
                    return Err(error(wrong_type("a table")));
                };
                let keys = table.group_columns();
                // An ungrouped table is one group, even with no rows, so it
                // summarizes to one row.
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
                let mut names: Vec<String> =
                    keys.iter().map(|&k| table.names()[k].clone()).collect();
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
                    .map_err(|e| error(RuntimeErrorKind::InvalidTable(e)))
            }
        }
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

/// A row count or index argument, clamped to `len`.
fn row_bound(value: &Value, len: usize) -> Result<usize, RuntimeErrorKind> {
    match *value {
        Value::Int(n) if n < 0 => Err(RuntimeErrorKind::NegativeArgument),
        // Too big for `usize` is past the end anyway.
        Value::Int(n) => Ok(usize::try_from(n).map_or(len, |n| n.min(len))),
        _ => Err(wrong_type("an integer")),
    }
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
