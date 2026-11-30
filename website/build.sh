#!/usr/bin/env bash
# Builds the website into website/public. Extra arguments go to `zola build`.
# For live reload while editing, run this once, then `zola serve` in website/.
set -euo pipefail
cd "$(dirname "$0")"

rustup target add wasm32-unknown-unknown
(cd playground && cargo build --release)

# Generated, so not committed: see .gitignore.
cp ../assets/logo.svg ../assets/logo.png static/
cp playground/target/wasm32-unknown-unknown/release/grizzly_playground.wasm static/grizzly.wasm

# The docs page is the README, minus its centered header, with repo-relative links
# pointing at GitHub. Links holding `:` (URLs) or `#` (anchors) are left alone.
{
  printf '+++\ntitle = "Docs"\ndescription = "The Grizzly language reference."\ntemplate = "docs.html"\n+++\n\n'
  sed -E \
    -e '/^<div align="center">/,/^<\/div>/d' \
    -e 's#\]\(([^)#:]+)\)#](https://github.com/andrianllmm/grizzly/tree/main/\1)#g' \
    ../README.md
} > content/docs.md

zola build "$@"
