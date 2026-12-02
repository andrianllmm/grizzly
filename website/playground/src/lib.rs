//! The Grizzly interpreter compiled to WebAssembly for the website playground.
//!
//! Reuses the main crate's sources unchanged. The page writes source into memory
//! from `alloc`, calls `run`, then reads the result from `result_ptr`/`result_len`.

#![allow(dead_code)]

#[path = "../../../src/aggregate.rs"]
mod aggregate;
#[path = "../../../src/ast.rs"]
mod ast;
#[path = "../../../src/ast_printer.rs"]
mod ast_printer;
#[path = "../../../src/callable.rs"]
mod callable;
#[path = "../../../src/environment.rs"]
mod environment;
#[path = "../../../src/evaluator.rs"]
mod evaluator;
#[path = "../../../src/format/mod.rs"]
mod format;
#[path = "../../../src/function.rs"]
mod function;
#[path = "../../../src/keyword.rs"]
mod keyword;
#[path = "../../../src/native/mod.rs"]
mod native;
#[path = "../../../src/params.rs"]
mod params;
#[path = "../../../src/parser.rs"]
mod parser;
#[path = "../../../src/pipeline.rs"]
mod pipeline;
#[path = "../../../src/scanner.rs"]
mod scanner;
#[path = "../../../src/stage.rs"]
mod stage;
#[path = "../../../src/table.rs"]
mod table;
#[path = "../../../src/token.rs"]
mod token;
#[path = "../../../src/value.rs"]
mod value;

use evaluator::Interpreter;
use stage::Stage;
use std::cell::RefCell;
use std::io::{self, Write};
use std::rc::Rc;

thread_local! {
    static RESULT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

#[derive(Clone, Default)]
struct Buffer(Rc<RefCell<Vec<u8>>>);

impl Write for Buffer {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Reserves `len` bytes for the page to write source into.
#[unsafe(no_mangle)]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    let mut bytes = Vec::<u8>::with_capacity(len);
    let ptr = bytes.as_mut_ptr();
    std::mem::forget(bytes);
    ptr
}

/// Frees memory from `alloc`.
///
/// # Safety
/// `ptr` and `len` must come from one `alloc` call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dealloc(ptr: *mut u8, len: usize) {
    drop(unsafe { Vec::from_raw_parts(ptr, 0, len) });
}

/// Runs source in a fresh interpreter. `mode`: 0 runs, 1 tokenizes, 2 parses, 3 echoes values.
///
/// The result is a status byte (0 ok, 1 static error, 2 runtime error),
/// then the output, `\0`, then the errors.
///
/// # Safety
/// `ptr` must point to `len` bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn run(ptr: *const u8, len: usize, mode: u32) {
    let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
    let source = String::from_utf8_lossy(bytes);
    let stage = match mode {
        1 => Some(Stage::Tokenize),
        2 => Some(Stage::Parse),
        3 => Some(Stage::Eval),
        _ => None,
    };

    let (out, err) = (Buffer::default(), Buffer::default());
    let mut interpreter = Interpreter::with_output(Box::new(out.clone()), Box::new(err.clone()));
    let status = match pipeline::run(&mut interpreter, &source, stage) {
        Ok(()) => 0,
        Err(pipeline::Failure::Static) => 1,
        Err(pipeline::Failure::Runtime) => 2,
    };
    drop(interpreter);

    RESULT.with(|result| {
        let mut result = result.borrow_mut();
        result.clear();
        result.push(status);
        result.extend_from_slice(&out.0.borrow());
        result.push(0);
        result.extend_from_slice(&err.0.borrow());
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn result_ptr() -> *const u8 {
    RESULT.with(|result| result.borrow().as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn result_len() -> usize {
    RESULT.with(|result| result.borrow().len())
}
