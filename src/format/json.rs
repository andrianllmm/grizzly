//! JSON, write-only: an array with one object per row.

use super::Writer;
use crate::table::Table;
use crate::value::Value;

pub struct Json;

impl Writer for Json {
    fn write(&self, table: &Table) -> String {
        if table.is_empty() {
            return "[]\n".to_string();
        }
        let rows: Vec<String> = (0..table.len())
            .map(|row| {
                let fields: Vec<String> = table
                    .names()
                    .iter()
                    .zip(table.columns())
                    .map(|(name, column)| format!("{}: {}", string(name), scalar(&column[row])))
                    .collect();
                format!("  {{{}}}", fields.join(", "))
            })
            .collect();
        format!("[\n{}\n]\n", rows.join(",\n"))
    }
}

/// A cell as JSON. JSON has no `inf` or `NaN`, so those become `null`.
fn scalar(value: &Value) -> String {
    match value {
        Value::Int(n) => n.to_string(),
        Value::Float(n) if n.is_finite() => format!("{:?}", n),
        Value::Bool(b) => b.to_string(),
        Value::Str(s) => string(s),
        _ => "null".to_string(),
    }
}

fn string(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c < ' ' => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
