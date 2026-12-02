//! Recursive descent parser that turns tokens into a syntax tree.
//!
//! Each rule method follows its rule from the grammar in the README.

use crate::ast::{
    Argument, Case, Expr, Lambda, LambdaBody, LiteralValue, Parameter, Pattern, Program, Stmt,
};
use crate::token::{Token, TokenType};
use std::fmt::{self, Display, Formatter};
use std::mem::discriminant;
use std::rc::Rc;

/// A syntax error encountered while parsing.
pub struct ParseError {
    pub line: u32,
    pub kind: ParseErrorKind,
    /// Lexeme of the token where parsing failed, or `None` at end of file.
    pub found: Option<String>,
}

/// What went wrong while parsing.
pub enum ParseErrorKind {
    /// An expression isn't followed by `;`.
    MissingTerminator,
    /// A `(` has no matching `)`.
    UnclosedParen,
    /// A `[` has no matching `]`.
    UnclosedBracket,
    /// A `{` is missing where a block must start, e.g. after an `if` condition.
    MissingBrace,
    /// A `{` has no matching `}`.
    UnclosedBrace,
    /// A token that can't start an expression, e.g. `*` or `;`.
    UnexpectedToken,
    /// An invalid assignment operation
    InvalidAssignTarget,
    /// A lambda parameter that isn't an identifier, e.g. `(1) -> 1`.
    MissingParameter,
    /// A `for` without a loop variable, e.g. `for 1 in xs { }`.
    MissingLoopVariable,
    /// A `for` loop variable not followed by `in`.
    MissingIn,
    /// An ifthen expression without a then keyword
    MissingThen,
    /// An ifthen expression is missing an else component
    MissingRequiredElse,
    /// Missing `=>` for a match expression
    MissingMatchArrow,
    /// A return located outside of a lambda body
    InvalidReturnLoc,
    /// A positional argument after a named one, e.g. `f(a: 1, 2)`.
    PositionalAfterNamed,
    /// A parameter without a default after one with, e.g. `(a = 1, b) -> a`.
    RequiredAfterOptional,
    /// A `table` not followed by `[`.
    MissingTableBracket,
    /// A table header entry that isn't an identifier, e.g. `table [ 1 | 2 ]`.
    MissingColumnName,
    /// A table header that repeats a name, e.g. `table [ a | a ]`.
    DuplicateColumn(String),
    /// A table row with a different number of cells than the header.
    RaggedRow { expected: usize, found: usize },
}

impl Display for ParseError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "Error at line {}: ", self.line)?;
        match &self.kind {
            ParseErrorKind::MissingTerminator => f.write_str("Missing ';'"),
            ParseErrorKind::UnclosedParen => f.write_str("Missing ')'"),
            ParseErrorKind::UnclosedBracket => f.write_str("Missing ']'"),
            ParseErrorKind::MissingBrace => f.write_str("Missing '{'"),
            ParseErrorKind::UnclosedBrace => f.write_str("Missing '}'"),
            ParseErrorKind::UnexpectedToken => f.write_str("Missing expression"),
            ParseErrorKind::InvalidAssignTarget => f.write_str("Invalid assignment target"),
            ParseErrorKind::MissingParameter => f.write_str("Missing parameter name"),
            ParseErrorKind::MissingLoopVariable => f.write_str("Missing loop variable"),
            ParseErrorKind::MissingIn => f.write_str("Missing 'in'"),
            ParseErrorKind::MissingThen => f.write_str("Missing 'then'"),
            ParseErrorKind::MissingRequiredElse => f.write_str("Missing 'else'"),
            ParseErrorKind::MissingMatchArrow => f.write_str("Missing '=>'"),
            ParseErrorKind::InvalidReturnLoc => f.write_str("Can't return from top level"),
            ParseErrorKind::MissingTableBracket => f.write_str("Missing '['"),
            ParseErrorKind::MissingColumnName => f.write_str("Missing column name"),
            ParseErrorKind::DuplicateColumn(name) => write!(f, "Duplicate column '{}'", name),
            ParseErrorKind::RaggedRow { expected, found } => {
                write!(f, "Expected {} cells but got {}.", expected, found)
            }
            ParseErrorKind::PositionalAfterNamed => {
                f.write_str("Positional argument after named one")
            }
            ParseErrorKind::RequiredAfterOptional => {
                f.write_str("Required parameter after optional one")
            }
        }?;
        match &self.found {
            Some(lexeme) => write!(f, " at '{}'", lexeme),
            None => f.write_str(" at end"),
        }
    }
}

/// Parses the scanner's tokens, which must end with `Eof`.
pub struct Parser {
    tokens: Vec<Token>,
    errors: Vec<ParseError>,
    current: usize,
    lambda_depth: usize,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Parser {
        Parser {
            tokens,
            errors: Vec::new(),
            current: 0,
            lambda_depth: 0,
        }
    }

    /// `program → statement* EOF`
    ///
    /// Parses each statement into one `Program` root.
    ///
    /// On a syntax error, skips to the next statement boundary and keeps going,
    /// so every error in the source is reported at once.
    /// Consumes the parser, so the tree is handed over without a copy.
    pub fn parse(mut self) -> Result<Program, Vec<ParseError>> {
        let mut statements = Vec::new();
        while !self.is_at_end() {
            match self.statement() {
                Ok(stmt) => statements.push(stmt),
                Err(error) => {
                    self.errors.push(error);
                    self.synchronize();
                }
            }
        }

        if self.errors.is_empty() {
            Ok(Program { statements })
        } else {
            Err(self.errors)
        }
    }

    /// `statement → exprStmt | ifStmt | whileStmt | forStmt | returnStmt | block`
    fn statement(&mut self) -> Result<Stmt, ParseError> {
        if self.match_token(&[TokenType::If]).is_some() {
            return self.if_stmt();
        }
        if self.match_token(&[TokenType::LBrace]).is_some() {
            return Ok(Stmt::Block(self.block()?));
        }
        if self.match_token(&[TokenType::While]).is_some() {
            return self.while_stmt();
        }
        if self.match_token(&[TokenType::For]).is_some() {
            return self.for_stmt();
        }
        if let Some(token) = self.match_token(&[TokenType::Return]) {
            return self.return_stmt(token);
        }
        self.expr_stmt()
    }

    /// `ifStmt → "if" expression block ( "else" ( ifStmt | block ) )?`,
    /// with the `if` already consumed.
    ///
    /// Branches must be blocks, so there is no dangling `else`.
    fn if_stmt(&mut self) -> Result<Stmt, ParseError> {
        let condition = self.expression()?;
        let then_branch = self.required_block()?;

        let else_branch = if self.match_token(&[TokenType::Else]).is_some() {
            if self.match_token(&[TokenType::If]).is_some() {
                Some(Box::new(self.if_stmt()?))
            } else {
                Some(Box::new(self.required_block()?))
            }
        } else {
            None
        };

        Ok(Stmt::If {
            condition,
            then_branch: Box::new(then_branch),
            else_branch,
        })
    }

    /// `whileStmt → "while" expression block`,
    /// with the while already consumed.
    fn while_stmt(&mut self) -> Result<Stmt, ParseError> {
        let condition = self.expression()?;
        let body = self.required_block()?;

        Ok(Stmt::While {
            condition,
            body: Box::new(body),
        })
    }

    /// `forStmt → "for" IDENTIFIER "in" expression block`,
    /// with the `for` already consumed.
    fn for_stmt(&mut self) -> Result<Stmt, ParseError> {
        let name = self.consume(&TokenType::Identifier, ParseErrorKind::MissingLoopVariable)?;
        self.consume(&TokenType::In, ParseErrorKind::MissingIn)?;
        let iterable = self.expression()?;
        self.consume(&TokenType::LBrace, ParseErrorKind::MissingBrace)?;
        let body = self.block()?;

        Ok(Stmt::For {
            name,
            iterable,
            body,
        })
    }

    /// `returnStmt → "return" expression? ";"`,
    /// with the return already consumed and the statement terminated
    fn return_stmt(&mut self, token: Token) -> Result<Stmt, ParseError> {
        if self.lambda_depth == 0 {
            return Err(self.error(ParseErrorKind::InvalidReturnLoc));
        }

        if self.check(&TokenType::Terminator) {
            self.consume(&TokenType::Terminator, ParseErrorKind::MissingTerminator)?;
            Ok(Stmt::Return {
                keyword: token,
                value: None,
            })
        } else {
            let expr = self.expression()?;
            self.consume(&TokenType::Terminator, ParseErrorKind::MissingTerminator)?;
            Ok(Stmt::Return {
                keyword: token,
                value: Some(expr),
            })
        }
    }

    /// A block where the grammar requires one, so a missing `{` is an error.
    fn required_block(&mut self) -> Result<Stmt, ParseError> {
        self.consume(&TokenType::LBrace, ParseErrorKind::MissingBrace)?;
        Ok(Stmt::Block(self.block()?))
    }

    /// `block → "{" statement* "}"`, with the `{` already consumed.
    ///
    /// Returns the bare statements, so each caller wraps them in what it needs:
    /// a `Stmt::Block`, or a lambda's `LambdaBody::Block`.
    ///
    /// Recovers from errors inside the block, so its `}` still closes it
    /// instead of being reported as a stray token.
    fn block(&mut self) -> Result<Vec<Stmt>, ParseError> {
        let mut statements = Vec::new();
        while !self.check(&TokenType::RBrace) && !self.is_at_end() {
            match self.statement() {
                Ok(stmt) => statements.push(stmt),
                Err(error) => {
                    self.errors.push(error);
                    // Already at the closing `}`: let the loop end the block.
                    if !self.check(&TokenType::RBrace) {
                        self.synchronize();
                    }
                }
            }
        }
        self.consume(&TokenType::RBrace, ParseErrorKind::UnclosedBrace)?;
        Ok(statements)
    }

    /// `exprStmt → expression ";"`
    fn expr_stmt(&mut self) -> Result<Stmt, ParseError> {
        let expr = self.expression()?;
        self.consume(&TokenType::Terminator, ParseErrorKind::MissingTerminator)?;
        Ok(Stmt::Expression(expr))
    }

    /// Discards tokens until a statement boundary: after a `;`,
    /// or before a `}` or a statement keyword.
    ///
    /// Always consumes at least one token, so recovery can't loop
    /// on the token that caused the error.
    fn synchronize(&mut self) {
        while !self.is_at_end() {
            if matches!(self.advance().token_type(), TokenType::Terminator) {
                return;
            }
            if matches!(
                self.peek().token_type(),
                TokenType::RBrace
                    | TokenType::If
                    | TokenType::While
                    | TokenType::For
                    | TokenType::Match
                    | TokenType::Return
            ) {
                return;
            }
        }
    }

    /// `expression → assignment`
    fn expression(&mut self) -> Result<Expr, ParseError> {
        self.assignment()
    }

    /// `assignment → IDENTIFIER ( "=" | "+=" | "-=" | "*=" | "/=" | "|=" ) assignment
    /// | lambda | pipe | ifthen`
    fn assignment(&mut self) -> Result<Expr, ParseError> {
        // Checked before `pipe`, which would otherwise read a lambda's
        // parameters as a variable or grouping and then trip on the `->`.
        if self.is_lambda_start() {
            return self.lambda();
        }

        // Checked before `pipe` like `lambda``,
        // since `if`` can't start a `pipe``.
        if self.match_token(&[TokenType::If]).is_some() {
            return self.if_then();
        }

        // The `match` token is not consumed here to
        // allow for line tracking in the event of an error
        if self.check(&TokenType::Match) {
            return self.match_expr();
        }

        // parse the left side first
        let mut expr = self.pipe()?;

        while self.mul_check(&[
            TokenType::Assign,
            TokenType::AddAssign,
            TokenType::SubAssign,
            TokenType::MulAssign,
            TokenType::DivAssign,
            TokenType::PipeAssign,
        ]) {
            let op_token = self.peek().clone();
            // Moves the target out instead of copying it. `expr` is reassigned below.
            let Expr::Variable { name: name_token } = expr else {
                return Err(self.error(ParseErrorKind::InvalidAssignTarget));
            };
            self.advance();
            let right = self.assignment()?;
            expr = match op_token.token_type() {
                TokenType::Assign => Expr::Assign {
                    name: name_token,
                    value: Box::new(right),
                },
                // valid token types are filtered in mul_check. only compound assignments are present here
                _ => Expr::CompoundAssign {
                    name: name_token,
                    operator: op_token,
                    value: Box::new(right),
                },
            }
        }

        Ok(expr)
    }

    /// Whether the upcoming tokens start a lambda: `IDENTIFIER "->"`,
    /// or a parenthesized list whose matching `)` is followed by `->`.
    ///
    /// Looks past the whole `( ... )`, so a malformed parameter list like
    /// `(1) -> 1` is still parsed as a lambda and reported as one.
    fn is_lambda_start(&self) -> bool {
        match self.peek().token_type() {
            TokenType::Identifier => self.is_arrow_at(self.current + 1),
            TokenType::LParen => {
                // Track nesting so a `)` inside the list, e.g. in `(f(a)) -> 1`,
                // isn't mistaken for the one that closes it.
                let mut depth = 0;
                for (i, token) in self.tokens.iter().enumerate().skip(self.current) {
                    match token.token_type() {
                        TokenType::LParen => depth += 1,
                        TokenType::RParen => {
                            depth -= 1;
                            if depth == 0 {
                                return self.is_arrow_at(i + 1);
                            }
                        }
                        // Unclosed `(`: not a lambda. Let grouping report the missing `)`.
                        TokenType::Eof => return false,
                        _ => {}
                    }
                }
                false
            }
            _ => false,
        }
    }

    /// Whether the token at `index` is `->`.
    fn is_arrow_at(&self, index: usize) -> bool {
        self.tokens
            .get(index)
            .is_some_and(|t| matches!(t.token_type(), TokenType::LambdaArrow))
    }

    /// `lambda → ( IDENTIFIER | "(" parameters? ")" ) "->" ( expression | block )`
    ///
    /// Only called after `is_lambda_start`, so the parameters and `->` are known to be there
    /// unless the parameter list itself is malformed.
    fn lambda(&mut self) -> Result<Expr, ParseError> {
        // `(a, b) -> ...` or the paren-less single-parameter form `x -> ...`.
        let params = if self.match_token(&[TokenType::LParen]).is_some() {
            self.parameters()?
        } else {
            let name = self.consume(&TokenType::Identifier, ParseErrorKind::MissingParameter)?;
            vec![Parameter {
                name,
                default: None,
            }]
        };
        self.consume(&TokenType::LambdaArrow, ParseErrorKind::UnexpectedToken)?;

        // A `{` right after `->` always starts a block body. Otherwise the body is
        // a full expression, so it extends as far right as possible:
        // `x -> x + 1` is `x -> (x + 1)`, not `(x -> x) + 1`.
        self.lambda_depth += 1;
        let body = if self.match_token(&[TokenType::LBrace]).is_some() {
            LambdaBody::Block(self.block()?)
        } else {
            LambdaBody::Expression(Box::new(self.expression()?))
        };
        self.lambda_depth -= 1;
        Ok(Expr::Lambda(Rc::new(Lambda { params, body })))
    }

    /// `parameters → parameter ( "," parameter )*`, then the closing `)`,
    /// with the `(` already consumed.
    ///
    /// `parameter → IDENTIFIER ( "=" expression )?`. Once one parameter has a
    /// default, every later one must too.
    fn parameters(&mut self) -> Result<Vec<Parameter>, ParseError> {
        let mut params: Vec<Parameter> = Vec::new();
        // `()` takes no parameters. Otherwise every `,` must be followed by a
        // name, so a trailing comma like `(a, )` is an error.
        if !self.check(&TokenType::RParen) {
            loop {
                let name =
                    self.consume(&TokenType::Identifier, ParseErrorKind::MissingParameter)?;
                let default = if self.match_token(&[TokenType::Assign]).is_some() {
                    Some(self.expression()?)
                } else {
                    None
                };
                let after_optional = params.last().is_some_and(|p| p.default.is_some());
                if after_optional && default.is_none() {
                    return Err(ParseError {
                        line: name.line(),
                        kind: ParseErrorKind::RequiredAfterOptional,
                        found: Some(name.lexeme().to_string()),
                    });
                }
                params.push(Parameter { name, default });
                if self.match_token(&[TokenType::Comma]).is_none() {
                    break;
                }
            }
        }
        self.consume(&TokenType::RParen, ParseErrorKind::UnclosedParen)?;
        Ok(params)
    }

    /// `ifthen → "if" expression "then" expression "else" expression`
    /// with the "if" already consumed
    fn if_then(&mut self) -> Result<Expr, ParseError> {
        let condition = Box::new(self.expression()?);
        self.consume(&TokenType::Then, ParseErrorKind::MissingThen)?;
        let then_branch = Box::new(self.expression()?);
        self.consume(&TokenType::Else, ParseErrorKind::MissingRequiredElse)?;
        let else_branch = Box::new(self.expression()?);

        Ok(Expr::IfThen {
            condition,
            then_branch,
            else_branch,
        })
    }

    /// matchExpr → "match" expression "{" ( "case" pattern "=>" expression )* ( "else" "=>" expression )? "}"
    fn match_expr(&mut self) -> Result<Expr, ParseError> {
        let keyword = self.consume(&TokenType::Match, ParseErrorKind::UnexpectedToken)?;
        let value = Box::new(self.expression()?);
        self.consume(&TokenType::LBrace, ParseErrorKind::MissingBrace)?;

        let mut cases = Vec::new();
        while self.match_token(&[TokenType::Case]).is_some() {
            let pattern = self.pattern()?;
            self.consume(&TokenType::MatchArrow, ParseErrorKind::MissingMatchArrow)?;
            let expression = Box::new(self.expression()?);
            cases.push(Rc::new(Case {
                pattern,
                expression,
            }));
        }

        let else_branch = if self.match_token(&[TokenType::Else]).is_some() {
            self.consume(&TokenType::MatchArrow, ParseErrorKind::MissingMatchArrow)?;
            Some(Box::new(self.expression()?))
        } else {
            None
        };

        self.consume(&TokenType::RBrace, ParseErrorKind::UnclosedBrace)?;

        Ok(Expr::Match {
            keyword,
            value,
            cases,
            else_branch,
        })
    }

    /// pattern → ( "==" | "!=" | "<" | "<=" | ">" | ">=")? term
    fn pattern(&mut self) -> Result<Pattern, ParseError> {
        let operator = self.match_token(&[
            TokenType::Equals,
            TokenType::NotEquals,
            TokenType::Less,
            TokenType::LessEquals,
            TokenType::More,
            TokenType::MoreEquals,
        ]);

        let body = Box::new(self.term()?);
        Ok(Pattern { operator, body })
    }

    /// `pipe → logicOr ( "|>" logicOr )*`
    fn pipe(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.logic_or()?;

        while let Some(operator) = self.match_token(&[TokenType::Pipe]) {
            let right = self.logic_or()?;
            expr = Expr::Binary {
                left: Box::new(expr),
                operator,
                right: Box::new(right),
            };
        }

        Ok(expr)
    }

    /// `logicOr → logicAnd ( "or" logicAnd )*`
    fn logic_or(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.logic_and()?;

        while let Some(operator) = self.match_token(&[TokenType::Or]) {
            let right = self.logic_and()?;
            expr = Expr::Binary {
                left: Box::new(expr),
                operator,
                right: Box::new(right),
            };
        }

        Ok(expr)
    }

    /// `logicAnd → logicNot ( "and" logicNot )*`
    fn logic_and(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.logic_not()?;

        while let Some(operator) = self.match_token(&[TokenType::And]) {
            let right = self.logic_not()?;
            expr = Expr::Binary {
                left: Box::new(expr),
                operator,
                right: Box::new(right),
            };
        }

        Ok(expr)
    }

    /// `logicNot → "not" logicNot | comparison`
    fn logic_not(&mut self) -> Result<Expr, ParseError> {
        if let Some(operator) = self.match_token(&[TokenType::Not]) {
            let right = self.logic_not()?;
            let expr = Expr::Unary {
                operator,
                right: Box::new(right),
            };
            Ok(expr)
        } else {
            self.comparison()
        }
    }

    /// `comparison → term ( ( "==" | "!=" | "<" | "<=" | ">" | ">=" ) term )?`
    fn comparison(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.term()?;

        // `if`, not `while`: comparisons don't chain, so `1 < 2 < 3` is a syntax error.
        if let Some(operator) = self.match_token(&[
            TokenType::Equals,
            TokenType::NotEquals,
            TokenType::Less,
            TokenType::LessEquals,
            TokenType::More,
            TokenType::MoreEquals,
        ]) {
            let right = self.term()?;
            expr = Expr::Binary {
                left: Box::new(expr),
                operator,
                right: Box::new(right),
            };
        }

        Ok(expr)
    }

    /// `term → factor ( ( "+" | "-" | "++" ) factor )*`
    fn term(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.factor()?;

        while let Some(operator) =
            self.match_token(&[TokenType::Add, TokenType::Subtract, TokenType::StringConcat])
        {
            let right = self.factor()?;
            expr = Expr::Binary {
                left: Box::new(expr),
                operator,
                right: Box::new(right),
            };
        }

        Ok(expr)
    }

    /// `factor → unary ( ( "*" | "/" | "%" ) unary )*`
    fn factor(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.unary()?;

        while let Some(operator) =
            self.match_token(&[TokenType::Multiply, TokenType::Divide, TokenType::Modulo])
        {
            let right = self.unary()?;
            expr = Expr::Binary {
                left: Box::new(expr),
                operator,
                right: Box::new(right),
            };
        }

        Ok(expr)
    }

    /// `unary → "-" unary | exponent`
    fn unary(&mut self) -> Result<Expr, ParseError> {
        if let Some(operator) = self.match_token(&[TokenType::Subtract]) {
            let right = self.unary()?;
            let expr = Expr::Unary {
                operator,
                right: Box::new(right),
            };
            Ok(expr)
        } else {
            self.exponent()
        }
    }

    /// `exponent → call ( "^" unary )?`
    fn exponent(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.call()?;

        if let Some(operator) = self.match_token(&[TokenType::Exponent]) {
            // `unary` rather than `exponent`, so the right operand can be negative, e.g. `2 ^ -1`.
            let right = self.unary()?;
            expr = Expr::Binary {
                left: Box::new(expr),
                operator,
                right: Box::new(right),
            };
        }

        Ok(expr)
    }

    /// `call → primary ( "(" arguments? ")" )*`
    fn call(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.primary()?;

        while self.match_token(&[TokenType::LParen]).is_some() {
            expr = self.finish_call(expr)?;
        }

        Ok(expr)
    }

    /// `arguments → argument ( "," argument )*`, then the closing `)`,
    /// with the `(` already consumed.
    ///
    /// Like `exprList`, a trailing comma is an error. Named arguments come
    /// after every positional one.
    fn finish_call(&mut self, callee: Expr) -> Result<Expr, ParseError> {
        let mut arguments: Vec<Argument> = Vec::new();
        if !self.check(&TokenType::RParen) {
            loop {
                // A trailing `,` falls through to `Missing expression`, as anywhere else.
                let after_named = arguments.last().is_some_and(|a| a.name.is_some());
                if after_named && !self.is_named_argument_start() && !self.check(&TokenType::RParen)
                {
                    return Err(self.error(ParseErrorKind::PositionalAfterNamed));
                }
                arguments.push(self.argument()?);
                if self.match_token(&[TokenType::Comma]).is_none() {
                    break;
                }
            }
        }
        let paren = self.consume(&TokenType::RParen, ParseErrorKind::UnclosedParen)?;
        Ok(Expr::Call {
            callee: Box::new(callee),
            paren,
            arguments,
        })
    }

    /// `argument → ( IDENTIFIER ":" )? expression`
    fn argument(&mut self) -> Result<Argument, ParseError> {
        let name = if self.is_named_argument_start() {
            let name = self.advance().clone();
            self.advance();
            Some(name)
        } else {
            None
        };
        let value = Rc::new(self.expression()?);
        Ok(Argument { name, value })
    }

    /// Whether the next tokens are `IDENTIFIER ":"`. No expression starts that
    /// way, so one token of lookahead past the name tells the two apart.
    fn is_named_argument_start(&self) -> bool {
        self.check(&TokenType::Identifier)
            && self
                .tokens
                .get(self.current + 1)
                .is_some_and(|t| matches!(t.token_type(), TokenType::Colon))
    }

    /// `exprList → expression ( "," expression )*`, then the `close` token,
    /// which is returned so errors can point at it.
    ///
    /// Used by list elements. `close` right away means an
    /// empty list. Otherwise every `,` must be followed by an expression, so a
    /// trailing comma like `[1, ]` is an error.
    fn expr_list(
        &mut self,
        close: TokenType,
        unclosed: ParseErrorKind,
    ) -> Result<(Vec<Expr>, Token), ParseError> {
        let mut exprs = Vec::new();
        if !self.check(&close) {
            loop {
                exprs.push(self.expression()?);
                if self.match_token(&[TokenType::Comma]).is_none() {
                    break;
                }
            }
        }

        let close = self.consume(&close, unclosed)?;
        Ok((exprs, close))
    }

    /// `primary → INTEGER | FLOAT | STRING | "true" | "false" | "null"
    /// | IDENTIFIER | "(" expression ")" | "[" exprList? "]" | table`
    fn primary(&mut self) -> Result<Expr, ParseError> {
        let token = self.peek().clone();

        if let TokenType::String(_) = token.token_type() {
            self.advance();
            return self.parse_interpolated_string(token);
        }

        let value = match token.token_type() {
            TokenType::Integer(n) => Some(LiteralValue::Int(*n)),
            TokenType::Float(n) => Some(LiteralValue::Float(*n)),
            TokenType::String(s) => Some(LiteralValue::Str(s.clone())),
            TokenType::True => Some(LiteralValue::Bool(true)),
            TokenType::False => Some(LiteralValue::Bool(false)),
            TokenType::Null => Some(LiteralValue::Null),
            _ => None,
        };

        if let Some(value) = value {
            self.advance();
            return Ok(Expr::Literal {
                value,
                line: token.line(),
            });
        }

        if self.check(&TokenType::Identifier) {
            self.advance();
            return Ok(Expr::Variable { name: token });
        }

        if self.check(&TokenType::LParen) {
            self.advance();
            let expr = self.expression()?;
            self.consume(&TokenType::RParen, ParseErrorKind::UnclosedParen)?;
            return Ok(Expr::Grouping {
                expression: Box::new(expr),
            });
        }

        if self.check(&TokenType::Table) {
            self.advance();
            return self.table(token);
        }

        if self.check(&TokenType::LBracket) {
            self.advance();
            let (elements, _) =
                self.expr_list(TokenType::RBracket, ParseErrorKind::UnclosedBracket)?;
            return Ok(Expr::List { elements });
        }

        Err(self.error(ParseErrorKind::UnexpectedToken))
    }

    /// Check a string for interpolations
    fn parse_interpolated_string(&mut self, first_chunk: Token) -> Result<Expr, ParseError> {
        let line = first_chunk.line();
        let mut result = string_chunk_expr(first_chunk);

        while self.match_token(&[TokenType::InterpolationStart]).is_some() {
            // Stops at InterpolationEnd because that marker is not an expression operator.
            let embedded = self.expression()?;
            self.consume(&TokenType::InterpolationEnd, ParseErrorKind::UnclosedBrace)?;

            let callee = Expr::Variable {
                name: Token::new(TokenType::Identifier, "to_string", line),
            };
            let converted = Expr::Call {
                callee: Box::new(callee),
                paren: Token::new(TokenType::RParen, ")", line),
                arguments: vec![Argument {
                    name: None,
                    value: Rc::new(embedded),
                }],
            };

            result = concat_expr(result, converted, line);

            let next_chunk = self.consume(
                &TokenType::String(String::new()),
                ParseErrorKind::UnexpectedToken,
            )?;
            result = concat_expr(result, string_chunk_expr(next_chunk), line);
        }

        Ok(result)
    }

    /// `table → "table" "[" header ( "," row )* "]"`, with `table` already consumed.
    ///
    /// `header → IDENTIFIER ( "|" IDENTIFIER )*` and `row → expression ( "|" expression )*`,
    /// every row as long as the header. A trailing `,` is an error, like in a list.
    fn table(&mut self, keyword: Token) -> Result<Expr, ParseError> {
        self.consume(&TokenType::LBracket, ParseErrorKind::MissingTableBracket)?;

        let mut columns: Vec<String> = Vec::new();
        loop {
            if !self.check(&TokenType::Identifier) {
                return Err(self.error(ParseErrorKind::MissingColumnName));
            }
            let name = self.peek().lexeme().to_string();
            if columns.contains(&name) {
                return Err(self.error(ParseErrorKind::DuplicateColumn(name)));
            }
            self.advance();
            columns.push(name);
            if self.match_token(&[TokenType::Bar]).is_none() {
                break;
            }
        }

        let mut rows = Vec::new();
        while self.match_token(&[TokenType::Comma]).is_some() {
            let mut row = vec![self.expression()?];
            while self.match_token(&[TokenType::Bar]).is_some() {
                row.push(self.expression()?);
            }
            if row.len() != columns.len() {
                return Err(self.error(ParseErrorKind::RaggedRow {
                    expected: columns.len(),
                    found: row.len(),
                }));
            }
            rows.push(row);
        }

        self.consume(&TokenType::RBracket, ParseErrorKind::UnclosedBracket)?;
        Ok(Expr::Table {
            keyword,
            columns,
            rows,
        })
    }

    /// Returns the current token without consuming it.
    fn peek(&self) -> &Token {
        &self.tokens[self.current]
    }

    /// Consumes and returns the current token.
    ///
    /// Stays on EOF so `peek` never goes out of bounds.
    fn advance(&mut self) -> &Token {
        let token = &self.tokens[self.current];
        if !self.is_at_end() {
            self.current += 1;
        }
        token
    }

    /// Returns `true` if the current token is of type `token_type`.
    ///
    /// Compares only the variant, so a payload like the `0` in `Integer(0)` is ignored.
    fn check(&self, token_type: &TokenType) -> bool {
        if self.is_at_end() {
            return false;
        }
        discriminant(self.peek().token_type()) == discriminant(token_type)
    }

    /// Returns `true` if the current token is of one of `token_types`.
    ///
    /// Compares only the variant, so a payload like the `0` in `Integer(0)` is ignored.
    fn mul_check(&self, token_types: &[TokenType]) -> bool {
        let mut is_present = false;
        for token_type in token_types {
            if discriminant(self.peek().token_type()) == discriminant(token_type) {
                is_present = true;
                break;
            }
        }
        is_present
    }

    /// Consumes and returns the current token if it's one of `token_types`.
    fn match_token(&mut self, token_types: &[TokenType]) -> Option<Token> {
        for token_type in token_types {
            if self.check(token_type) {
                return Some(self.advance().clone());
            }
        }
        None
    }

    /// Consumes and returns the current token if it's of type `token_type`,
    /// or returns a syntax error of the given kind.
    fn consume(
        &mut self,
        token_type: &TokenType,
        kind: ParseErrorKind,
    ) -> Result<Token, ParseError> {
        if self.check(token_type) {
            Ok(self.advance().clone())
        } else {
            Err(self.error(kind))
        }
    }

    /// Returns `true` once `current` has reached the EOF token.
    fn is_at_end(&self) -> bool {
        matches!(self.peek().token_type(), TokenType::Eof)
    }

    /// Builds a syntax error pointing at the current token.
    fn error(&self, kind: ParseErrorKind) -> ParseError {
        let token = self.peek();
        let found = match token.token_type() {
            TokenType::Eof => None,
            _ => Some(token.lexeme().to_string()),
        };

        ParseError {
            line: token.line(),
            kind,
            found,
        }
    }
}

// Helper function for getting a string chunk.
// Mostly used to get chunks for string interpolation.
fn string_chunk_expr(token: Token) -> Expr {
    let line = token.line();
    let TokenType::String(text) = token.token_type().clone() else {
        unreachable!("expected a string chunk");
    };

    Expr::Literal {
        value: LiteralValue::Str(text),
        line,
    }
}

// Helper function for adding string concatenation for string interpolation
fn concat_expr(left: Expr, right: Expr, line: u32) -> Expr {
    Expr::Binary {
        left: Box::new(left),
        operator: Token::new(TokenType::StringConcat, "++", line),
        right: Box::new(right),
    }
}
