+++
title = "Grizzly"

[extra]
eyebrow = "A language for tabular data"
headline = "Data pipelines that read top to bottom."
lead = "Grizzly is a small language for transforming tabular data. Tables are values, transformations are functions, and pipes chain them in the order they run."

principles = [
  { title = "Read order is execution order", text = "No clause order to memorize. Each step follows the one before it." },
  { title = "Functions over keywords", text = "`filter`, `join`, and `sum` are ordinary functions, so your own transformations look like built-ins." },
  { title = "Pipes, not nesting", text = "`x |> f(a)` means `f(x, a)`. Long pipelines stay flat." },
  { title = "Row context", text = "Inside a verb, column names are plain values for the current row. No vector types, no broadcasting." },
]

# Each comparison is `snippets/compare/<dir>/` with one file per language below.
languages = [
  { name = "Grizzly", file = "grizzly.griz", lang = "grizzly" },
  { name = "SQL", file = "sql.sql", lang = "sql" },
  { name = "pandas", file = "pandas.py", lang = "python" },
]
comparisons = [
  { title = "Aggregate", dir = "group" },
  { title = "Join", dir = "join" },
  { title = "Stack", dir = "stack" },
  { title = "Derive", dir = "derive" },
  { title = "Conditional", dir = "conditional" },
  { title = "Missing values", dir = "nulls" },
  { title = "Top N", dir = "top" },
  { title = "Filter", dir = "filter" },
]

tools = [
  { title = "CLI and REPL", text = "Run `.griz` files or explore interactively with `grizzly`." },
  { title = "Jupyter", text = "A kernel for notebooks. [Setup](https://github.com/andrianllmm/grizzly/tree/main/editors/jupyter)" },
  { title = "VS Code", text = "Syntax highlighting for `.griz` files. [Extension](https://marketplace.visualstudio.com/items?itemName=andrianllmm.grizzly)" },
  { title = "Playground", text = "The interpreter in your browser via WebAssembly. [Open](@/playground.md)" },
]

install = [
  { os = "macOS / Linux", id = "unix", prompt = "$", cmd = "curl -fsSL https://grizzly.andrianllmm.dev/install.sh | sh" },
  { os = "Windows", id = "windows", prompt = ">", cmd = "irm https://grizzly.andrianllmm.dev/install.ps1 | iex" },
]

start = """
grizzly pipeline.griz   # run a file
grizzly                 # start the REPL"""
+++
