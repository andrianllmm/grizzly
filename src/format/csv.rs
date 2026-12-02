//! Comma-separated values. Hand-rolled to keep the crate dependency-free.
//! See README CSV.

use super::{FormatError, Reader, Writer};
use crate::keyword::keyword_type;
use crate::table::Table;
use crate::value::Value;
use std::rc::Rc;

pub struct Csv;

/// A cell as written: `None` when empty and unquoted, which is `null`.
type Cell = Option<String>;

impl Reader for Csv {
    fn read(&self, text: &str) -> Result<Table, FormatError> {
        let mut records = records(text)?.into_iter();
        let (_, header) = records.next().ok_or(FormatError::MissingHeader)?;

        let names = header
            .into_iter()
            .map(|cell| {
                let name = cell.unwrap_or_default();
                if is_identifier(&name) {
                    Ok(name)
                } else {
                    Err(FormatError::InvalidColumnName(name))
                }
            })
            .collect::<Result<Vec<String>, _>>()?;

        let mut cells: Vec<Vec<Cell>> = vec![Vec::new(); names.len()];
        for (line, record) in records {
            if record.len() != names.len() {
                return Err(FormatError::RaggedRow {
                    line,
                    found: record.len(),
                    expected: names.len(),
                });
            }
            for (column, cell) in cells.iter_mut().zip(record) {
                column.push(cell);
            }
        }

        let columns = cells.iter().map(|c| Rc::new(infer(c))).collect();
        Table::new(names, columns).map_err(FormatError::Table)
    }
}

impl Writer for Csv {
    fn write(&self, table: &Table) -> String {
        let mut out = String::new();
        push_line(&mut out, table.names().iter().map(|n| escape(n)));
        for row in 0..table.len() {
            push_line(
                &mut out,
                table.columns().iter().map(|column| match &column[row] {
                    Value::Null => String::new(),
                    Value::Str(s) => escape(s),
                    value => escape(&value.to_string()),
                }),
            );
        }
        out
    }
}

fn push_line(out: &mut String, cells: impl Iterator<Item = String>) {
    out.push_str(&cells.collect::<Vec<_>>().join(","));
    out.push('\n');
}

/// Quotes a cell only when it has to be: it holds `,`, `"`, or a line break,
/// or it's empty, which would otherwise read back as `null`.
fn escape(cell: &str) -> String {
    if cell.is_empty() || cell.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", cell.replace('"', "\"\""))
    } else {
        cell.to_string()
    }
}

/// Splits text into records, each with the line it starts on. A newline
/// inside quotes belongs to the cell, so a record can span lines.
fn records(text: &str) -> Result<Vec<(usize, Vec<Cell>)>, FormatError> {
    let mut records = Vec::new();
    let mut row: Vec<Cell> = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut in_quotes = false;
    let mut line = 1;
    let mut start = 1;

    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if in_quotes {
            match c {
                '"' if chars.peek() == Some(&'"') => {
                    chars.next();
                    cell.push('"');
                }
                '"' => in_quotes = false,
                '\n' => {
                    line += 1;
                    cell.push(c);
                }
                _ => cell.push(c),
            }
            continue;
        }
        match c {
            '"' if cell.is_empty() && !quoted => {
                in_quotes = true;
                quoted = true;
            }
            ',' => row.push(finish(&mut cell, &mut quoted)),
            '\r' if chars.peek() == Some(&'\n') => {}
            '\n' => {
                row.push(finish(&mut cell, &mut quoted));
                records.push((start, std::mem::take(&mut row)));
                line += 1;
                start = line;
            }
            _ => cell.push(c),
        }
    }
    if in_quotes {
        return Err(FormatError::UnclosedQuote { line: start });
    }
    // A last record with no line end; a trailing newline leaves nothing here.
    if !(row.is_empty() && cell.is_empty() && !quoted) {
        row.push(finish(&mut cell, &mut quoted));
        records.push((start, row));
    }
    Ok(records)
}

fn finish(cell: &mut String, quoted: &mut bool) -> Cell {
    let text = std::mem::take(cell);
    let was_quoted = std::mem::take(quoted);
    (was_quoted || !text.is_empty()).then_some(text)
}

/// The name rule of the scanner: a letter or `_`, then letters, digits, or
/// `_`, and not a keyword.
fn is_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c == '_' || c.is_ascii_alphabetic())
        && chars.all(|c| c == '_' || c.is_ascii_alphanumeric())
        && keyword_type(name).is_none()
}

/// A column's cells as values, typed by the narrowest type that fits every
/// cell that isn't `null`: `Int`, else `Float`, else `Bool`, else `Str`.
fn infer(cells: &[Cell]) -> Vec<Value> {
    let texts = || cells.iter().flatten().map(String::as_str);
    let convert: fn(&str) -> Value = if texts().all(|t| t.parse::<i64>().is_ok() && plain(t)) {
        |t| Value::Int(t.parse().unwrap())
    } else if texts().all(is_float) {
        |t| Value::Float(t.parse().unwrap())
    } else if texts().all(|t| t == "true" || t == "false") {
        |t| Value::Bool(t == "true")
    } else {
        |t| Value::Str(t.to_string())
    };
    cells
        .iter()
        .map(|cell| cell.as_deref().map_or(Value::Null, convert))
        .collect()
}

/// Digits with an optional leading `-`: no `+`, which `parse` would accept.
fn plain(text: &str) -> bool {
    let digits = text.strip_prefix('-').unwrap_or(text);
    !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
}

/// `-`, digits, then optionally `.` and digits.
fn is_float(text: &str) -> bool {
    let number = text.strip_prefix('-').unwrap_or(text);
    let (whole, fraction) = number.split_once('.').unwrap_or((number, "0"));
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    digits(whole) && digits(fraction) && text.parse::<f64>().is_ok()
}
