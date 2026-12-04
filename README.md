<div align="center">
  <h1>Grizzly</h1>
  <img src="assets/logo.gif" alt="Grizzly logo" width="120">
  <p>A small language for transforming tabular data.</p>
  <p>
    <a href="https://grizzly.andrianllmm.dev">Website</a> ·
    <a href="https://grizzly.andrianllmm.dev/docs/">Docs</a> ·
    <a href="https://grizzly.andrianllmm.dev/playground/">Playground</a> ·
    <a href="https://grizzly.andrianllmm.dev/docs/#jupyter-kernel">Jupyter</a> ·
    <a href="https://marketplace.visualstudio.com/items?itemName=andrianllmm.grizzly">VS Code extension</a>
  </p>
</div>

## Creators

- Andrian Lloyd Maagma ([@andrianllmm](https://github.com/andrianllmm))
- Julian Hanns Medalla ([@jtmedalla](https://github.com/jtmedalla))

## Overview

Grizzly is a small language for transforming tables. It's for data analysts and engineers who would otherwise do the same repetitive work in a general-purpose language or SQL. Tables are values you can write inline or load from a CSV. Every transformation is an ordinary function, and you chain them with pipes. Code runs top to bottom in the order you read it, so a pipeline reads like the list of steps it performs.

```griz
sales
  |> add_col(revenue: units * price)
  |> group_by(region)
  |> summarize(total: sum(revenue))
  |> sort(total, desc)
  |> print;
```

## Paradigm

Grizzly is imperative, with first-class functions, built around table pipelines. A program is a list of statements that run in order, and every binding is mutable. Functions are values: you can pass them, return them, and close over variables. Tables are immutable. Each transformation takes a table and returns a new one.

The work Grizzly targets is a sequence of steps over a table, and statements that run in order match that directly. Pipes keep each step a plain function call instead of a query clause. First-class functions let you wrap verbs into your own steps. Immutable tables keep one step from affecting another, while loops and reassignment stay available.

## Host language and build

- Host language: Rust, stable channel (built with rustc 1.98.0), release profile
- Version metadata: `rust-toolchain.toml`
- Build: `./build.sh`, which produces `target/release/grizzly`
- Dependencies: [`clap`](https://docs.rs/clap) for command-line arguments, [`rustyline`](https://docs.rs/rustyline) for REPL line editing

## Installation

The installers put `grizzly` in `~/.grizzly/bin` and add it to your PATH. Open a new terminal afterward, then check with `grizzly --version`. Binaries for each release are also on [GitHub Releases](https://github.com/andrianllmm/grizzly/releases).

### macOS and Linux

```sh
curl -fsSL https://grizzly.andrianllmm.dev/install.sh | sh
```

### Windows

In PowerShell:

```powershell
irm https://grizzly.andrianllmm.dev/install.ps1 | iex
```

### From source

Needs [Rust](https://rustup.rs).

```sh
git clone https://github.com/andrianllmm/grizzly.git
cd grizzly
cargo install --path .
```

To skip installing, run `./build.sh`, then use `./run` in place of `grizzly`.

### Jupyter kernel

Needs `grizzly` installed and [Jupyter](https://jupyter.org/install).

```sh
grizzly --install-kernel
```

## Running it

### CLI

| Command                     | What it does                                    |
| --------------------------- | ----------------------------------------------- |
| `grizzly <file>`            | Runs a program.                                 |
| `grizzly --tokenize <file>` | Prints the token stream.                        |
| `grizzly --parse <file>`    | Prints the parse tree.                          |
| `grizzly --eval <file>`     | Evaluates each expression and prints its value. |
| `grizzly --install-kernel`  | Sets up the [Jupyter kernel](#jupyter).         |
| `grizzly --help`            | Lists the options.                              |

Exit codes: 0 on success, 65 on a static error (lexical or syntax), 70 on a runtime error (type mismatch, division by zero, undefined name, arity mismatch). See [Errors and diagnostics](#errors-and-diagnostics) for the rest.

### REPL

| Command              | What it does                           |
| -------------------- | -------------------------------------- |
| `grizzly`            | Starts the REPL.                       |
| `grizzly --tokenize` | Starts a REPL that prints tokens.      |
| `grizzly --parse`    | Starts a REPL that prints parse trees. |

An entry continues on the next line (with a `...` prompt) while a `(`, `[`, or `{` is open. An empty line abandons the entry and reports its syntax error. Arrow keys edit the line and recall earlier entries (history lasts for the session), Ctrl-C drops the current entry, and Ctrl-D exits.

### Jupyter

After [installing the kernel](#jupyter-kernel), pick the "Grizzly" kernel in JupyterLab. Cells share one interpreter and echo each expression's value, like the REPL. The kernel is a [wrapper kernel](https://jupyter-client.readthedocs.io/en/latest/wrapperkernels.html) that runs cells with `grizzly --cells`.

### Editor support

[VS Code extension](https://marketplace.visualstudio.com/items?itemName=andrianllmm.grizzly) ([source](editors/vscode)) for syntax highlighting.

## File extension

`.griz`

## Lexical structure

### Keywords

| Keyword                | Purpose                        |
| ---------------------- | ------------------------------ |
| `return`               | Return a value from a function |
| `if` / `else`          | Conditional statement          |
| `if` / `then` / `else` | Conditional expression         |
| `match` / `case`       | Multi-branch conditional       |
| `for` / `in`           | Loop over a `List`             |
| `while`                | Loop while a condition holds   |
| `and` / `or` / `not`   | Boolean operators              |
| `true` / `false`       | Boolean literals               |
| `null`                 | The absence of a value         |
| `table`                | Starts a table literal         |

### Operators

| Operator            | Category   | Operands | Associativity | Precedence   | Meaning                                              |
| ------------------- | ---------- | -------- | ------------- | ------------ | ---------------------------------------------------- |
| `=`                 | assignment | binary   | right         | 0            | `x = y`                                              |
| `+=` `-=` `*=` `/=` | assignment | binary   | right         | 0            | `x OP= y` means `x = x OP y`                         |
| `\|=`               | assignment | binary   | right         | 0            | `x \|= f \|> g` means `x = x \|> f \|> g`            |
| `\|>`               | pipe       | binary   | left          | 0            | `x \|> f` means `f(x)`, `x \|> f(a)` means `f(x, a)` |
| `or`                | logical    | binary   | left          | 1 (loosest)  |                                                      |
| `and`               | logical    | binary   | left          | 2            |                                                      |
| `not`               | logical    | unary    | right         | 3            |                                                      |
| `==` `!=`           | comparison | binary   | none          | 4            |                                                      |
| `<` `<=` `>` `>=`   | comparison | binary   | none          | 4            |                                                      |
| `+` `-`             | arithmetic | binary   | left          | 5            |                                                      |
| `++`                | string     | binary   | left          | 5            | concatenation                                        |
| `*` `/` `%`         | arithmetic | binary   | left          | 6            |                                                      |
| `-` (unary)         | arithmetic | unary    | right         | 7            |                                                      |
| `^`                 | arithmetic | binary   | right         | 8 (tightest) | exponent                                             |
| `->`                | other      | n/a      | n/a           | n/a          | starts a lambda's body                               |
| `=>`                | other      | n/a      | n/a           | n/a          | starts a `case` or `else` result in `match`          |

Comparisons don't chain: `1 < 2 < 3` and `a == b == c` are syntax errors. Write `1 < 2 and 2 < 3`, or group with parentheses, `(a == b) == c`.

### Literals

| Kind                | Syntax                                         | Produces  |
| ------------------- | ---------------------------------------------- | --------- |
| Integer             | `42`                                           | `Int`     |
| Float               | `3.14`                                         | `Float`   |
| String              | `"hello"`, with escapes `\n \t \\ \" \{`       | `Str`     |
| Interpolated string | `"Hi {name}, you earn {salary}"`               | `Str`     |
| Boolean             | `true`, `false`                                | `Bool`    |
| Null                | `null`                                         | `Null`    |
| List                | `[1, 2, 3]`                                    | `List`    |
| Table               | `table [ a \| b, 1 \| 2, 3 \| 4 ]`             | `Table`   |

- A string can't span lines. A newline before the closing `"` is an unterminated string.
- A table literal is a header row, then data rows. Cells are separated by `|` and rows by `,`. Write one row per line, with a `,` after every row but the last.
- A `.` in a number needs a digit on both sides, so `1.`, `.5`, `1.2.3`, and `3.foo` are errors.

### Identifiers

- Start characters: ASCII letters and `_`
- Continue characters: ASCII letters, ASCII digits, and `_`
- Case-sensitive: yes
- No length limit

For example `sales`, `customer_name`, `_total`, `amount2`.

### Comments

- Line comments: `#` to the end of the line. A comment can follow code, e.g. `x = 1; # note`
- Block comments: not supported
- Nesting: n/a
- `comment_prefix` in `tests/lab*/manifest.json` is `#`

### String interpolation

`{expr}` inside a string inserts the expression's value as text. The parser rewrites `"Hi {name}"` to `"Hi " ++ to_string(name)`, so interpolation needs no evaluator support. Write `\{` for a literal `{`.

Because of this rewrite, interpolation calls whatever `to_string` is bound to. After `to_string = 1;`, any interpolated string fails with `Can only call functions`.

## Whitespace and termination

- Whitespace significant: no, except inside strings
- Statement terminator: `;`. Newlines mean nothing, so a statement can span many lines.
- Block delimiters: `{ }`, for `if`, `while`, and `for` bodies, lambda block bodies, and `match` clauses
- Grouping delimiters: `( )`

## Token output format

`grizzly --tokenize` on `total = 1.5 |> f("hi\n");` prints:

```
Token(type=IDENTIFIER, lexeme=total, literal=, line=1)
Token(type=ASSIGN, lexeme==, literal=, line=1)
Token(type=FLOAT, lexeme=1.5, literal=1.5, line=1)
Token(type=PIPE, lexeme=|>, literal=, line=1)
Token(type=IDENTIFIER, lexeme=f, literal=, line=1)
Token(type=LPAREN, lexeme=(, literal=, line=1)
Token(type=STRING, lexeme="hi\n", literal=hi\n, line=1)
Token(type=RPAREN, lexeme=), literal=, line=1)
Token(type=TERMINATOR, lexeme=;, literal=, line=1)
Token(type=EOF, lexeme=, literal=, line=2)
```

The fields are the token type, the lexeme, the literal value (empty except for numbers and strings), and the line. String literals print escaped.

## Grammar

```
program     → statement* EOF

statement   → exprStmt
            | ifStmt
            | whileStmt
            | forStmt
            | returnStmt
            | block

exprStmt    → expression ";"

ifStmt      → "if" expression block ( "else" ( ifStmt | block ) )?

whileStmt   → "while" expression block

forStmt     → "for" IDENTIFIER "in" expression block

returnStmt  → "return" expression? ";"

block       → "{" statement* "}"

expression  → assignment

assignment  → IDENTIFIER ( "=" | "+=" | "-=" | "*=" | "/=" | "|=" ) assignment
            | lambda
            | pipe
            | ifthen
            | matchExpr

lambda      → ( IDENTIFIER | "(" parameters? ")" ) "->" ( expression | block )

ifthen      → "if" expression "then" expression "else" expression

matchExpr   → "match" expression "{" ( "case" pattern "=>" expression )* ( "else" "=>" expression )? "}"

pattern     → ( "==" | "!=" | "<" | "<=" | ">" | ">=")? term

parameters  → parameter ( "," parameter )*

parameter   → IDENTIFIER ( "=" expression )?

pipe        → logicOr ( "|>" logicOr )*

logicOr     → logicAnd ( "or" logicAnd )*

logicAnd    → logicNot ( "and" logicNot )*

logicNot    → "not" logicNot
            | comparison

comparison  → term ( ( "==" | "!=" | "<" | "<=" | ">" | ">=" ) term )?

term        → factor ( ( "+" | "-" | "++" ) factor )*

factor      → unary ( ( "*" | "/" | "%" ) unary )*

unary       → "-" unary
            | exponent

exponent    → call ( "^" unary )?

call        → primary ( "(" arguments? ")" )*

arguments   → argument ( "," argument )*

argument    → ( IDENTIFIER ":" )? expression

exprList    → expression ( "," expression )*

primary     → INTEGER | FLOAT | STRING | "true" | "false" | "null"
            | IDENTIFIER
            | "(" expression ")"
            | "[" exprList? "]"
            | table

table       → "table" "[" header ( "," row )* "]"

header      → IDENTIFIER ( "|" IDENTIFIER )*

row         → expression ( "|" expression )*
```

- Assignment is an expression and produces the assigned value, so `print(x = 1);` works. Its target must be an identifier.
- Assignment creates a binding in the innermost enclosing block, or at the top level outside any block.
- A lambda sits at assignment level. You can assign it or pass it as an argument directly, but as an operand it needs parentheses: `(x -> x) |> f`. Its expression body extends as far right as possible, so `x -> x + 1` is `(lambda (x) (+ x 1))`.
- Blocks nest to any depth and can go anywhere a statement can.
- `if`, `while`, and `for` take no parentheses, and their bodies must be blocks: `if x > 1 { ... } else if y { ... } else { ... }`. `else if` needs no rule of its own, since `else` can be followed by another `ifStmt`.
- A named argument is an identifier, `:`, and an expression: `add_col(t, bonus: salary * 0.1)`. The parser spots it by looking one token past the identifier, since no expression starts with `IDENTIFIER ":"`. Named arguments come after all positional ones.
- `|` isn't an operator, so a table cell ends at the next `|`, `,`, or `]`. `|>` and `|=` are separate tokens, so a cell can still hold a pipe.

## Parse output format

```
(+ 2 (* 3 4))
(* (group (+ 2 3)) 4)
(- (- 1 2) 3)
```

| Node                   | Prints as                                                       |
| ---------------------- | --------------------------------------------------------------- |
| Grouping               | `(group <expr>)`                                                |
| List                   | `(list 1 2 3)`, or `(list)` when empty                          |
| Call                   | `(call f a b)`                                                  |
| Named argument         | `(named bonus (* salary 0.1))`                                  |
| Table                  | `(table (name dept) ("Ana" "eng") ("Bo" "ops"))`, header first  |
| Block                  | `(block <stmt>...)`, or `(block)` when empty                    |
| Lambda                 | `(lambda (a b) (+ a b))`, or `(lambda () (block ...))`          |
| Parameter with default | `(= b 1)`, e.g. `(lambda (a (= b 1)) (+ a b))`                  |
| `if`                   | `(if <cond> <then>)` or `(if <cond> <then> <else>)`             |
| `while`                | `(while <cond> <block>)`                                        |
| `for`                  | `(for x <list> <block>)`                                        |
| Assignment             | `(= x 1)`, or `(+= x 1)` with its operator                      |
| Integer                | as written: `2`                                                 |
| Float                  | always with a decimal point: `3.0`, never `3`                   |
| String                 | quoted and escaped: `"hi\n"`                                    |
| Boolean, null          | the keyword: `true`, `false`, `null`                            |

An `else if` nests as the else branch, `(if a (block) (if b (block)))`, and the expression form `if ... then ... else` prints the same way. Assignment chains nest to the right: `a = b = 2` is `(= a (= b 2))`.

## Parser quirks

- `;` ends each statement. Newlines don't, so `1 +\n2;` is one expression.
- An empty or comment-only file is valid and prints nothing.
- `-1` is unary minus on `1`, not a negative literal: `(- 1)`.
- `^` binds tighter than unary `-`: `-2 ^ 2` is `(- (^ 2 2))`.
- `not` binds looser than comparisons: `not 1 < 2` is `(not (< 1 2))`.
- `|>` binds looser than `or`: `a or b |> f` is `(|> (or a b) f)`.
- After a syntax error, the parser skips to the next statement boundary (after a `;`, or before a `}` or statement keyword), reports every error, and runs nothing.
- A lexical error stops the run before parsing, so that file's syntax errors go unreported.
- A paren-less lambda `x -> ...` can't have a default.

Each of these is a syntax error (exit 65):

| Code                                  | Error                                   |
| ------------------------------------- | --------------------------------------- |
| `1 = 2;`, `(x) = 2;`                  | `Invalid assignment target`             |
| `if x 1;`                             | `Missing '{'`                           |
| `[1, ]`, `f(1, )`                     | `Missing expression`                    |
| `for 1 in xs { }`                     | `Missing loop variable`                 |
| `for x [1] { }`                       | `Missing 'in'`                          |
| `(1) -> 1;`, `(a, ) -> 1;`            | `Missing parameter name`                |
| `(a = 1, b) -> a;`                    | `Required parameter after optional one` |
| `f(a: 1, 2)`                          | `Positional argument after named one`   |
| `table [ "a" \| b ]`, `table [ ]`     | `Missing column name`                   |
| `table [ a \| a ]`                    | `Duplicate column 'a'`                  |
| `table [ a \| b, 1 ]`                 | `Expected 2 cells but got 1.`           |
| `table [ a, 1, ]`                     | `Missing expression`                    |

## Semantics

### Evaluation strategy

- Eager (call by value). An expression is evaluated when reached, and arguments are evaluated before the function body runs.
- Left to right: operands, arguments (positional, then named), list elements, and table cells. `and` and `or` short-circuit, and `if` and `match` evaluate only the chosen branch.
- `x |> f(a)` evaluates `x`, then `f`, then `a`, and calls `f(x, a)`.
- Row expressions are the exception. A table verb receives them unevaluated and runs them once per row (once per group in `summarize`), see [Row context](#row-context).
- A default is evaluated at each call that leaves its parameter out.

### Values and types

| Type       | Host representation             |
| ---------- | ------------------------------- |
| `Int`      | `Value::Int(i64)`               |
| `Float`    | `Value::Float(f64)`             |
| `Str`      | `Value::Str(String)`            |
| `Bool`     | `Value::Bool(bool)`             |
| `Null`     | `Value::Null`                   |
| native     | `Value::Native(Native)`         |
| `Function` | `Value::Function(Rc<Function>)` |
| `List`     | `Value::List(Rc<Vec<Value>>)`   |
| `Table`    | `Value::Table(Rc<Table>)`       |

A value is a Rust `enum`, so one type holds any Grizzly value and the compiler flags a `match` that misses a variant.

- A `List` is immutable and sits behind an `Rc`, so copies share one `Vec`. `append` returns a new list.
- A `Table` is a list of named, equal-length columns, plus any group columns set by `group_by`. Each column is an `Rc<Vec<Value>>`, so verbs that keep a column (`select`, `rename`, `add_col`) share it instead of copying it. Tables are never changed in place.
- A `Function` is a lambda's parameters, body, and the environment it was created in, behind an `Rc`. Natives and functions share one `Callable` trait (`arity` and `call`), so every call checks callability and arity in one place.

### Value printing

| Type       | Prints as                              | Example              |
| ---------- | -------------------------------------- | -------------------- |
| `Int`      | as written                             | `5`                  |
| `Float`    | always with a decimal point            | `5.0`, never `5`     |
|            | exponent form when very large or small | `1e20`, `1e-7`       |
|            | non-finite values by name              | `inf`, `-inf`, `NaN` |
| `Str`      | without quotes                         | `"hi"` prints `hi`   |
| `Bool`     | its keyword                            | `true`, `false`      |
| `Null`     | its keyword                            | `null`               |
| native     | its name                               | `<native fn print>`  |
| `Function` | a placeholder                          | `<fn>`               |
| `List`     | elements by these rules, in brackets   | `[1, 2.0, a]`        |
| `Table`    | an aligned grid, see below             |                      |

A table prints as a header line, a rule line, and one line per row:

```
name | dept  | salary
-----+-------+-------
Ana  | eng   | 60000
Cy   | sales | 70000
```

- Cells follow the rules above, so strings are unquoted and `null` prints `null`.
- Each column is left-aligned and padded to its widest cell or name, counted in characters. Cells are joined with ` | ` and the rule with `-+-`.
- The last column isn't padded, so no line has trailing spaces.
- A table with no rows prints only the header and rule.
- Grouping isn't shown.
- `to_string` returns the same text, lines joined by `\n`, with no trailing newline.

### Truthiness

| Type               | Falsey        | Truthy                        |
| ------------------ | ------------- | ----------------------------- |
| `Int`              | `0`           | any other `Int`               |
| `Float`            | `0.0`, `-0.0` | any other `Float`, even `NaN` |
| `Str`              | `""`          | any non-empty `Str`           |
| `Bool`             | `false`       | `true`                        |
| `Null`             | `null`        | never                         |
| `List`             | `[]`          | any non-empty `List`          |
| `Table`            | no rows       | one or more rows              |
| native, `Function` | never         | always                        |

### Operator semantics

Both operands are evaluated, left to right, before the operator applies. Only `and` and `or` short-circuit.

#### Arithmetic: `+ - * / % ^`, unary `-`

- Operands: `Int` and `Float`, or `null` (see [Nulls](#nulls)). Anything else is a runtime error.
- Mixed types: an `Int` with a `Float` becomes a `Float`, so `1 + 2.0` is `3.0`.
- `Int` division truncates toward zero: `1 / 2` is `0` and `-7 / 2` is `-3`. Write `1.0 / 2` for `0.5`.
- `%` takes the sign of the left operand: `-7 % 2` is `-1` and `7 % -2` is `1`.
- Division by zero: `Int` `/` or `%` by zero is a runtime error, since `Int` has no infinity. `Float` follows IEEE 754 and never errors: `1.0 / 0` is `inf`, `-1.0 / 0` is `-inf`, `0.0 / 0` is `NaN`.
- `Int` overflow is a runtime error.
- `2 ^ -1` is a runtime error, since an `Int` can't hold a fraction.

#### Concatenation: `++`

- Operands: `Str` only. `"a" ++ 1` is a runtime error; convert with `to_string` first.
- `+` doesn't concatenate: `"a" + "b"` is a runtime error.

#### Comparison: `< <= > >=`

- Operands: two numbers (`Int` and `Float` mix freely) or two `Str`s. `"a" < 1` is a runtime error.
- Strings compare by Unicode code point, so `"ab" < "abc"` and `"Z" < "a"`.
- Returns a `Bool`, or `null` if either side is `null`. Any comparison with `NaN` is `false`.

#### Equality: `== !=`

Equality takes any two values and never errors.

- `Int` and `Float` compare by value: `1 == 1.0` is `true`.
- Values of different types are unequal: `1 == "1"` is `false`.
- Other values are equal when they have the same type and value, e.g. `null == null`, `print == print`.
- Lists compare element by element: `[1, [2]] == [1.0, [2]]` is `true`.
- Tables are equal when their column names match in order and every cell is equal. Column order matters, so `table [a | b, 1 | 2] == table [b | a, 2 | 1]` is `false`. Grouping is ignored.
- A function equals only itself. After `g = f;`, `g == f` is `true`, but two separately written `x -> x` are unequal.

#### Logical: `and or not`

- Operands: any type, tested for truthiness.
- Returns a `Bool`, never an operand: `1 and "a"` is `true`.
- `and` skips its right side when the left is falsey, and `or` when the left is truthy, so `false and 1 / 0` is `false`.

### Nulls

`null` is a missing value, like an empty CSV cell. As in SQL, anything computed from a missing value is missing too.

- Arithmetic and comparison with a `null` give `null`: `null + 1`, `-null`, and `null > 5` are all `null`. So `add_col(revenue: quantity * unit_price)` gives a `null` revenue for a missing quantity instead of an error.
- `null` is falsey, so `filter(t, x > 5)` drops rows where `x` is `null`, and `filter(t, not (x > 5))` keeps them.
- Equality and logic don't propagate `null`: `null == null` is `true`, `null == 0` is `false`, and `and`, `or`, `not` use truthiness.
- Neither does `++`: `null ++ "a"` is `Operand must be a string`. Use `fill_null` first.
- `sort` puts `null` cells last in either direction.
- `sum`, `mean`, `median`, `min`, `max`, and `count` skip `null`s. With no values, `sum` and `count` give `0` and the others give `null`.
- `fill_null(x, default)` replaces a `null` with `default`.

### Scope and bindings

- Declaration: there's no keyword. `x = value` updates the nearest `x`, searching outward from the current block, or creates `x` in the current block if there is none.
- Scope rule: lexical. Lookup starts in the block where the name appears and walks outward. The innermost binding wins.
- Shadowing: not possible. Assigning an outer name inside a block updates the outer binding. A name first assigned inside a block is local to it and gone when the block ends.
- Redeclaration in the same scope: not applicable, since assigning again updates the binding.
- Uninitialized variable holds: nothing. Every binding is created with a value.
- Mutability: every binding is mutable, and its value can change type: `x = 1; x = "a";`.
- Binding time: a name gets storage and a value when its first assignment runs. Types are bound at runtime.
- Storage lifetime: implicit heap-dynamic. A top-level binding lasts for the rest of the program or REPL session. A block binding disappears when the block exits, and its storage is freed then unless a closure captured it.
- Leaving a block restores the enclosing scope, even after a runtime error, so the REPL keeps working. A block produces no value, so the REPL prints nothing for it.
- Undefined name: a runtime error (exit 70), `Undefined variable 'x'`. Checking at runtime lets recursive and mutually recursive functions work without a resolver pass.
- Compound assignment: `x OP= v` means `x = x OP v` for `+= -= *= /= |=`, with the same errors as the plain operator. It reads `x` first, so it never creates a binding: `y += 1;` with no `y` is `Undefined variable 'y'` (exit 70).
- Natives are ordinary globals and can be reassigned. After `print = 1;`, `print(2);` is `Can only call functions` (exit 70).

### Control flow and functions

- Conditions use truthiness. Only the chosen branch runs, and each branch is a block with its own scope.
- `if` without `else` does nothing when the condition is falsey.
- Dangling else binds to: it can't arise. Every branch is a braced block, so each `else` belongs to the `if` whose block just closed.
- `match` evaluates its subject once and runs the first case that matches. With no match and no `else`, it's `No case matched` (exit 70).
- `while` tests the condition before every iteration and runs the body as a fresh block each time.
- `for x in list` runs the body once per element, in order, in a fresh block with its own `x`. The loop variable never touches an outer `x` and is gone after the loop. Looping over anything but a list is `Can only loop over a list` (exit 70).
- Logical operators return: a `Bool`, see [Logical](#logical-and-or-not).
- Functions are lambdas, named by assignment: `tax = (amount, rate) -> amount * rate;`. There's no separate declaration form.
- `x -> expr` returns `expr`. A block body `x -> { ... }` returns with `return`, which exits from inside any loop or `if`.
- Function with no return statement produces: `null`.
- A call checks its arguments, evaluates them left to right, and binds them in a fresh environment. Positional arguments fill parameters in order; named ones match by name. With `sub = (a, b) -> a - b;`, `sub(b: 2, a: 5)` is `3`.
- Defaults: `(name, greeting = "hi") -> ...`. A default is evaluated fresh at each call that omits it, in that call's environment, so it can use earlier parameters: `(w, h = w) -> w * h`.
- A call's environment encloses the one where the lambda was created, not the caller's.
- Closures keep their environment alive after the creating call returns, so `make_adder = n -> (x -> x + n);` works and each call captures its own `n`.
- Closure capture of a loop variable: per iteration, for names first assigned in the body, since each iteration is a fresh block. Names from outside the loop are shared.
- Recursion needs nothing special: a lambda finds its own name at call time.
- Call depth: at most 5000 active calls. One more is `Stack overflow` (exit 70) instead of crashing the host, and the REPL keeps working.
- Arity mismatch: `Expected 2 arguments but got 1.` (exit 70). With defaults it's `Expected at least 1 arguments but got 0.` or `Expected at most 2 arguments but got 3.`. A required parameter missing from a call with named arguments is `Missing argument 'a'`. Natives and lambdas are checked the same way, before any argument is evaluated.
- Calling a non-function is `Can only call functions` (exit 70).

### Tables

Table verbs aren't ordinary calls. In `filter(t, salary > 50000)`, `salary` is a column, not a variable, and the condition runs once per row.

#### Parameter kinds

Each native declares a kind for each parameter, and one call path handles them for every verb.

| Kind         | The native receives                          | Example                    |
| ------------ | -------------------------------------------- | -------------------------- |
| value        | the evaluated argument, as in any call       | `t` in `filter(t, ...)`    |
| row          | the unevaluated expression, run once per row | `salary > 50000`           |
| column       | a column name, written as a bare identifier  | `salary` in `sort(t, ...)` |
| option       | one of a fixed set of bare words             | `desc`, `left`             |
| named row    | any number of `name: row` pairs              | `bonus: salary * 0.1`      |
| named column | any number of `name: column` pairs           | `dept: department`         |
| named        | fixed names, each taking a column or option  | `on: dept`, `how: left`    |

A parameter can be variadic (`select(t, cols...)`) or optional (`sort`'s direction). Lambdas take only value parameters. Aggregates change kind depending on where they're called, see [Group context](#group-context).

#### Row context

- A row expression runs once per row in a fresh environment whose parent is the call site. Each column is bound there to that row's cell.
- Columns win over outer names: in `filter(t, dept == "eng")`, `dept` is the column even if a variable `dept` exists. This is the only place a name shadows an outer binding. Other names resolve as usual, so `for d in depts { t |> filter(dept == d); }` reads the loop's `d`.
- A name that is neither a column nor a variable is `Undefined variable 'x'` (exit 70).
- Rows run top to bottom. With no rows, the expression never runs.
- Assignment follows the usual rules. A new name lives only for that row, and assigning a column name never changes the table.
- Piping keeps row context: `t |> filter(salary > 50000)` is `filter(t, salary > 50000)`.

#### Column names

- A column or option parameter takes a bare identifier, used as a name and never looked up: `select(t, name, dept)`, `sort(t, salary, desc)`.
- Anything else there, e.g. `select(t, "name")`, is `Expected a column name` (exit 70).
- A column the table doesn't have is `Unknown column 'x'` (exit 70).
- A bad option is `Expected one of: asc, desc` (exit 70).
- `asc`, `desc`, `inner`, and `left` aren't keywords, so you can still use them as variable names.

#### Named arguments

- A lambda takes any of its parameters by name. A native takes only the names it declares.
- In `add_col`, `update_col`, and `summarize`, the name is the column to create or replace and the expression is a row expression. `rename(t, dept: department)` takes column names on both sides.
- Names are checked before the argument count, so `print(x: 1)` is `Unknown argument 'x'`, not an arity mismatch.
- Arity counts positional arguments only.
- Arguments are evaluated left to right, positional then named, after every check passes.

These are runtime errors (exit 70):

| Code                               | Error                                     |
| ---------------------------------- | ----------------------------------------- |
| `print(x: 1)`                      | `Unknown argument 'x'`                    |
| `join(t, u, key: id)`              | `Unknown argument 'key'`                  |
| `join(t, u)`                       | `Missing argument 'on'`                   |
| `f(1, a: 2)`, `f(a: 1, a: 2)`      | `Duplicate argument 'a'`                  |
| `select(t)`                        | `Expected at least 2 arguments but got 1.` |

#### Group context

- `group_by(t, cols...)` returns the same rows with those columns marked as groups. Only `summarize` reads the mark; every other verb returns an ungrouped table.
- `summarize(t, name: agg...)` returns one row per group, ordered by each group's first row: the group columns, then the named columns in order. An ungrouped table is one group.
- A `summarize` expression runs once per group, with the group columns bound. An aggregate inside it runs its argument over the group's rows, so `sum(if tier == "vip" then revenue else 0)` works and so does `sum(salary) / count(salary)`.
- Group context covers the `summarize` argument itself, not the body of a lambda it calls. Everywhere else, an aggregate takes a `List`: `mean(pull(t, salary))`. So `filter(t, salary > mean(salary))` is `Argument must be a list`. Compute `avg = mean(pull(t, salary));` first and filter on `avg`.
- A non-group column outside an aggregate, e.g. `summarize(g, x: salary)`, is `Column 'salary' needs an aggregate`. An aggregate inside an aggregate is `Aggregates can't nest` (exit 70).
- Rows group by equality, so `1` and `1.0` share a group, and so do `null`s.
- Naming a result after a group column is `Column 'x' already exists` (exit 70).
- Another verb's row expression inside `summarize`, like the condition in `count(filter(...))`, is ordinary row context. A value piped into an aggregate is a `List`: `xs |> sum`.

#### Cells and columns

- A cell holds a scalar: `Int`, `Float`, `Str`, `Bool`, or `Null`. Any other cell, from a literal, `add_col`, or `update_col`, is `Cell must be a scalar, got a list` (exit 70).
- Column types aren't enforced, so one column can mix `Int` and `Float`.
- A ragged row or repeated header is a syntax error in a literal and a runtime error in a CSV, naming the line: `Line 3 has 2 cells but header has 3`.
- Creating a column that exists, with `add_col`, `rename`, or `join`, is `Column 'x' already exists`. `update_col` on a missing column is `Unknown column 'x'` (exit 70).
- A literal's cells are evaluated left to right, top to bottom.
- `length(t)` is the row count.

#### Joins

- `join(t, other, on: col, how: kind)` matches rows whose `col` values are equal. `on` takes one column with the same name in both tables; rename first if they differ.
- `how` is `inner` (the default, matched rows only) or `left` (every row of `t`, with `null` for `other`'s columns when nothing matches).
- Each match produces a row, so a key that appears twice in `other` repeats the row of `t`. Rows keep `t`'s order, then `other`'s order within a key.
- The result has `t`'s columns, then `other`'s columns except `col`. Any other shared name is `Column 'x' already exists`; rename one side first.
- `col` must exist in both tables, else `Unknown column 'x'`. A `null` key never matches, as in SQL.

#### CSV

- Paths are relative to the running script's directory. The REPL and Jupyter use the working directory. Absolute paths work as is.
- The first line is the header, and each name must be an identifier, else `Invalid column name 'first name'`. An empty file is `Missing header`.
- An unquoted empty cell is `null`. A quoted empty cell `""` is the empty string.
- Each column's type is inferred from its non-null cells: `Int` if every cell is an integer, else `Float` if every cell is a number, else `Bool` if every cell is `true` or `false`, else `Str`. So an ID column holding `105` and `A12` stays text.
- The parser is hand-written, with no CSV crate. It handles `"`-quoted cells containing `,`, `""`, and newlines, and `\n` or `\r\n` line endings. A trailing newline doesn't add a row.
- `write_csv(t, path)` writes the header and rows, `null` as an empty cell, and quotes a cell only when it holds `,`, `"`, or a newline, or is the empty string. It overwrites the file.
- `write_json(t, path)` writes an array of objects, one per row, keys in column order, and overwrites the file. JSON has no `inf` or `NaN`, so those are written as `null`.
- A file that can't be read or written is `Can't read 'x.csv'` or `Can't write 'x.csv'` (exit 70).

#### Verbs

Every verb returns a new table and leaves its arguments alone. Below, `t` is a table, `col` a column name, `expr` a row expression, and `...` means one or more (zero or more for `distinct`).

**Rows**

| Verb       | Signature                   | Result                                                     |
| ---------- | --------------------------- | ---------------------------------------------------------- |
| `filter`   | `filter(t, expr)`           | Rows where `expr` is truthy                                |
| `sort`     | `sort(t, col, asc \| desc)` | Stable; the direction defaults to `asc`                    |
| `distinct` | `distinct(t, col...)`       | First row of each unique combination; no columns means all |
| `head`     | `head(t, n)`                | First `n` rows, or all of them                             |
| `tail`     | `tail(t, n)`                | Last `n` rows                                              |
| `slice`    | `slice(t, from, to)`        | Rows `from` up to, not including, `to`, counting from 0    |

- A negative count or index is `Argument must not be negative` (exit 70).
- `slice` clamps both ends to the row count, and `from` past `to` gives no rows.
- `sort` uses the comparison rules and puts `null` and `NaN` last in either direction. A column mixing numbers and strings, or holding `Bool`s, is `Column 'x' must hold only numbers or only strings` (exit 70).
- `distinct` compares cells by equality, so `1` and `1.0` count as the same.

**Columns**

| Verb         | Signature                        | Result                                   |
| ------------ | -------------------------------- | ---------------------------------------- |
| `select`     | `select(t, col...)`              | Those columns, in the order given        |
| `drop`       | `drop(t, col...)`                | Every other column, in table order       |
| `add_col`    | `add_col(t, name: expr, ...)`    | New columns at the end; each must be new |
| `update_col` | `update_col(t, name: expr, ...)` | Replaces existing columns                |
| `rename`     | `rename(t, old: new, ...)`       | Columns keep their position              |

`add_col` and `update_col` apply pairs in order, so a later one sees earlier ones: `add_col(t, bonus: salary * 0.1, total: salary + bonus)`.

**Grouping and combining**

| Verb        | Signature                            | Result                                           |
| ----------- | ------------------------------------ | ------------------------------------------------ |
| `group_by`  | `group_by(t, col...)`                | Marks group columns                              |
| `summarize` | `summarize(t, name: expr, ...)`      | One row per group                                |
| `join`      | `join(t, other, on: col, how: kind)` | See [Joins](#joins)                              |
| `concat`    | `concat(t...)`                       | Rows stacked; column names must match, in order  |

**Access and files**

| Native       | Signature             | Result                                                   |
| ------------ | --------------------- | -------------------------------------------------------- |
| `pull`       | `pull(t, col)`        | The column as a `List`                                   |
| `first_row`  | `first_row(t)`        | A one-row table, or an empty one for an empty table      |
| `get`        | `get(t, col)`         | The cell of a one-row table; other row counts are errors |
| `read_csv`   | `read_csv(path)`      | A table, see [CSV](#csv)                                 |
| `write_csv`  | `write_csv(t, path)`  | `null`                                                   |
| `write_json` | `write_json(t, path)` | `null`                                                   |

**Aggregates and values**

| Native      | Signature                | Result                                                    |
| ----------- | ------------------------ | --------------------------------------------------------- |
| `sum`       | `sum(expr)`              | Total; `0` for no values                                  |
| `mean`      | `mean(expr)`             | Average as a `Float`; `null` for no values                |
| `median`    | `median(expr)`           | Middle value, or the mean of the two middle values        |
| `min`/`max` | `min(expr)`, `max(expr)` | Smallest or largest, by the comparison rules              |
| `count`     | `count(expr)`            | Number of values                                          |
| `fill_null` | `fill_null(x, default)`  | `default` when `x` is `null`, else `x`; works on any value |

- Aggregates take a row expression inside `summarize` and a `List` elsewhere.
- `sum` stays an `Int` while every value is one, so it can overflow like `+`.
- `sum`, `mean`, and `median` of a non-number is `Values must be numbers`. `min` and `max` of mixed numbers and strings, or of `Bool`s, is `Values must be only numbers or only strings` (exit 70).
- A `NaN` makes `median`, `min`, and `max` return `NaN`.

#### Wrapping a verb

A lambda can't pass a row expression through. In `my_filter = (t, cond) -> filter(t, cond);`, calling `my_filter(t, salary > 50000)` evaluates `salary > 50000` at the call site, where `salary` is undefined. Write wrappers that take what varies as a value instead:

```griz
earns_over = (t, amount) -> filter(t, salary > amount);
```

## Native functions

The table verbs and aggregates are under [Verbs](#verbs). The rest:

| Name        | Arguments                    | Returns | Notes                                                              |
| ----------- | ---------------------------- | ------- | ------------------------------------------------------------------ |
| `print`     | 1, any                       | `Null`  | Writes the value and a newline to stdout                           |
| `to_string` | 1, any                       | `Str`   | Uses the value printing rules                                      |
| `length`    | 1, `Str`, `List`, or `Table` | `Int`   | Characters (not bytes), elements, or rows                          |
| `to_int`    | 1, `Str`                     | `Int`   | Bad input is `Can't convert 'abc' to Int`                          |
| `to_float`  | 1, `Str`                     | `Float` | Bad input is `Can't convert 'abc' to Float`                        |
| `append`    | 2, `List` and any            | `List`  | A new list with the value at the end                               |

A wrong argument type is `Argument must be` plus what the native takes: `length(1)` is `Argument must be a string, list, or table` (exit 70).

Natives never modify their arguments. After `ys = xs;`, `append(xs, 1)` leaves both lists as they were. The only side effects are I/O: `print`, `read_csv`, `write_csv`, and `write_json`.

When running a file, only `print` writes to stdout. The REPL and `--eval` also print each bare expression's value, except a call that returns `null`, so `print(5);` prints `5` once.

## Errors and diagnostics

Errors go to stderr as `Error at line N: <message>`.

Lexical errors:

```
Error at line 1: Unexpected character '@'
Error at line 1: Unterminated string
Error at line 1: Invalid escape sequence '\q'
Error at line 1: Invalid number
Error at line 1: Missing '='
```

Syntax errors also name the token where parsing failed, or `end`:

```
Error at line 1: Missing expression at ';'
Error at line 1: Missing ')' at ';'
Error at line 2: Missing '}' at end
Error at line 1: Missing ';' at end
```

Runtime errors stop the program at the failing line:

```
Error at line 1: Division by zero
Error at line 1: Undefined variable 'x'
Error at line 1: Operand must be a string
Error at line 1: Expected 2 arguments but got 1.
```

| Failure         | Exit code |
| --------------- | --------- |
| Bad usage       | 64        |
| Lexical error   | 65        |
| Syntax error    | 65        |
| Unreadable file | 66        |
| Runtime error   | 70        |

## Testing conventions

| Folder     | Activity  | Mode    | Flag         |
| ---------- | --------- | ------- | ------------ |
| tests/lab0 | Setup     | sidecar | none         |
| tests/lab1 | Scanner   | sidecar | `--tokenize` |
| tests/lab2 | Parser    | sidecar | `--parse`    |
| tests/lab3 | Evaluator | inline  | `--eval`     |
| tests/lab4 | Context   | inline  | none         |
| tests/lab5 | Functions | inline  | none         |

Each folder has a `manifest.json` and one `.griz` file per case, mostly in subfolders by feature (`tests/lab3/arithmetic`). Inline tests use `# expect:`, `# expect runtime error:`, and `# expect error:` annotations. Error cases are one per file and start with `invalid-`, e.g. `tests/lab3/arithmetic/invalid-divide-by-zero.griz`.

What each folder checks:

```
lab0  hello                 ./run executes a file (prints our names)
lab1  keywords, operators   every keyword and operator scans to its own token type
      numbers, strings      digits on both sides of '.', escapes, interpolation
      identifiers, comments name and comment rules; invalid-* hits each lexical error
lab2  expressions, unaries  precedence and associativity show in the tree's nesting
      comparisons           comparisons don't chain
      assignments, calls    assignment targets, named arguments, their syntax errors
      conditionals, loops   if/else, if-then, match, while, for parse as documented
      functions, tables     lambdas, defaults, table literals, ragged rows
      invalid-*             every syntax error in a file is reported, exit 65
lab3  arithmetic, ...       operators per type: overflow, division by zero,
                            mixed Int/Float, equality across types, truthiness
      interpolation, pipe   the rewrite and its runtime errors
lab4  variables, block      lexical scope, no shadowing, block locals gone after exit
      assignment, compound  assignment as an expression, OP= needs an existing binding
      print, recovery       only print writes when running a file; errors run nothing
lab5  if, while, for, match control flow, per-iteration loop capture
      functions, closures   closures outlive their call, arity checked first
      defaults, named-args  defaults per call, argument checks
      recursion, return     recursion, the 5000-call limit, return from loops
      nulls, natives, lists null propagation, native argument errors
      tables, verbs, io     table literals, every verb and its errors, CSV and JSON
      interactions          features combined: recursion with closures, verbs with captures
```

Run them locally:

```bash
curl -sSL https://raw.githubusercontent.com/WhiteLicorice/cmsc-124-harness/v1.1/run_tests.py -o run_tests.py
./build.sh
python3 run_tests.py tests/lab1
```

## Sample code

Each program runs on its own with `grizzly <file>`.

### Values, operators, strings

```griz
name = "Ana";
age = 25;

print(10 + 5 * 2);
print(7 / 2);
print(7.0 / 2);
print("Hi, " ++ name ++ "!");
print("{name} is {age}");
print(age >= 18 and name != "");
```

Output:

```
20
3
3.5
Hi, Ana!
Ana is 25
true
```

### Control flow

```griz
age = 70;

if age >= 65 {
  print("senior");
} else if age >= 18 {
  print("adult");
} else {
  print("minor");
}

i = 0;
while i < 3 {
  print(i);
  i += 1;
}

for n in [1, 2, 3] {
  print(n * n);
}

band = match age {
  case >= 65 => "senior"
  case >= 18 => "adult"
  else => "minor"
};
print(band);
```

Output:

```
senior
0
1
2
1
4
9
senior
```

### Functions, defaults, named arguments, closures, recursion

```griz
tax = (amount, rate = 0.1) -> amount * rate;
print(tax(50000));
print(tax(rate: 0.2, amount: 100));

make_adder = n -> (x -> x + n);
add5 = make_adder(5);
print(add5(10));

fact = n -> if n <= 1 then 1 else n * fact(n - 1);
print(10 |> fact);
```

Output:

```
5000.0
20.0
15
3628800
```

### Filtering, computing columns, sorting, grouping

```griz
employees = table [
  name  | dept    | salary,
  "Ana" | "eng"   | 60000,
  "Bo"  | "eng"   | 45000,
  "Cy"  | "sales" | 70000,
  "Di"  | "sales" | 120000
];

employees
  |> filter(salary > 50000)
  |> add_col(band: if salary > 100000 then "senior" else "staff")
  |> sort(salary, desc)
  |> select(name, band)
  |> print;

employees
  |> group_by(dept)
  |> summarize(total: sum(salary), headcount: count(name))
  |> print;
```

Output:

```
name | band
-----+-------
Di   | senior
Cy   | staff
Ana  | staff
dept  | total  | headcount
------+--------+----------
eng   | 105000 | 2
sales | 190000 | 2
```

### Joins and nulls

```griz
orders = table [
  id | customer | quantity,
  1  | "ana"    | 3,
  2  | "bo"     | null,
  3  | "cy"     | 5
];
customers = table [
  customer | tier,
  "ana"    | "vip",
  "bo"     | "new"
];

orders
  |> update_col(quantity: fill_null(quantity, 0))
  |> join(customers, on: customer, how: left)
  |> print;

print(orders |> pull(quantity));
print(mean(pull(orders, quantity)));
```

Output:

```
id | customer | quantity | tier
---+----------+----------+-----
1  | ana      | 3        | vip
2  | bo       | 0        | new
3  | cy       | 5        | null
[3, null, 5]
4.0
```

### Looping over groups, wrapping a verb

```griz
sales = table [
  region  | amount,
  "north" | 100,
  "south" | 250,
  "north" | 50
];

earns_over = (t, n) -> filter(t, amount > n);

for r in sales |> distinct(region) |> pull(region) {
  total = sales |> filter(region == r) |> pull(amount) |> sum;
  print("{r}: {total}");
}

sales |> earns_over(75) |> print;
```

Output:

```
north: 150
south: 250
region | amount
-------+-------
north  | 100
south  | 250
```

### Reading and writing CSV

This writes `scores.csv` next to the script, then reads it back.

```griz
scores = table [
  name  | score,
  "Ana" | 91,
  "Bo"  | null
];

write_csv(scores, "scores.csv");
read_csv("scores.csv") |> print;
```

Output:

```
name | score
-----+------
Ana  | 91
Bo   | null
```

## Examples

Longer programs live in [`examples/`](examples). Each has a notebook of the same name that walks through it cell by cell. The gradebook and inventory programs are also in the [playground](https://grizzly.andrianllmm.dev/playground/).

| Example                                             | What it does                                                                     | Shows                                                        |
| --------------------------------------------------- | -------------------------------------------------------------------------------- | ------------------------------------------------------------ |
| [`gradebook.griz`](examples/gradebook.griz)         | Weighs scores, assigns letter grades, and reports per section                    | closures, `match`, wrapping a verb, table verbs              |
| [`inventory.griz`](examples/inventory.griz)         | Simulates two weeks of stock under three reorder policies and compares lost sales | closures with private state, higher-order functions, `while` |
| [`running-total.griz`](examples/running-total.griz) | Totals a shopping trip with nested blocks                                        | assignment, block scope                                      |

```sh
grizzly examples/gradebook.griz
grizzly examples/inventory.griz
grizzly examples/running-total.griz
```

For a notebook, set up the [Jupyter kernel](#jupyter-kernel), open e.g. `examples/gradebook.ipynb` in JupyterLab, and pick the "Grizzly" kernel.

The examples follow one style so code reads in the order it runs:

- A pipeline ends with `|> print`. A single value uses `print(x)`.
- Text uses interpolation, `"{name} scored {final}"`, not `++` and `to_string`.
- Updating a binding with a step uses `|=`, e.g. `staff |= drop(ssn);`.

### Writing them

The gradebook fit the language well. Each step is one line of the pipeline, and `match` inside `add_col` reads like the grading rules. Pipelines and closures held up in the simulation too: a random generator seeded inside a closure worked cleanly, and `|= concat(...)` kept the daily log readable. Since pipes work with any function, a wrapper like `graded |> below(70)` reads like a built-in verb.

Code that isn't a table pipeline was harder:

- Lists can't be indexed and there's no `break`, so getting a list's first element takes a helper with a `for` loop.
- There's no list concatenation, so lists grow one `append` at a time, which is O(n²).
- There's no rounding or `Float`-to-`Int` conversion, so averages print as `82.66666666666667`. The examples keep the math in `Int`s.
- Tables are built a row at a time with `concat` of one-row literals, since lists can't become a table.
- With no declaration keyword, a function's assignment updates any global of the same name. In a notebook, the simulation's `demand` silently overwrote a top-level `demand` until we renamed it.

## Design rationale

**Read order is execution order.** SQL makes you write a query in an order that matches neither how it runs nor how you think about it. Grizzly code is a top-down sequence of steps that runs in the order you read it. Most of the other choices follow from this.

**Mostly one way to do things.** Each operation has one spelling: `=>` is for `match`, `->` is for lambdas, `+` adds, and `++` concatenates.

**Functions over keywords.** `filter`, `join`, `sort`, and `sum` are ordinary functions. Keywords are kept for constructs that need special syntax: `if`, `match`, loops, and `table`. So your own transformations look and behave like built-ins.

**No object system.** Tables and lists are plain values, and operations are functions: `filter(t, cond)`, or `t |> filter(cond)`. There are no methods, classes, or dot notation.

**Functions are values.** You can assign, pass, return, and write them inline (`x -> x + 1`). Closures come for free, and you can build new transformations out of existing ones.

**Conditionals produce values.** `if ... then ... else` and `match` are expressions, so `sum(if tier == "vip" then revenue else 0)` works.

**Pipes keep the reading order.** `|>` turns `sort(summarize(filter(...)))`, which reads inside out, into steps that read top to bottom.

**Semicolons end statements.** With an explicit `;`, pipelines, calls, and table literals can span lines without special newline rules.

**Braces for code, brackets for data.** Braces mark blocks without indentation-sensitive parsing. Square brackets hold list and table literals.

**Row context, not vectorization.** A verb like `filter` or `add_col` runs its expression once per row, with each column bound to that row's value. Every operator works on single values; there is no column type and no broadcasting. So `and`, `or`, and comparisons have one meaning, not a second element-wise one for columns.

### What we reversed

- **Table rows were first one per line.** The first spec separated rows with newlines, while the same spec said newlines carry no meaning. Rows now end with `,` like list elements, so the scanner never cares about line breaks.
- **Brackets were reserved for tables.** `for x in list` in Lab 5 needed list literals, and `[1, 2]` was the obvious spelling. Brackets now hold any data.
- **Column names were strings.** The first spec wrote `get(first, "salary")`. A column is now a bare identifier, `get(first, salary)`, as in `filter` and `select`, so a column is spelled one way everywhere. The cost is no dynamic column names.
- **Records were cut.** The first spec had records, a value for a single row. `first_row` returns a one-row table instead and `get` reads its cell, so every verb works on it and there's one less type.
- **Column verbs took positional pairs.** `update_col(t, quantity, expr)` became `update_col(t, quantity: expr)`, so a call that makes several columns reads as a list of definitions.
- **`==` across types was a runtime error.** The Lab 3 evaluator first rejected `1 == "1"`. It's now `false`, so equality never errors and `match` and `filter` can compare against any value.
- **`|=` took part of a pipe.** It first parsed a single operand on its right, so `x |= f |> g` meant `(x |= f) |> g`. Its right side is now the whole pipeline, like `+=`.
- **`if ... then ... else` printed as `(ifthen ...)`.** It now prints as `(if ...)`, like the statement, since the two differ only in their branches.

### What we left out

- **Vectorized columns**, see "Row context, not vectorization" above.
- **A declaration keyword.** Scripts read like notebooks without one. But a typo on the left of `=` makes a new binding, and in a notebook a function's local silently overwrote a global. This is the decision we'd revisit first.
- **List indexing, `break`, and list concatenation.** Lab 5's time went to tables. Writing the examples showed these are what non-table code misses most.

## Known limitations

- **Functions that capture their own binding are never freed.** `f = x -> x;` stores `f` in the environment that `f` captured, so neither `Rc` count reaches zero. The memory lives until exit. That's fine for scripts and REPL sessions, but a long-running program that keeps creating such functions would grow.
- **`append` copies the list**, so building a list in a loop is O(n²).
- **No columnar execution.** Verbs walk the syntax tree and evaluate the row expression once per row instead of running a batched, columnar plan, so Grizzly won't scale to large datasets.
- **`distinct` is O(n²).** Values don't hash, so `distinct` compares each row with every row it kept. Hashing needs equality to be transitive, and it isn't across `Int` and `Float` past 2⁵³: `9007199254740992 == 9007199254740992.0` and `9007199254740993 == 9007199254740992.0`, but the two `Int`s differ. `NaN`, which never equals itself, would also need a key.
- **Lambdas can't forward a row expression.** See [Wrapping a verb](#wrapping-a-verb).
- **Column names are fixed in the source.** Code can't pick a column from a variable, and a CSV header that isn't an identifier (`first name`) can't be loaded.
- **CSV types are inferred, not declared.** Zip codes like `00123` load as `Int`s and lose their leading zeros, and there's no way to ask for a `Str` column.
- **Only inner and left joins, on one column.** For a right join, swap the tables in a left join. Outer joins and multi-column keys aren't supported.
- **Lists are minimal.** No indexing, no concatenation, and no way to turn lists into a table.
- **No `break` or `continue`.** To leave a loop early, use a flag in the condition or `return` from inside a function.
- **No rounding or `Float`-to-`Int` conversion.** `Float` results print every digit, e.g. `82.66666666666667`.
- **No declaration keyword.** A misspelled name on the left of `=` creates a new binding, and assigning inside a function updates a global of the same name instead of making a local.
- **Natives can be reassigned.** `to_string = 1;` also breaks string interpolation.
- **Errors give a line, not a column.** A lexical error also hides that file's syntax errors, since parsing never starts.

## Changelog

| Activity | What changed in the language |
| -------- | ---------------------------- |
| Lab 1    | Scanner for every token, `--tokenize` and a token REPL, string escapes `\n \t \\ \" \{`, `Int` and `Float` literals, `#` comments |
| Lab 2    | Recursive descent parser for expressions, `--parse` and a parse REPL, `;`-terminated expressions, prefix tree printer with `(group ...)`, right-associative `^`, non-chaining comparisons, error recovery at `;` |
| Lab 3    | Tree-walking evaluator, `--eval` and a value REPL, `Int`/`Float`/`Str`/`Bool`/`Null` values, checked `Int` arithmetic, IEEE 754 `Float`s, `++`, truthiness, runtime errors with exit 70 |
| Lab 4    | `./run <file>` runs programs, the REPL keeps state, `print` as a global, variables and calls, assignment as an expression with `= += -= *= /= \|=`, braced blocks with lexical scope, scope restored after runtime errors, error recovery at `;`, `}`, and statement keywords |
| Lab 5    | `if`/`else` and `if ... then ... else`, `match`, `while`, `for x in list`, short-circuit `and`/`or`, lambdas, closures, `return`, default and named parameters, arity checks, a 5000-call depth limit, natives (`to_string`, `length`, `to_int`, `to_float`, `append`, ...), pipes `\|>`, list and table literals, null propagation, string comparison, table verbs (`filter`, `select`, `add_col`, `sort`, `group_by`, `summarize`, `join`, ...), `read_csv`/`write_csv`/`write_json`, string interpolation |

Outside the labs: multi-line REPL entries, the installable `grizzly` binary, a [Jupyter kernel](#jupyter), a [VS Code extension](editors/vscode), and the [website and playground](https://grizzly.andrianllmm.dev).
