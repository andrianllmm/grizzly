//! The one interface every callable value implements, so a call
//! expression never needs to know which kind it's holding.

use crate::evaluator::{Interpreter, RuntimeError};
use crate::params::Arguments;
use crate::token::Token;
use crate::value::Value;

/// Something a call expression can invoke: a native like `print`, or a `Function`.
pub trait Callable {
    /// Runs the callable. The caller has already matched `arguments` to its
    /// parameters and checked them.
    /// `paren` is the call site, for errors raised inside the call.
    fn call(
        &self,
        interpreter: &mut Interpreter,
        paren: &Token,
        arguments: Arguments,
    ) -> Result<Value, RuntimeError>;
}
