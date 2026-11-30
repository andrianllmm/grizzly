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

zola build "$@"
