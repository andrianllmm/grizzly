//! Prints the syntax tree for `--parse`.

use crate::ast::{Expr, LambdaBody, LiteralValue, Stmt};

/// Renders a statement. An expression statement prints as its expression.
pub fn print_stmt(stmt: &Stmt) -> String {
    match stmt {
        Stmt::Expression(expr) => print(expr),
        Stmt::Block(statements) => print_block(statements),
        Stmt::If {
            condition,
            then_branch,
            else_branch,
        } => match else_branch {
            Some(else_branch) => format!(
                "(if {} {} {})",
                print(condition),
                print_stmt(then_branch),
                print_stmt(else_branch)
            ),
            None => format!("(if {} {})", print(condition), print_stmt(then_branch)),
        },
        Stmt::While { condition, body } => {
            format!("(while {} {})", print(condition), print_stmt(body))
        }
        Stmt::For {
            name,
            iterable,
            body,
        } => format!(
            "(for {} {} {})",
            name.lexeme(),
            print(iterable),
            print_block(body)
        ),
        Stmt::Return { value, .. } => match value {
            Some(ex) => format!("(return {})", print(ex)),
            None => "(return)".to_string(),
        },
    }
}

/// Renders a block as `(block <stmt>...)`, or `(block)` when empty.
///
/// Shared by block statements and lambda block bodies, so both print the same way.
fn print_block(statements: &[Stmt]) -> String {
    let mut parts = vec!["block".to_string()];
    parts.extend(statements.iter().map(print_stmt));
    format!("({})", parts.join(" "))
}

/// Renders the tree in parenthesized prefix form, e.g. `(+ 1 2)`.
pub fn print(expr: &Expr) -> String {
    match expr {
        Expr::Binary {
            left,
            operator,
            right,
        } => {
            format!("({} {} {})", operator.lexeme(), print(left), print(right))
        }
        Expr::Unary { operator, right } => {
            format!("({} {})", operator.lexeme(), print(right))
        }
        Expr::Grouping { expression } => {
            format!("(group {})", print(expression))
        }
        Expr::Variable { name } => name.lexeme().to_string(),
        Expr::Call {
            callee, arguments, ..
        } => {
            let mut parts = vec![print(callee)];
            // A named argument prints as `(named bonus <expr>)`.
            parts.extend(arguments.iter().map(|argument| match &argument.name {
                Some(name) => format!("(named {} {})", name.lexeme(), print(&argument.value)),
                None => print(&argument.value),
            }));
            format!("(call {})", parts.join(" "))
        }
        // `(list 1 2 3)`, or `(list)` when empty.
        Expr::List { elements } => {
            let mut parts = vec!["list".to_string()];
            parts.extend(elements.iter().map(print));
            format!("({})", parts.join(" "))
        }
        // `(table (name dept) ("Ana" "eng"))`: the header, then one group per row.
        Expr::Table { columns, rows, .. } => {
            let group = |parts: Vec<String>| format!("({})", parts.join(" "));
            let mut parts = vec!["table".to_string()];
            parts.push(group(columns.clone()));
            parts.extend(
                rows.iter()
                    .map(|row| group(row.iter().map(print).collect())),
            );
            format!("({})", parts.join(" "))
        }
        Expr::Literal { value, .. } => match value {
            // Quoted so strings can't be mistaken for identifiers.
            LiteralValue::Str(s) => format!("\"{}\"", s.escape_debug()),
            // Debug keeps the `.0` on whole floats, so `1.0` doesn't print as `1`.
            LiteralValue::Float(n) => format!("{:?}", n),
            LiteralValue::Int(n) => n.to_string(),
            LiteralValue::Bool(b) => b.to_string(),
            LiteralValue::Null => "null".to_string(),
        },
        Expr::Assign { name, value } => {
            format!("(= {} {})", name.lexeme(), print(value))
        }
        Expr::CompoundAssign {
            name,
            operator,
            value,
        } => {
            format!("({} {} {})", operator.lexeme(), name.lexeme(), print(value))
        }
        // `(lambda (a b) body)`. Parameters are grouped in their own list,
        // so `()` marks a lambda with none.
        Expr::Lambda(lambda) => {
            // A parameter with a default prints as `(= b 1)`.
            let params: Vec<String> = lambda
                .params
                .iter()
                .map(|p| match &p.default {
                    Some(default) => format!("(= {} {})", p.name.lexeme(), print(default)),
                    None => p.name.lexeme().to_string(),
                })
                .collect();
            let body = match &lambda.body {
                LambdaBody::Expression(expr) => print(expr),
                LambdaBody::Block(statements) => print_block(statements),
            };
            format!("(lambda ({}) {})", params.join(" "), body)
        }
        Expr::IfThen {
            condition,
            then_branch,
            else_branch,
        } => {
            format!(
                "(if {} {} {})",
                print(condition),
                print(then_branch),
                print(else_branch)
            )
        }
        Expr::Match {
            keyword: _,
            value,
            cases,
            else_branch,
        } => {
            let cases: Vec<String> = cases
                .iter()
                .map(|case| {
                    format!(
                        "(case {} {})",
                        print(&case.pattern),
                        print(&case.expression)
                    )
                })
                .collect();

            match else_branch {
                Some(expression) => format!(
                    "(match {} {} (else {}))",
                    print(value),
                    cases.join(" "),
                    print(expression)
                ),
                None => format!("(match {} {})", print(value), cases.join(" ")),
            }
        }
        Expr::Pattern { operator, body } => {
            if let Some(op) = operator {
                format!("{} {}", op.lexeme(), print(body))
            } else {
                format!("== {}", print(body))
            }
        }
    }
}
