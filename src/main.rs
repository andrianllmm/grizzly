//! Interpreter for Grizzly, a small language for transforming tabular data.
//!
//! Runs a file, or starts a REPL when no file is given. `--tokenize`,
//! `--parse`, and `--eval` stop after that stage and print its output.
//! `--cells` runs whole cells for the Jupyter kernel (see `cells`).

use crate::evaluator::Interpreter;
use crate::pipeline::Failure;
use crate::stage::Stage;
use std::process::exit;

mod aggregate;
mod ast;
mod ast_printer;
mod callable;
mod cells;
mod environment;
mod evaluator;
mod format;
mod function;
mod keyword;
mod native;
mod params;
mod parser;
mod pipeline;
mod repl;
mod scanner;
mod stage;
mod table;
mod token;
mod value;

// Exit codes follow BSD `sysexits.h`.
const EX_USAGE: i32 = 64;
const EX_DATAERR: i32 = 65;
const EX_NOINPUT: i32 = 66;
const EX_SOFTWARE: i32 = 70;

/// Stack size for the interpreter thread, enough for `MAX_CALL_DEPTH` nested calls.
const STACK_SIZE: usize = 512 * 1024 * 1024;

fn main() {
    // Deep recursion needs more than the main thread's default stack.
    std::thread::Builder::new()
        .stack_size(STACK_SIZE)
        .spawn(run)
        .unwrap()
        .join()
        .unwrap();
}

fn run() {
    let args: Vec<String> = std::env::args().collect();

    let flag = args.get(1).map(String::as_str);

    match flag {
        Some("--tokenize") => match args.get(2) {
            Some(path) => run_file(path, Some(Stage::Tokenize)),
            None => repl::run(Some(Stage::Tokenize)),
        },
        Some("--parse") => match args.get(2) {
            Some(path) => run_file(path, Some(Stage::Parse)),
            None => repl::run(Some(Stage::Parse)),
        },
        Some("--eval") => match args.get(2) {
            Some(path) => run_file(path, Some(Stage::Eval)),
            None => repl::run(Some(Stage::Eval)),
        },
        Some("--cells") => cells::run(),
        Some(path) if !path.starts_with("--") => run_file(path, None),
        // Until statements exist (Lab 4), the REPL prints each expression's value.
        None => repl::run(Some(Stage::Eval)),
        _ => {
            eprintln!("Unknown usage");
            exit(EX_USAGE);
        }
    }
}

/// Runs a file, stopping after `stage`, or executing it with no `stage`.
fn run_file(path: &str, stage: Option<Stage>) {
    let source = match std::fs::read_to_string(path) {
        Ok(contents) => contents,
        Err(e) => {
            eprintln!("Error reading file '{}': {}", path, e);
            exit(EX_NOINPUT);
        }
    };

    // Relative paths in the script resolve against its own folder.
    let mut interpreter = Interpreter::new();
    if let Some(dir) = std::path::Path::new(path).parent() {
        interpreter.set_base_dir(dir.to_path_buf());
    }

    match pipeline::run(&mut interpreter, &source, stage) {
        Ok(()) => exit(0),
        Err(Failure::Static) => exit(EX_DATAERR),
        Err(Failure::Runtime) => exit(EX_SOFTWARE),
    }
}
