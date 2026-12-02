//! File formats for tables.
//!
//! A format is text in and out of a [`Table`]. Each implements [`Reader`],
//! [`Writer`], or both, so a new format is one module here plus the natives
//! that name it; nothing else changes. File access stays with the natives.

mod csv;
mod json;

pub use csv::Csv;
pub use json::Json;

use crate::table::{Table, TableError};
use std::fmt::{self, Display, Formatter};

/// A format a table can be read from.
pub trait Reader {
    fn read(&self, text: &str) -> Result<Table, FormatError>;
}

/// A format a table can be written to.
pub trait Writer {
    fn write(&self, table: &Table) -> String;
}

/// Why text isn't a table.
#[derive(Debug, PartialEq)]
pub enum FormatError {
    /// No header line.
    MissingHeader,
    /// A header name that isn't an identifier.
    InvalidColumnName(String),
    /// A row with a different number of cells than the header.
    RaggedRow {
        line: usize,
        found: usize,
        expected: usize,
    },
    /// A quoted cell that never closes, starting on `line`.
    UnclosedQuote { line: usize },
    /// The header and rows don't make a table, e.g. a repeated name.
    Table(TableError),
}

impl Display for FormatError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            FormatError::MissingHeader => write!(f, "Missing header"),
            FormatError::InvalidColumnName(name) => write!(f, "Invalid column name '{}'", name),
            FormatError::RaggedRow {
                line,
                found,
                expected,
            } => write!(
                f,
                "Line {} has {} cells but header has {}",
                line, found, expected
            ),
            FormatError::UnclosedQuote { line } => {
                write!(f, "Unclosed quote starting on line {}", line)
            }
            FormatError::Table(error) => error.fmt(f),
        }
    }
}
