#!/bin/sh
# curl -fsSL https://grizzly.andrianllmm.dev/install.sh | sh
# Runs the installer that dist attaches to the latest GitHub release.
set -eu
# Downloaded first, so a failed download stops here instead of piping nothing into sh.
installer=$(curl --proto '=https' --tlsv1.2 -fsSL https://github.com/andrianllmm/grizzly/releases/latest/download/grizzly-installer.sh)
printf '%s\n' "$installer" | sh -s -- "$@"
