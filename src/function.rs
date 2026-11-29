//! Functions written in Grizzly, as opposed to natives.

use crate::ast::{Lambda, LambdaBody};
use crate::callable::Callable;
use crate::environment::Environment;
use crate::evaluator::{Interpreter, RuntimeError};
use crate::params::Arguments;
use crate::token::Token;
use crate::value::Value;
use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

/// A lambda turned into a value: its syntax, plus the environment it was
/// created in, which its calls will see.
pub struct Function {
    /// Shared with the syntax tree, so creating a function copies nothing.
    pub lambda: Rc<Lambda>,
    /// Kept alive by the function, so it can outlive the call that made it.
    pub closure: Rc<RefCell<Environment>>,
}

impl Callable for Function {
    /// Runs the body in a fresh environment whose parent is the captured one,
    /// not the caller's, so names in the body mean what they meant where the
    /// lambda was written.
    fn call(
        &self,
        interpreter: &mut Interpreter,
        _paren: &Token,
        arguments: Arguments,
    ) -> Result<Value, RuntimeError> {
        // Fresh per call, so locals never carry over between calls and
        // recursive calls each get their own parameters.
        let environment = Rc::new(RefCell::new(Environment::with_enclosing(Rc::clone(
            &self.closure,
        ))));
        for (param, argument) in self.lambda.params.iter().zip(arguments.into_values()) {
            let value = match (argument, &param.default) {
                (Some(value), _) => value,
                // Evaluated now, in the call's environment, so it sees the
                // parameters before it and is fresh for every call.
                (None, Some(default)) => interpreter
                    .with_environment(Rc::clone(&environment), |interpreter| {
                        interpreter.evaluate(default)
                    })?,
                (None, None) => unreachable!("the call path fills required parameters"),
            };
            environment.borrow_mut().define(param.name.lexeme(), value);
        }

        match &self.lambda.body {
            LambdaBody::Expression(expr) => {
                interpreter.with_environment(environment, |interpreter| interpreter.evaluate(expr))
            }
            // Without `return`, a block body produces `null`.
            LambdaBody::Block(statements) => interpreter
                .execute_block_in(statements, environment)
                .map(|()| Value::Null),
        }
    }
}

/// Functions are equal only to themselves, like references in most languages.
impl PartialEq for Function {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

/// Written by hand: a derived `Debug` would print the closure, which can
/// contain the function itself and recurse forever.
impl fmt::Debug for Function {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "<fn>")
    }
}
