//! Interpreter for Grizzly, a small language for transforming tabular data.
//!
//! Runs a file, or starts a REPL when no file is given. `--tokenize`,
//! `--parse`, and `--eval` stop after that stage and print its output.
//! `--cells` runs whole cells for the Jupyter kernel (see `cells`), and
//! `--install-kernel` sets that kernel up (see `kernel`).

use crate::evaluator::Interpreter;
use crate::pipeline::Failure;
use crate::stage::Stage;
use clap::{ArgGroup, Parser};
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
mod kernel;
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

/// Runs a Grizzly file, or starts a REPL when no file is given.
#[derive(Parser)]
#[command(version)]
#[command(group = ArgGroup::new("mode").args(["tokenize", "parse", "eval", "cells", "install_kernel"]))]
struct Cli {
    /// Stop after scanning and print the tokens
    #[arg(long)]
    tokenize: bool,

    /// Stop after parsing and print the syntax tree
    #[arg(long)]
    parse: bool,

    /// Print the value of each expression
    #[arg(long)]
    eval: bool,

    /// Run cells from stdin for the Jupyter kernel
    #[arg(long, conflicts_with = "file")]
    cells: bool,

    /// Set up the Jupyter kernel (needs Python with Jupyter)
    #[arg(long, conflicts_with = "file")]
    install_kernel: bool,

    /// Source file to run
    file: Option<String>,
}

impl Cli {
    fn stage(&self) -> Option<Stage> {
        if self.tokenize {
            Some(Stage::Tokenize)
        } else if self.parse {
            Some(Stage::Parse)
        } else if self.eval {
            Some(Stage::Eval)
        } else {
            None
        }
    }
}

fn run() {
    // Clap exits with 2 on bad usage; keep `sysexits.h` instead.
    let cli = Cli::try_parse().unwrap_or_else(|e| {
        let _ = e.print();
        exit(if e.use_stderr() { EX_USAGE } else { 0 })
    });

    if cli.cells {
        return cells::run();
    }
    if cli.install_kernel {
        return kernel::install();
    }

    match (&cli.file, cli.stage()) {
        (Some(path), stage) => run_file(path, stage),
        // Until statements exist (Lab 4), the REPL prints each expression's value.
        (None, stage) => repl::run(stage.or(Some(Stage::Eval))),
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
