//! Tree-walking evaluator that turns expressions into values.

use crate::ast::{Argument, Expr, Parameter, Stmt};
use crate::callable::Callable;
use crate::environment::Environment;
use crate::function::Function;
use crate::native::Native;
use crate::params::{Arg, Arguments, Kind, Param, RowExpr, Shape, Slot};
use crate::table::{Table, TableError};
use crate::token::{Token, TokenType};
use crate::value::Value;
use std::cell::RefCell;
use std::cmp::Ordering;
use std::fmt::{self, Display, Formatter};
use std::io::{self, Write};
use std::rc::Rc;

/// An error raised while evaluating.
pub struct RuntimeError {
    /// Token where evaluation failed, e.g. an operator or a name,
    /// so the message can point at its line.
    pub token: Token,
    pub kind: RuntimeErrorKind,
}

impl RuntimeError {
    /// Builds an error pointing at `token`.
    pub fn new(token: &Token, kind: RuntimeErrorKind) -> Self {
        RuntimeError {
            token: token.clone(),
            kind,
        }
    }
}

/// What went wrong while evaluating.
pub enum RuntimeErrorKind {
    /// A numeric operator got a non-number, e.g. `-"a"`.
    OperandNotNumber,
    /// `++` got a non-string, e.g. `"a" ++ 1`.
    OperandNotString,
    /// The result doesn't fit in an `Int`, e.g. negating its minimum.
    IntegerOverflow,
    /// An `Int` divided by zero, with `/` or `%`.
    DivisionByZero,
    /// An `Int` raised to a negative `Int`, e.g. `2 ^ -1`.
    NegativeExponent,
    /// A name with no binding, e.g. `x` before `x = 1`.
    UndefinedVariable,
    /// A call on a value that isn't a function, e.g. `1()`.
    NotCallable,
    /// A `for` over a value that isn't a list, e.g. `for x in 1 { }`.
    NotIterable,
    /// Calls nested deeper than `MAX_CALL_DEPTH`, e.g. unbounded recursion.
    StackOverflow,
    /// A call passed the wrong number of arguments, e.g. `print()`.
    ArityMismatch { expected: usize, found: usize },
    /// Too few positional arguments for a native with optional or variadic ones.
    TooFewArguments { expected: usize, found: usize },
    /// Too many positional arguments for a native with optional ones.
    TooManyArguments { expected: usize, found: usize },
    /// A native got an argument of the wrong type, e.g. `length(1)`.
    /// `expected` names what it takes, e.g. `"a string"`.
    WrongArgumentType { expected: &'static str },
    /// A string that doesn't parse as `target`, e.g. `to_int("abc")`.
    ConversionFailed { text: String, target: &'static str },
    /// A table literal that couldn't be built, e.g. a list in a cell.
    InvalidTable(TableError),
    /// A named argument the callee doesn't take, e.g. `print(x: 1)`.
    UnknownArgument,
    /// A name given twice in one call, e.g. `add_col(t, a: 1, a: 2)`.
    DuplicateArgument,
    /// A required argument left out, e.g. `on` in `join(t, u)`.
    MissingArgument(String),
    /// A column parameter got something other than a bare identifier.
    ExpectedColumnName,
    /// An option parameter got something other than one of its words.
    ExpectedOneOf(&'static [&'static str]),
    /// A column name the table doesn't have.
    UnknownColumn,
    /// A new column whose name the table already has, e.g. in `add_col`.
    ColumnExists,
    /// A `sort` column holding cells that don't compare, e.g. numbers and strings.
    UnsortableColumn,
    /// A row count or index below zero, e.g. `head(t, -1)`.
    NegativeArgument,
    /// `sum`, `mean`, or `median` of a value that isn't a number.
    NotNumbers,
    /// `min` or `max` of values that don't compare, e.g. numbers and strings.
    NotOrderable,
    /// A non-group column outside an aggregate in `summarize`, e.g. `x: salary`.
    NeedsAggregate,
    /// An aggregate inside another's argument, e.g. `sum(count(x))`.
    AggregatesCantNest,
    /// A signal to propagate the return value to the latest caller
    ReturnSignal { value: Value },
    /// A match with no matches through its cases and has no else branch
    NoCaseMatched,
}

impl Display for RuntimeError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let message = match &self.kind {
            RuntimeErrorKind::UndefinedVariable => {
                format!("Undefined variable '{}'", self.token.lexeme())
            }
            RuntimeErrorKind::NotCallable => "Can only call functions".to_string(),
            RuntimeErrorKind::NotIterable => "Can only loop over a list".to_string(),
            RuntimeErrorKind::ArityMismatch { expected, found } => {
                format!("Expected {} arguments but got {}.", expected, found)
            }
            RuntimeErrorKind::TooFewArguments { expected, found } => {
                format!(
                    "Expected at least {} arguments but got {}.",
                    expected, found
                )
            }
            RuntimeErrorKind::TooManyArguments { expected, found } => {
                format!("Expected at most {} arguments but got {}.", expected, found)
            }
            RuntimeErrorKind::StackOverflow => "Stack overflow".to_string(),
            RuntimeErrorKind::OperandNotNumber => "Operand must be a number".to_string(),
            RuntimeErrorKind::OperandNotString => "Operand must be a string".to_string(),
            RuntimeErrorKind::IntegerOverflow => "Integer overflow".to_string(),
            RuntimeErrorKind::DivisionByZero => "Division by zero".to_string(),
            RuntimeErrorKind::NegativeExponent => "Int exponent must not be negative".to_string(),
            RuntimeErrorKind::WrongArgumentType { expected } => {
                format!("Argument must be {}", expected)
            }
            RuntimeErrorKind::ConversionFailed { text, target } => {
                format!("Can't convert '{}' to {}", text, target)
            }
            RuntimeErrorKind::InvalidTable(error) => error.to_string(),
            RuntimeErrorKind::UnknownArgument => {
                format!("Unknown argument '{}'", self.token.lexeme())
            }
            RuntimeErrorKind::DuplicateArgument => {
                format!("Duplicate argument '{}'", self.token.lexeme())
            }
            RuntimeErrorKind::MissingArgument(name) => format!("Missing argument '{}'", name),
            RuntimeErrorKind::ExpectedColumnName => "Expected a column name".to_string(),
            RuntimeErrorKind::ExpectedOneOf(words) => {
                format!("Expected one of: {}", words.join(", "))
            }
            RuntimeErrorKind::UnknownColumn => {
                format!("Unknown column '{}'", self.token.lexeme())
            }
            RuntimeErrorKind::ColumnExists => {
                format!("Column '{}' already exists", self.token.lexeme())
            }
            RuntimeErrorKind::NegativeArgument => "Argument must not be negative".to_string(),
            RuntimeErrorKind::NotNumbers => "Values must be numbers".to_string(),
            RuntimeErrorKind::NeedsAggregate => {
                format!("Column '{}' needs an aggregate", self.token.lexeme())
            }
            RuntimeErrorKind::AggregatesCantNest => "Aggregates can't nest".to_string(),
            RuntimeErrorKind::NotOrderable => {
                "Values must be only numbers or only strings".to_string()
            }
            RuntimeErrorKind::UnsortableColumn => format!(
                "Column '{}' must hold only numbers or only strings",
                self.token.lexeme()
            ),
            RuntimeErrorKind::ReturnSignal { value: _ } => {
                unreachable!("return signal is caught by the call")
            }
            RuntimeErrorKind::NoCaseMatched => "No case matched".to_string(),
        };
        write!(f, "Error at line {}: {}", self.token.line(), message)
    }
}

/// How many calls may be active at once before a call is a `Stack overflow`.
pub const MAX_CALL_DEPTH: usize = 5000;

/// Evaluates expressions against a global environment that outlives each call,
/// so state persists across a run's statements and across REPL lines.
pub struct Interpreter {
    /// Global bindings; a runtime error never resets it.
    environment: Rc<RefCell<Environment>>,
    /// Where `print`, echoed values, and stage output go.
    out: Box<dyn Write>,
    /// Where errors go.
    err: Box<dyn Write>,
    /// Calls currently active.
    call_depth: usize,
    /// Where the current expression runs, which decides what an aggregate
    /// takes.
    context: Context,
}

/// Where an expression runs. Only the aggregates care: inside a `summarize`
/// argument they run their argument over the group's rows, and anywhere else
/// they take a `List`. See README Group context.
#[derive(Clone)]
enum Context {
    /// Anywhere but the two below, including a lambda's body and another
    /// verb's row expression, even inside `summarize`.
    Plain,
    /// A `summarize` argument, run once for this group: its rows, with the
    /// group columns marked.
    Group(Rc<Table>),
    /// An aggregate's argument, run once per row of the group.
    Aggregate,
}

impl Interpreter {
    /// Starts with every native bound in the global environment,
    /// writing to stdout and stderr.
    pub fn new() -> Self {
        Self::with_output(Box::new(io::stdout()), Box::new(io::stderr()))
    }

    /// Like `new`, but writing to `out` and `err`, so a caller can capture output.
    pub fn with_output(out: Box<dyn Write>, err: Box<dyn Write>) -> Self {
        let mut globals = Environment::new();
        for native in Native::ALL {
            globals.set(native.name(), Value::Native(native));
        }
        Interpreter {
            environment: Rc::new(RefCell::new(globals)),
            out,
            err,
            call_depth: 0,
            context: Context::Plain,
        }
    }

    /// Writes a line to the output.
    /// A failed write (e.g. a closed pipe) isn't the program's fault, so it's ignored.
    pub fn print(&mut self, line: impl Display) {
        let _ = writeln!(self.out, "{}", line);
    }

    /// Writes a line to the error output. Failed writes are ignored, like `print`.
    pub fn eprint(&mut self, line: impl Display) {
        let _ = writeln!(self.err, "{}", line);
    }

    /// Executes a statement, returning an expression statement's value.
    pub fn execute(&mut self, stmt: &Stmt) -> Result<Option<Value>, RuntimeError> {
        match stmt {
            Stmt::Expression(expr) => self.evaluate(expr).map(Some),
            Stmt::Block(statements) => {
                let block = Environment::with_enclosing(Rc::clone(&self.environment));
                self.execute_block(statements, block).map(|_| None)
            }
            Stmt::If {
                condition,
                then_branch,
                else_branch,
            } => {
                // Only the chosen branch runs. Each branch is a block, so it
                // gets its own child environment.
                if is_truthy(&self.evaluate(condition)?) {
                    self.execute(then_branch)?;
                } else if let Some(else_branch) = else_branch {
                    self.execute(else_branch)?;
                }
                Ok(None)
            }
            Stmt::While { condition, body } => {
                // The condition is checked for every iteration. If the condition is
                // true it would execute. Otherwise, skip the contents of the block
                // and terminate the loop.
                while is_truthy(&self.evaluate(condition)?) {
                    self.execute(body)?;
                }
                Ok(None)
            }
            Stmt::For {
                name,
                iterable,
                body,
            } => {
                let Value::List(elements) = self.evaluate(iterable)? else {
                    return Err(RuntimeError::new(name, RuntimeErrorKind::NotIterable));
                };
                // A fresh environment per iteration holds `name`, so it never
                // updates an outer binding, is gone after the loop, and each
                // iteration's closures capture their own element.
                for element in elements.iter() {
                    let mut environment = Environment::with_enclosing(Rc::clone(&self.environment));
                    environment.define(name.lexeme(), element.clone());
                    self.execute_block(body, environment)?;
                }
                Ok(None)
            }
            Stmt::Return { keyword, value } => {
                let value = value
                    .as_ref()
                    .map(|e| self.evaluate(e))
                    .transpose()?
                    .unwrap_or(Value::Null);
                Err(RuntimeError::new(
                    keyword,
                    RuntimeErrorKind::ReturnSignal { value },
                ))
            }
        }
    }

    /// Whether `name` is a non-group column of the `summarize` group being
    /// run, which only an aggregate may use. Checked before outer names,
    /// since columns shadow them.
    fn names_ungrouped_column(&self, name: &str) -> bool {
        match &self.context {
            Context::Group(group) => group
                .index_of(name)
                .is_some_and(|index| !group.group_columns().contains(&index)),
            _ => false,
        }
    }

    /// Runs `statements` in `environment`.
    pub fn execute_block(
        &mut self,
        statements: &[Stmt],
        environment: Environment,
    ) -> Result<(), RuntimeError> {
        self.execute_block_in(statements, Rc::new(RefCell::new(environment)))
    }

    /// Like `execute_block`, but in an environment the caller keeps a handle to.
    pub fn execute_block_in(
        &mut self,
        statements: &[Stmt],
        environment: Rc<RefCell<Environment>>,
    ) -> Result<(), RuntimeError> {
        self.with_environment(environment, |interpreter| {
            statements
                .iter()
                .try_for_each(|stmt| interpreter.execute(stmt).map(|_| ()))
        })
    }

    /// Runs `body` with `environment` as the current scope, then restores the
    /// previous one, even on a runtime error, so the REPL never stays in a
    /// finished block's or call's scope.
    ///
    /// Shared, so a caller can keep a handle and bind more names between runs,
    /// as a call does with its parameters' defaults.
    pub fn with_environment<T>(
        &mut self,
        environment: Rc<RefCell<Environment>>,
        body: impl FnOnce(&mut Self) -> Result<T, RuntimeError>,
    ) -> Result<T, RuntimeError> {
        let previous = std::mem::replace(&mut self.environment, environment);
        let result = body(self);
        self.environment = previous;
        result
    }

    /// Runs a row expression once per row of `table`, top to bottom, handing
    /// each row's index and value to `each`.
    ///
    /// Each row runs in an environment whose parent is the call site's, with
    /// the columns bound to that row's cells. Columns shadow outer names;
    /// anything else, including assignment, resolves as usual. The
    /// environment is gone after the row.
    ///
    /// Only the columns the expression names are bound, and one environment
    /// is reused across rows while nothing holds on to it, so a row costs
    /// what its expression uses, not the table's width. A lambda that
    /// captured a row's environment keeps it, and the next row gets a new one.
    pub fn eval_rows(
        &mut self,
        row: &RowExpr,
        table: &Table,
        each: impl FnMut(usize, Value) -> Result<(), RuntimeError>,
    ) -> Result<(), RuntimeError> {
        self.with_context(Context::Plain, |interpreter| {
            interpreter.each_row(row, table, each)
        })
    }

    /// Runs a `summarize` argument once for `group`, with its group columns
    /// bound to the group's cells, and returns the result.
    ///
    /// Other columns are left unbound: they differ row by row, so only an
    /// aggregate may use them, and naming one outside an aggregate is
    /// `Column 'x' needs an aggregate`.
    pub fn eval_group(&mut self, row: &RowExpr, group: Rc<Table>) -> Result<Value, RuntimeError> {
        let mut environment = Environment::with_enclosing(Rc::clone(&row.environment));
        for &key in group.group_columns() {
            // Every row of the group holds the same cell here.
            environment.define(&group.names()[key], group.columns()[key][0].clone());
        }
        self.with_context(Context::Group(group), |interpreter| {
            interpreter.with_environment(Rc::new(RefCell::new(environment)), |interpreter| {
                interpreter.evaluate(&row.expr)
            })
        })
    }

    /// Runs an aggregate's argument once per row of the current group, and
    /// returns the values in row order.
    pub fn eval_aggregate(&mut self, row: &RowExpr) -> Result<Vec<Value>, RuntimeError> {
        let Context::Group(group) = self.context.clone() else {
            unreachable!("the call path gives an aggregate a row only in a group")
        };
        let mut values = Vec::with_capacity(group.len());
        self.with_context(Context::Aggregate, |interpreter| {
            interpreter.each_row(row, &group, |_, value| {
                values.push(value);
                Ok(())
            })
        })?;
        Ok(values)
    }

    /// Runs `body` in `context`, then restores the previous one, even on a
    /// runtime error, like `with_environment`.
    fn with_context<T>(
        &mut self,
        context: Context,
        body: impl FnOnce(&mut Self) -> Result<T, RuntimeError>,
    ) -> Result<T, RuntimeError> {
        let previous = std::mem::replace(&mut self.context, context);
        let result = body(self);
        self.context = previous;
        result
    }

    /// `eval_rows` in whatever context the caller set.
    fn each_row(
        &mut self,
        row: &RowExpr,
        table: &Table,
        mut each: impl FnMut(usize, Value) -> Result<(), RuntimeError>,
    ) -> Result<(), RuntimeError> {
        let names = row.expr.names();
        let columns: Vec<(&str, &[Value])> = table
            .names()
            .iter()
            .zip(table.columns())
            .filter(|(name, _)| names.contains(name.as_str()))
            .map(|(name, column)| (name.as_str(), column.as_slice()))
            .collect();

        let fresh = || {
            Rc::new(RefCell::new(Environment::with_enclosing(Rc::clone(
                &row.environment,
            ))))
        };
        let mut scope = fresh();
        for index in 0..table.len() {
            if Rc::strong_count(&scope) > 1 {
                // A closure kept the last row's scope, so it can't be reused.
                scope = fresh();
            } else {
                scope.borrow_mut().clear();
            }
            {
                let mut environment = scope.borrow_mut();
                for (name, column) in &columns {
                    environment.define(name, column[index].clone());
                }
            }
            let value = self.with_environment(Rc::clone(&scope), |interpreter| {
                interpreter.evaluate(&row.expr)
            })?;
            each(index, value)?;
        }
        Ok(())
    }

    /// Calls `callee`, first matching and converting `arguments`.
    ///
    /// The only place that checks callability and arguments, so every kind of
    /// callable gets the same checks and the same errors.
    fn call(
        &mut self,
        callee: Value,
        paren: &Token,
        arguments: Vec<Pending>,
    ) -> Result<Value, RuntimeError> {
        let (callable, arguments): (&dyn Callable, Arguments) = match &callee {
            Value::Native(native) => {
                let params = self.native_params(native, paren, &arguments)?;
                (native, self.bind(params, paren, arguments)?)
            }
            Value::Function(function) => (
                function.as_ref(),
                self.bind_function(&function.lambda.params, paren, arguments)?,
            ),
            _ => {
                // Arguments still run first, as for any call.
                self.evaluate_all(arguments)?;
                return Err(RuntimeError::new(paren, RuntimeErrorKind::NotCallable));
            }
        };
        if self.call_depth >= MAX_CALL_DEPTH {
            return Err(RuntimeError::new(paren, RuntimeErrorKind::StackOverflow));
        }
        // Restored on success and error alike, so the REPL keeps working.
        self.call_depth += 1;
        // A lambda's body is never in group context, even when `summarize`
        // calls it, so an aggregate there takes a list.
        let context = match callee {
            Value::Function(_) => Context::Plain,
            _ => self.context.clone(),
        };
        let result = self.with_context(context, |interpreter| {
            callable.call(interpreter, paren, arguments)
        });
        self.call_depth -= 1;

        match result {
            Err(RuntimeError {
                kind: RuntimeErrorKind::ReturnSignal { value },
                ..
            }) => Ok(value),
            other => other,
        }
    }

    /// A native's parameters at this call. An aggregate takes a row
    /// expression in a `summarize` argument and a `List` anywhere else.
    fn native_params(
        &self,
        native: &Native,
        paren: &Token,
        arguments: &[Pending],
    ) -> Result<&'static [Param], RuntimeError> {
        if native.aggregate().is_none() {
            return Ok(native.params());
        }
        // A piped value is already evaluated, so it can only be a list.
        let piped = matches!(arguments.first(), Some(Pending::Piped(_)));
        match self.context {
            Context::Plain => Ok(native.params()),
            Context::Group(_) if piped => Ok(native.params()),
            Context::Group(_) => Ok(Native::GROUP_AGGREGATE_PARAMS),
            Context::Aggregate => Err(RuntimeError::new(
                paren,
                RuntimeErrorKind::AggregatesCantNest,
            )),
        }
    }

    /// A lambda's arguments, one slot per parameter: a value, or `Absent` for
    /// a parameter left to its default.
    ///
    /// Positional arguments fill parameters in order, and named ones match by
    /// name. Every check runs before any argument is evaluated, as for natives.
    fn bind_function(
        &mut self,
        params: &[Parameter],
        paren: &Token,
        arguments: Vec<Pending>,
    ) -> Result<Arguments, RuntimeError> {
        let (positional, named) = split_named(arguments);

        let mut targets = Vec::with_capacity(named.len());
        for argument in &named {
            let name = argument.name().expect("split by name");
            let error = |kind| Err(RuntimeError::new(name, kind));
            let Some(target) = params.iter().position(|p| p.name.lexeme() == name.lexeme()) else {
                return error(RuntimeErrorKind::UnknownArgument);
            };
            // Given twice by name, or both positionally and by name.
            if target < positional.len() || targets.contains(&target) {
                return error(RuntimeErrorKind::DuplicateArgument);
            }
            targets.push(target);
        }

        let required = params.iter().filter(|p| p.default.is_none()).count();
        // Without named arguments, a short call is a count mismatch, as before.
        let too_few = named.is_empty() && positional.len() < required;
        if too_few || positional.len() > params.len() {
            return Err(arity_error(
                paren,
                required,
                Some(params.len()),
                positional.len(),
            ));
        }
        for (index, param) in params.iter().enumerate() {
            if param.default.is_none() && index >= positional.len() && !targets.contains(&index) {
                return Err(RuntimeError::new(
                    paren,
                    RuntimeErrorKind::MissingArgument(param.name.lexeme().to_string()),
                ));
            }
        }

        let mut slots = vec![Slot::Absent; params.len()];
        for (index, argument) in positional.into_iter().enumerate() {
            slots[index] = Slot::One(self.convert(Kind::Value, argument, paren)?);
        }
        for (argument, target) in named.into_iter().zip(targets) {
            slots[target] = Slot::One(self.convert(Kind::Value, argument, paren)?);
        }
        Ok(Arguments::new(slots))
    }

    /// Evaluates every argument as a value, left to right.
    fn evaluate_all(&mut self, arguments: Vec<Pending>) -> Result<Vec<Value>, RuntimeError> {
        arguments
            .into_iter()
            .map(|argument| match argument {
                Pending::Piped(value) => Ok(value),
                Pending::Written(argument) => self.evaluate(&argument.value),
            })
            .collect()
    }

    /// A native's arguments, matched to `params` and converted by their kinds.
    ///
    /// Every check runs before any argument is evaluated, since a row or
    /// column argument can't be evaluated until its parameter is known. Then
    /// arguments convert in the order written.
    fn bind(
        &mut self,
        params: &[Param],
        paren: &Token,
        arguments: Vec<Pending>,
    ) -> Result<Arguments, RuntimeError> {
        let (positional, named) = split_named(arguments);

        // Each named argument's parameter, by name, else the `NamedRest` one.
        let rest = params
            .iter()
            .position(|p| matches!(p.shape, Shape::NamedRest));
        let mut targets = Vec::with_capacity(named.len());
        for (i, argument) in named.iter().enumerate() {
            let name = argument.name().expect("split by name");
            let error = |kind| Err(RuntimeError::new(name, kind));
            if named[..i]
                .iter()
                .any(|earlier| earlier.name().map(Token::lexeme) == Some(name.lexeme()))
            {
                return error(RuntimeErrorKind::DuplicateArgument);
            }
            let target = params
                .iter()
                .position(|p| matches!(p.shape, Shape::Named { .. }) && p.name == name.lexeme())
                .or(rest);
            match target {
                Some(target) => targets.push(target),
                None => return error(RuntimeErrorKind::UnknownArgument),
            }
        }
        // After names, so `print(x: 1)` reports the name, not a missing value.
        check_arity(params, paren, positional.len())?;
        for (index, param) in params.iter().enumerate() {
            if matches!(param.shape, Shape::Named { required: true }) && !targets.contains(&index) {
                return Err(RuntimeError::new(
                    paren,
                    RuntimeErrorKind::MissingArgument(param.name.to_string()),
                ));
            }
        }

        let mut slots: Vec<Slot> = params
            .iter()
            .map(|p| match p.shape {
                Shape::Variadic { .. } => Slot::Many(Vec::new()),
                Shape::NamedRest => Slot::Pairs(Vec::new()),
                _ => Slot::Absent,
            })
            .collect();

        // Positional arguments fill positional parameters in order; a
        // variadic one takes everything left.
        let mut index = 0;
        for argument in positional {
            let param = params[index];
            let arg = self.convert(param.kind, argument, paren)?;
            match &mut slots[index] {
                Slot::Many(args) => args.push(arg),
                slot => {
                    *slot = Slot::One(arg);
                    index += 1;
                }
            }
        }
        for (argument, target) in named.into_iter().zip(targets) {
            let name = argument.name().expect("checked above").clone();
            let arg = self.convert(params[target].kind, argument, paren)?;
            match &mut slots[target] {
                Slot::Pairs(pairs) => pairs.push((name, arg)),
                slot => *slot = Slot::One(arg),
            }
        }
        Ok(Arguments::new(slots))
    }

    /// Converts one argument by its parameter's kind. Only `Value` evaluates.
    fn convert(
        &mut self,
        kind: Kind,
        argument: Pending,
        paren: &Token,
    ) -> Result<Arg, RuntimeError> {
        let error = |kind| Err(RuntimeError::new(paren, kind));
        let expr = match argument {
            Pending::Piped(value) => {
                return match kind {
                    Kind::Value => Ok(Arg::Value(value)),
                    _ => unreachable!("a native's first parameter takes a value"),
                };
            }
            Pending::Written(argument) => &argument.value,
        };
        // A bare identifier, used as a name rather than looked up.
        let word = match expr.as_ref() {
            Expr::Variable { name } => Some(name),
            _ => None,
        };
        match kind {
            Kind::Value => self.evaluate(expr).map(Arg::Value),
            Kind::Row => Ok(Arg::Row(RowExpr {
                expr: Rc::clone(expr),
                environment: Rc::clone(&self.environment),
            })),
            Kind::Column => match word {
                Some(name) => Ok(Arg::Column(name.clone())),
                None => error(RuntimeErrorKind::ExpectedColumnName),
            },
            Kind::Option(words) => match word {
                Some(name) if words.contains(&name.lexeme()) => Ok(Arg::Option(name.clone())),
                _ => error(RuntimeErrorKind::ExpectedOneOf(words)),
            },
        }
    }

    /// Pipes `value` into `target`: `x |> f` calls `f(x)`, and `x |> f(a)`
    /// prepends `x` to the call's arguments, calling `f(x, a)`.
    ///
    /// A pipe chain as `target`, as in `x |= f |> g`, threads `value` through
    /// each step in order, so it means `x |> f |> g`.
    ///
    /// `target` is unevaluated, since `f(a)` after `|>` only names the function
    /// and its extra arguments.
    fn pipe(
        &mut self,
        value: Value,
        operator: &Token,
        target: &Expr,
    ) -> Result<Value, RuntimeError> {
        match target {
            // A chain like `f |> g` in `x |= f |> g`.
            // Only `|=` builds this, since `|>` is left-associative.
            Expr::Binary {
                left,
                operator: inner,
                right,
            } if *inner.token_type() == TokenType::Pipe => {
                // Run steps left to right: `g(f(x))`.
                let value = self.pipe(value, operator, left)?;
                self.pipe(value, inner, right)
            }
            // A call on the right, e.g. `x |> f(a)`, which calls `f(x, a)`.
            Expr::Call {
                callee,
                paren,
                arguments,
            } => {
                // The piped value goes before the written arguments.
                let callee = self.evaluate(callee)?;
                let arguments = std::iter::once(Pending::Piped(value))
                    .chain(arguments.iter().map(Pending::Written))
                    .collect();
                // Errors point at the `)`, like a direct call.
                self.call(callee, paren, arguments)
            }
            // Anything else, e.g. `x |> f`, is called with the piped value alone.
            _ => {
                let callee = self.evaluate(target)?;
                // No `)`, so errors point at the `|>`.
                self.call(callee, operator, vec![Pending::Piped(value)])
            }
        }
    }

    /// Evaluates an expression. Operands are evaluated before their operator
    /// (post-order), so each node works with values, never with subtrees.
    pub fn evaluate(&mut self, expr: &Expr) -> Result<Value, RuntimeError> {
        match expr {
            Expr::Literal { value, .. } => Ok(value.clone().into()),
            Expr::Grouping { expression } => self.evaluate(expression),
            Expr::Variable { name } => {
                if self.names_ungrouped_column(name.lexeme()) {
                    return Err(RuntimeError::new(name, RuntimeErrorKind::NeedsAggregate));
                }
                self.environment
                    .borrow()
                    .get(name.lexeme())
                    .ok_or_else(|| RuntimeError::new(name, RuntimeErrorKind::UndefinedVariable))
            }
            Expr::Call {
                callee,
                paren,
                arguments,
            } => {
                let callee = self.evaluate(callee)?;
                let arguments = arguments.iter().map(Pending::Written).collect();
                self.call(callee, paren, arguments)
            }
            Expr::Unary { operator, right } => {
                let right = self.evaluate(right)?;
                unary(operator, right)
            }
            Expr::Binary {
                left,
                operator,
                right,
            } => {
                let left = self.evaluate(left)?;
                match (operator.token_type(), is_truthy(&left)) {
                    // The right side is a call target, not an operand.
                    (TokenType::Pipe, _) => return self.pipe(left, operator, right),
                    // `and` and `or` skip the right side once the left decides.
                    (TokenType::And, false) => return Ok(Value::Bool(false)),
                    (TokenType::Or, true) => return Ok(Value::Bool(true)),
                    _ => {}
                }
                let right = self.evaluate(right)?;
                binary(left, operator, right)
            }
            Expr::Assign { name, value } => {
                let right = self.evaluate(value)?;
                let mut env = self.environment.borrow_mut();

                env.set(name.lexeme(), right.clone());

                Ok(right)
            }
            Expr::List { elements } => {
                let values = elements
                    .iter()
                    .map(|element| self.evaluate(element))
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(Value::List(Rc::new(values)))
            }
            Expr::Table {
                keyword,
                columns,
                rows,
            } => {
                // Rows run top to bottom, left to right, then flip into columns.
                // A row longer than the header grows a column, so `Table::new`
                // rejects a ragged row instead of `zip` dropping its cells.
                let mut cells: Vec<Vec<Value>> = vec![Vec::new(); columns.len()];
                for row in rows {
                    if row.len() > cells.len() {
                        cells.resize_with(row.len(), Vec::new);
                    }
                    for (column, cell) in cells.iter_mut().zip(row) {
                        column.push(self.evaluate(cell)?);
                    }
                }
                let cells = cells.into_iter().map(Rc::new).collect();
                Table::new(columns.clone(), cells)
                    .map(|table| Value::Table(Rc::new(table)))
                    .map_err(|e| RuntimeError::new(keyword, RuntimeErrorKind::InvalidTable(e)))
            }
            // Captures the environment the lambda is created in, not the one
            // it's later called from, which makes scope lexical.
            Expr::Lambda(lambda) => Ok(Value::Function(Rc::new(Function {
                lambda: Rc::clone(lambda),
                closure: Rc::clone(&self.environment),
            }))),
            Expr::CompoundAssign {
                name,
                operator,
                value,
            } => {
                let env = self.environment.clone();
                let var = env.borrow().get(name.lexeme());
                let Some(val) = var else {
                    return Err(RuntimeError::new(name, RuntimeErrorKind::UndefinedVariable));
                };

                let new_val = if *operator.token_type() == TokenType::PipeAssign {
                    self.pipe(val, operator, value)?
                } else {
                    let right = self.evaluate(value)?;
                    binary(val, operator, right)?
                };

                env.borrow_mut().set(name.lexeme(), new_val.clone());

                Ok(new_val)
            }
            Expr::IfThen {
                condition,
                then_branch,
                else_branch,
            } => {
                if is_truthy(&self.evaluate(condition)?) {
                    self.evaluate(then_branch)
                } else {
                    self.evaluate(else_branch)
                }
            }
            Expr::Match {
                keyword,
                value,
                cases,
                else_branch,
            } => {
                let val = self.evaluate(value)?;

                for case in cases {
                    let truth_flag = match &case.pattern.operator {
                        Some(token) => {
                            binary(val.clone(), token, self.evaluate(&case.pattern.body)?)
                        }
                        None => Ok(Value::Bool(is_equal(
                            &val,
                            &self.evaluate(&case.pattern.body)?,
                        ))),
                    };

                    if is_truthy(&truth_flag?) {
                        return self.evaluate(&case.expression);
                    }
                }

                match else_branch {
                    Some(expr) => Ok(self.evaluate(expr)?),
                    None => Err(RuntimeError::new(keyword, RuntimeErrorKind::NoCaseMatched)),
                }
            }
        }
    }
}

/// An argument before its parameter is known: written at the call site, or
/// piped in, already evaluated.
enum Pending<'a> {
    Piped(Value),
    Written(&'a Argument),
}

impl Pending<'_> {
    /// The name before `:`, for a named argument.
    fn name(&self) -> Option<&Token> {
        match self {
            Pending::Written(argument) => argument.name.as_ref(),
            Pending::Piped(_) => None,
        }
    }
}

/// The position of the column `name` names in `table`, or `Unknown column`.
pub fn column_index(table: &Table, name: &Token) -> Result<usize, RuntimeError> {
    table
        .index_of(name.lexeme())
        .ok_or_else(|| RuntimeError::new(name, RuntimeErrorKind::UnknownColumn))
}

/// Checks the positional argument count against `params`. Named arguments
/// don't count. With no optional or variadic parameter, the count must be exact.
fn check_arity(params: &[Param], paren: &Token, found: usize) -> Result<(), RuntimeError> {
    let mut required = 0;
    // `None` once a variadic parameter makes the count unbounded.
    let mut optional = Some(0);
    for param in params {
        match param.shape {
            Shape::Required => required += 1,
            Shape::Optional => optional = optional.map(|n| n + 1),
            Shape::Variadic { min } => {
                required += min;
                optional = None;
            }
            Shape::Named { .. } | Shape::NamedRest => {}
        }
    }
    let max = optional.map(|optional| required + optional);
    if found < required || max.is_some_and(|max| found > max) {
        return Err(arity_error(paren, required, max, found));
    }
    Ok(())
}

/// The count mismatch for `found` positional arguments, where `required` to
/// `max` fit (`None`: no upper bound). Exact when the two are equal.
fn arity_error(paren: &Token, required: usize, max: Option<usize>, found: usize) -> RuntimeError {
    let kind = match max {
        Some(max) if max == required => RuntimeErrorKind::ArityMismatch {
            expected: required,
            found,
        },
        _ if found < required => RuntimeErrorKind::TooFewArguments {
            expected: required,
            found,
        },
        Some(max) => RuntimeErrorKind::TooManyArguments {
            expected: max,
            found,
        },
        None => unreachable!("an unbounded count is never too many"),
    };
    RuntimeError::new(paren, kind)
}

/// Splits arguments into positional and named ones. The parser puts named
/// arguments after every positional one.
fn split_named(mut arguments: Vec<Pending>) -> (Vec<Pending>, Vec<Pending>) {
    let split = arguments
        .iter()
        .position(|a| a.name().is_some())
        .unwrap_or(arguments.len());
    let named = arguments.split_off(split);
    (arguments, named)
}

/// Applies a unary operator to an evaluated operand.
fn unary(operator: &Token, right: Value) -> Result<Value, RuntimeError> {
    match operator.token_type() {
        TokenType::Subtract => match right {
            // `i64::MIN` has no positive counterpart, so negating it overflows.
            Value::Int(n) => n
                .checked_neg()
                .map(Value::Int)
                .ok_or(RuntimeErrorKind::IntegerOverflow),
            // Negating a float only flips its sign bit, so it can't overflow.
            Value::Float(n) => Ok(Value::Float(-n)),
            // A missing value stays missing, as in the binary operators.
            Value::Null => Ok(Value::Null),
            _ => Err(RuntimeErrorKind::OperandNotNumber),
        }
        .map_err(|kind| RuntimeError::new(operator, kind)),
        TokenType::Not => Ok(Value::Bool(!is_truthy(&right))),
        _ => unreachable!("parser only builds unary `-` and `not`"),
    }
}

/// Applies a binary operator to two evaluated operands.
fn binary(left: Value, operator: &Token, right: Value) -> Result<Value, RuntimeError> {
    let error = |kind| RuntimeError::new(operator, kind);

    match operator.token_type() {
        // `++` only joins strings; anything else must be converted first.
        TokenType::StringConcat => match (left, right) {
            (Value::Str(l), Value::Str(r)) => Ok(Value::Str(l + &r)),
            _ => Err(error(RuntimeErrorKind::OperandNotString)),
        },
        // Reached only when the left side didn't decide, so the right one does.
        TokenType::And | TokenType::Or => Ok(Value::Bool(is_truthy(&right))),
        TokenType::Equals => Ok(Value::Bool(is_equal(&left, &right))),
        TokenType::NotEquals => Ok(Value::Bool(!is_equal(&left, &right))),
        // Only arithmetic and comparison are left. `null` is a missing value,
        // so anything computed from it is missing too, e.g. a revenue from a
        // missing quantity. It's falsey, so `filter` drops those rows.
        _ if matches!(left, Value::Null) || matches!(right, Value::Null) => Ok(Value::Null),
        TokenType::Less | TokenType::LessEquals | TokenType::More | TokenType::MoreEquals => {
            let ordering = ordering(&left, &right).map_err(error)?;
            Ok(Value::Bool(compare(operator, ordering)))
        }
        _ => {
            let numbers =
                numbers(&left, &right).ok_or_else(|| error(RuntimeErrorKind::OperandNotNumber))?;
            arithmetic(operator, numbers).map_err(error)
        }
    }
}

/// Applies an arithmetic operator, keeping `Int`s exact and letting `Float`s follow IEEE 754.
fn arithmetic(operator: &Token, numbers: Numbers) -> Result<Value, RuntimeErrorKind> {
    match numbers {
        Numbers::Ints(n, m) => int_arithmetic(operator, n, m).map(Value::Int),
        Numbers::Floats(n, m) => Ok(Value::Float(float_arithmetic(operator, n, m))),
    }
}

/// Applies an arithmetic operator to `Int`s, erroring instead of overflowing.
fn int_arithmetic(operator: &Token, n: i64, m: i64) -> Result<i64, RuntimeErrorKind> {
    let result = match operator.token_type() {
        TokenType::Add | TokenType::AddAssign => n.checked_add(m),
        TokenType::Subtract | TokenType::SubAssign => n.checked_sub(m),
        TokenType::Multiply | TokenType::MulAssign => n.checked_mul(m),
        // `Int` has no infinity, so dividing by zero is an error.
        TokenType::Divide | TokenType::Modulo | TokenType::DivAssign if m == 0 => {
            return Err(RuntimeErrorKind::DivisionByZero);
        }
        // Only `Int::MIN / -1` is left to overflow.
        TokenType::Divide | TokenType::DivAssign => n.checked_div(m),
        TokenType::Modulo => n.checked_rem(m),
        // A negative exponent would need a fraction, which `Int` can't hold.
        TokenType::Exponent if m < 0 => return Err(RuntimeErrorKind::NegativeExponent),
        TokenType::Exponent => int_pow(n, m),
        _ => unreachable!("only called for arithmetic operators"),
    };
    result.ok_or(RuntimeErrorKind::IntegerOverflow)
}

/// Applies an arithmetic operator to `Float`s.
/// Can't fail: dividing by zero gives `inf` or `NaN`, e.g. `1.0 / 0` is `inf`.
fn float_arithmetic(operator: &Token, n: f64, m: f64) -> f64 {
    match operator.token_type() {
        TokenType::Add | TokenType::AddAssign => n + m,
        TokenType::Subtract | TokenType::SubAssign => n - m,
        TokenType::Multiply | TokenType::MulAssign => n * m,
        TokenType::Divide | TokenType::DivAssign => n / m,
        TokenType::Modulo => n % m,
        TokenType::Exponent => n.powf(m),
        _ => unreachable!("only called for arithmetic operators"),
    }
}

/// Applies a comparison operator to an ordering, `None` when the operands
/// have none.
fn compare(operator: &Token, ordering: Option<Ordering>) -> bool {
    let Some(ordering) = ordering else {
        // A NaN has no ordering, so every comparison with it is false.
        return false;
    };
    match operator.token_type() {
        TokenType::Less => ordering.is_lt(),
        TokenType::LessEquals => ordering.is_le(),
        TokenType::More => ordering.is_gt(),
        TokenType::MoreEquals => ordering.is_ge(),
        _ => unreachable!("only called for `<`, `<=`, `>`, and `>=`"),
    }
}

/// Both operands of an arithmetic operator, promoted to a common type.
enum Numbers {
    Ints(i64, i64),
    /// At least one operand was a `Float`, so the `Int` one (if any) is promoted.
    Floats(f64, f64),
}

impl Numbers {
    /// How the two compare. Mixed operands compare as floats.
    fn ordering(&self) -> Option<Ordering> {
        match self {
            Numbers::Ints(n, m) => n.partial_cmp(m),
            Numbers::Floats(n, m) => n.partial_cmp(m),
        }
    }
}

/// How two values order by the comparison rules: two `Str`s or two numbers.
/// `Ok(None)` when a `NaN` leaves them unordered.
pub fn ordering(left: &Value, right: &Value) -> Result<Option<Ordering>, RuntimeErrorKind> {
    match (left, right) {
        // `str`'s order is byte order, which for UTF-8 is code point order.
        (Value::Str(l), Value::Str(r)) => Ok(Some(l.cmp(r))),
        _ => numbers(left, right)
            .map(|numbers| numbers.ordering())
            .ok_or(RuntimeErrorKind::OperandNotNumber),
    }
}

/// Pairs up two numbers, or `None` if either isn't one.
fn numbers(left: &Value, right: &Value) -> Option<Numbers> {
    match (left, right) {
        (&Value::Int(n), &Value::Int(m)) => Some(Numbers::Ints(n, m)),
        (&Value::Int(n), &Value::Float(m)) => Some(Numbers::Floats(n as f64, m)),
        (&Value::Float(n), &Value::Int(m)) => Some(Numbers::Floats(n, m as f64)),
        (&Value::Float(n), &Value::Float(m)) => Some(Numbers::Floats(n, m)),
        _ => None,
    }
}

/// `n ^ m` for a non-negative `m`, or `None` on overflow.
fn int_pow(n: i64, m: i64) -> Option<i64> {
    match u32::try_from(m) {
        Ok(m) => n.checked_pow(m),
        // Exponents past `u32` only fit when the base is 0, 1, or -1.
        Err(_) => match n {
            0 | 1 => Some(n),
            -1 => Some(if m % 2 == 0 { 1 } else { -1 }),
            _ => None,
        },
    }
}

/// Whether a value counts as true: zero, `null`, `false`, `""`, and `[]` don't.
pub fn is_truthy(val: &Value) -> bool {
    match val {
        Value::Int(n) => *n != 0,
        Value::Float(f) => *f != 0.0,
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Str(s) => !s.is_empty(),
        Value::List(elements) => !elements.is_empty(),
        Value::Table(table) => !table.is_empty(),
        Value::Native(_) | Value::Function(_) => true,
    }
}

/// Whether two values are equal. Numbers compare by value across `Int` and
/// `Float`, so `1 == 1.0`; any other mix of types is unequal. Lists compare
/// element by element by this same rule, so `[1] == [1.0]`.
pub fn is_equal(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::List(l), Value::List(r)) => slices_equal(l, r),
        (Value::Table(l), Value::Table(r)) => {
            l.names() == r.names()
                && l.columns()
                    .iter()
                    .zip(r.columns())
                    .all(|(l, r)| slices_equal(l, r))
        }
        _ => match numbers(left, right) {
            Some(Numbers::Ints(n, m)) => n == m,
            Some(Numbers::Floats(n, m)) => n == m,
            None => left == right,
        },
    }
}

/// Equal lengths and pairwise-equal elements.
fn slices_equal(left: &[Value], right: &[Value]) -> bool {
    left.len() == right.len() && left.iter().zip(right).all(|(l, r)| is_equal(l, r))
}
