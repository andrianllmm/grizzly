//! The one interface every callable value implements, so a call
//! expression never needs to know which kind it's holding.

use crate::evaluator::{Interpreter, RuntimeError};
use crate::token::Token;
use crate::value::Value;

/// Something a call expression can invoke: a native like `print`, or a `Function`.
pub trait Callable {
    /// Runs the callable. The caller has already matched and checked
    /// `arguments`: one per parameter, `None` where a lambda's parameter is
    /// left to its default. Natives have no defaults, so theirs are all `Some`.
    /// `paren` is the call site, for errors raised inside the call.
    fn call(
        &self,
        interpreter: &mut Interpreter,
        paren: &Token,
        arguments: Vec<Option<Value>>,
    ) -> Result<Value, RuntimeError>;
}
