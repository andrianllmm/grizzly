//! Interactive prompt.

use crate::evaluator::Interpreter;
use crate::pipeline;
use crate::scanner::Scanner;
use crate::stage::Stage;
use crate::token::TokenType;
use rustyline::DefaultEditor;
use rustyline::error::ReadlineError;

/// Shown when the REPL waits for a new entry.
const PROMPT: &str = "> ";
/// Shown while the entry so far has an unclosed bracket.
const CONTINUATION_PROMPT: &str = "... ";

/// Runs input entry by entry until EOF.
/// An entry spans lines while a bracket is unclosed.
///
/// Errors are printed and the session keeps going.
pub fn run(stage: Option<Stage>) {
    // One interpreter for the whole session, so state survives across entries.
    let mut interpreter = Interpreter::new();
    // Line editing and in-memory history (arrow keys, Ctrl-R).
    let mut editor = match DefaultEditor::new() {
        Ok(editor) => editor,
        Err(e) => {
            eprintln!("Error starting the REPL: {}", e);
            return;
        }
    };

    while let Some(entry) = read_entry(&mut editor) {
        // Recall the whole entry, not each of its lines.
        let _ = editor.add_history_entry(entry.trim_end());
        let _ = pipeline::run(&mut interpreter, &entry, stage);
    }
}

/// Reads lines until they form a complete entry.
///
/// An empty line or EOF ends an incomplete entry early, so running it
/// reports the syntax error. Ctrl-C drops the entry and starts a new one.
/// Returns `None` on EOF at a fresh prompt.
fn read_entry(editor: &mut DefaultEditor) -> Option<String> {
    let mut entry = String::new();

    loop {
        let prompt = if entry.is_empty() {
            PROMPT
        } else {
            CONTINUATION_PROMPT
        };

        let line = match editor.readline(prompt) {
            Ok(line) => line,
            Err(ReadlineError::Interrupted) => {
                entry.clear();
                continue;
            }
            // Ctrl-D: quit at a fresh prompt, else run what was typed.
            Err(ReadlineError::Eof) if entry.is_empty() => return None,
            Err(ReadlineError::Eof) => return Some(entry),
            Err(e) => {
                eprintln!("Error reading input: {}", e);
                return None;
            }
        };

        // A blank line gives up on an incomplete entry.
        let gave_up = line.trim().is_empty();
        entry.push_str(&line);
        entry.push('\n');
        if gave_up || is_complete(&entry) {
            return Some(entry);
        }
    }
}

/// Whether `source` has no unclosed `(`, `[`, or `{`.
///
/// Brackets inside strings and comments don't count, since the scanner skips them.
/// Source the scanner rejects counts as complete, so its error is reported right away.
/// That includes an open string, since strings can't span lines.
fn is_complete(source: &str) -> bool {
    let Ok(tokens) = Scanner::new(source).scan_tokens() else {
        return true;
    };
    let depth: i32 = tokens
        .iter()
        .map(|token| match token.token_type() {
            TokenType::LParen | TokenType::LBracket | TokenType::LBrace => 1,
            TokenType::RParen | TokenType::RBracket | TokenType::RBrace => -1,
            _ => 0,
        })
        .sum();
    // A stray closer leaves the depth below zero; the parser reports it.
    depth <= 0
}
