//! Syntax tree built by the parser.

use crate::token::Token;
use std::collections::HashSet;
use std::rc::Rc;

/// The root of the tree: every statement in source order.
#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub statements: Vec<Stmt>,
}

/// A statement node. Runs for its effect rather than its value.
#[derive(Debug, Clone, PartialEq)]
pub enum Stmt {
    /// An expression followed by `;`.
    Expression(Expr),
    /// Statements between `{` and `}`.
    Block(Vec<Stmt>),
    /// `if condition { ... }`, with an optional `else` that is a block or another `if`.
    If {
        condition: Expr,
        then_branch: Box<Stmt>,
        else_branch: Option<Box<Stmt>>,
    },
    While {
        condition: Expr,
        body: Box<Stmt>,
    },
    /// `for name in iterable { ... }`.
    For {
        name: Token,
        iterable: Expr,
        /// The block's bare statements, so each iteration can run them in one
        /// environment that also holds `name`.
        body: Vec<Stmt>,
    },
    Return {
        keyword: Token,
        value: Option<Expr>,
    },
}

/// An expression node.
#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    /// A number, string, boolean, or `null`.
    Literal {
        value: LiteralValue,
        line: u32,
    },
    /// A binary operation: `left operator right`.
    Binary {
        left: Box<Expr>,
        operator: Token,
        right: Box<Expr>,
    },
    /// A unary operation: `operator right`.
    Unary {
        operator: Token,
        right: Box<Expr>,
    },
    /// A parenthesized expression.
    Grouping {
        expression: Box<Expr>,
    },
    /// A name, read from the environment.
    Variable {
        name: Token,
    },
    /// A call: `callee(arguments)`.
    Call {
        callee: Box<Expr>,
        /// The closing `)`, so errors can point at the call's line.
        paren: Token,
        arguments: Vec<Argument>,
    },
    /// A list literal: `[elements]`.
    List {
        elements: Vec<Expr>,
    },
    /// A table literal: `table [ a | b, 1 | 2 ]`.
    Table {
        /// The `table` keyword, so errors can point at the literal's line.
        keyword: Token,
        /// Column names from the header.
        columns: Vec<String>,
        /// One expression per cell, each row as long as `columns`.
        rows: Vec<Vec<Expr>>,
    },
    /// A assignment to a variable
    Assign {
        name: Token,
        value: Box<Expr>,
    },
    /// Compound assignments
    CompoundAssign {
        name: Token,
        operator: Token,
        value: Box<Expr>,
    },
    /// An anonymous function: `(params) -> body`.
    /// Named only by assigning it, e.g. `add = (a, b) -> a + b;`.
    ///
    /// Behind an `Rc` so a function value can share the node instead of copying it.
    Lambda(Rc<Lambda>),
    /// An if-then-else expression
    IfThen {
        condition: Box<Expr>,
        then_branch: Box<Expr>,
        else_branch: Box<Expr>,
    },
    Match {
        value: Box<Expr>,
        cases: Vec<Rc<Case>>,
        else_branch: Option<Box<Expr>>,
    },
    Pattern {
        operator: Option<Token>,
        body: Box<Expr>,
    },
}

/// One argument of a call: `expr`, or `name: expr` when named.
#[derive(Debug, Clone, PartialEq)]
pub struct Argument {
    /// The name before `:`, or `None` for a positional argument.
    pub name: Option<Token>,
    /// Behind an `Rc` so a row argument can keep the expression past the call
    /// without copying it.
    pub value: Rc<Expr>,
}

/// A lambda's parameters and body.
#[derive(Debug, PartialEq)]
pub struct Lambda {
    /// Parameters in order. Empty for `() -> ...`.
    pub params: Vec<Parameter>,
    pub body: LambdaBody,
}

/// One lambda parameter: `name`, or `name = default`.
#[derive(Debug, PartialEq)]
pub struct Parameter {
    pub name: Token,
    /// Evaluated at each call that leaves the parameter out.
    pub default: Option<Expr>,
}

/// What follows a lambda's `->`.
#[derive(Debug, PartialEq)]
pub enum LambdaBody {
    /// `x -> expr`, which produces `expr`.
    Expression(Box<Expr>),
    /// `x -> { ... }`, the statements of a block.
    Block(Vec<Stmt>),
}

/// The contents of a case
#[derive(Debug, PartialEq)]
pub struct Case {
    pub pattern: Box<Expr>,
    pub expression: Box<Expr>,
}

/// The value of a literal expression.
#[derive(Debug, Clone, PartialEq)]
pub enum LiteralValue {
    Int(i64),
    Float(f64),
    Str(String),
    Bool(bool),
    Null,
}

impl Expr {
    /// Every identifier written anywhere in the expression, including inside
    /// lambdas, as a variable, an assignment target, or a parameter.
    ///
    /// An over-approximation of the names it can read or write, so binding
    /// only these columns gives the same result as binding every column.
    pub fn names(&self) -> HashSet<&str> {
        let mut names = HashSet::new();
        self.collect_names(&mut names);
        names
    }

    fn collect_names<'a>(&'a self, names: &mut HashSet<&'a str>) {
        match self {
            Expr::Literal { .. } => {}
            Expr::Variable { name } => {
                names.insert(name.lexeme());
            }
            Expr::Binary { left, right, .. } => {
                left.collect_names(names);
                right.collect_names(names);
            }
            Expr::Unary { right, .. } => right.collect_names(names),
            Expr::Grouping { expression } => expression.collect_names(names),
            Expr::Call {
                callee, arguments, ..
            } => {
                callee.collect_names(names);
                for argument in arguments {
                    argument.value.collect_names(names);
                }
            }
            Expr::List { elements } => elements.iter().for_each(|e| e.collect_names(names)),
            Expr::Table { rows, .. } => rows.iter().flatten().for_each(|e| e.collect_names(names)),
            Expr::Assign { name, value } | Expr::CompoundAssign { name, value, .. } => {
                names.insert(name.lexeme());
                value.collect_names(names);
            }
            Expr::Lambda(lambda) => {
                for param in &lambda.params {
                    names.insert(param.name.lexeme());
                    if let Some(default) = &param.default {
                        default.collect_names(names);
                    }
                }
                match &lambda.body {
                    LambdaBody::Expression(expr) => expr.collect_names(names),
                    LambdaBody::Block(statements) => {
                        statements.iter().for_each(|s| s.collect_names(names))
                    }
                }
            }
            Expr::IfThen {
                condition,
                then_branch,
                else_branch,
            } => {
                condition.collect_names(names);
                then_branch.collect_names(names);
                else_branch.collect_names(names);
            }
            Expr::Match {
                value,
                cases,
                else_branch,
            } => {
                value.collect_names(names);
                for case in cases {
                    case.pattern.collect_names(names);
                    case.expression.collect_names(names);
                }
                if let Some(else_branch) = else_branch {
                    else_branch.collect_names(names);
                }
            }
            Expr::Pattern { body, .. } => {
                body.collect_names(names);
            }
        }
    }
}

impl Stmt {
    fn collect_names<'a>(&'a self, names: &mut HashSet<&'a str>) {
        match self {
            Stmt::Expression(expr) => expr.collect_names(names),
            Stmt::Block(statements) => statements.iter().for_each(|s| s.collect_names(names)),
            Stmt::If {
                condition,
                then_branch,
                else_branch,
            } => {
                condition.collect_names(names);
                then_branch.collect_names(names);
                if let Some(else_branch) = else_branch {
                    else_branch.collect_names(names);
                }
            }
            Stmt::While { condition, body } => {
                condition.collect_names(names);
                body.collect_names(names);
            }
            Stmt::For {
                name,
                iterable,
                body,
            } => {
                names.insert(name.lexeme());
                iterable.collect_names(names);
                body.iter().for_each(|s| s.collect_names(names));
            }
            Stmt::Return { value, .. } => {
                if let Some(value) = value {
                    value.collect_names(names);
                }
            }
        }
    }
}
