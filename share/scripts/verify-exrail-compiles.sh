#!/usr/bin/env bash
# Verify that a generated myAutomation.h actually compiles against real
# CommandStation-EX firmware, using PlatformIO.
#
# This is a local developer/maintainer tool, not wired into CI — it clones
# (or reuses a cached clone of) CommandStation-EX, drops the generated
# header into it, and runs the real build. Anything this script rejects is
# something the Rail compiler got wrong (e.g. a HAL macro's argument
# shape) — it is the only way today to check generated EXRAIL against the
# real toolchain instead of just this repo's own Rust test suite.
#
# Usage:
#   share/scripts/verify-exrail-compiles.sh <path-to-myAutomation.h>
#
# Environment overrides:
#   COMMANDSTATION_EX_REF   git ref to check out (default: master)
#   RAIL_VERIFY_CACHE       cache dir for the cloned firmware
#                           (default: ~/.cache/rail/CommandStation-EX)
#   RAIL_VERIFY_BOARD       PlatformIO environment/board target
#                           (default: mega2560, CommandStation-EX's
#                           standard Arduino Mega target — check the
#                           cloned repo's own platformio.ini for the full
#                           list of environment names if this default
#                           doesn't exist in the version you're pinned to)

set -euo pipefail

if [[ $# -ne 1 ]]; then
    echo "usage: $0 <path-to-myAutomation.h>" >&2
    exit 2
fi

GENERATED_HEADER="$1"
if [[ ! -f "$GENERATED_HEADER" ]]; then
    echo "error: no such file: $GENERATED_HEADER" >&2
    exit 2
fi

CS_EX_REPO="https://github.com/DCC-EX/CommandStation-EX.git"
CS_EX_REF="${COMMANDSTATION_EX_REF:-master}"
CACHE_DIR="${RAIL_VERIFY_CACHE:-$HOME/.cache/rail/CommandStation-EX}"
BOARD_ENV="${RAIL_VERIFY_BOARD:-mega2560}"

echo "== Rail EXRAIL compile verification =="
echo "  header:   $GENERATED_HEADER"
echo "  cs-ex ref: $CS_EX_REF"
echo "  cache:    $CACHE_DIR"
echo "  board:    $BOARD_ENV"
echo

# ── 1. Ensure PlatformIO is available ───────────────────────────────
PIO="pio"
if ! command -v pio >/dev/null 2>&1; then
    echo "PlatformIO ('pio') not found on PATH — installing..."
    if pip install --user platformio 2>/dev/null; then
        export PATH="$HOME/.local/bin:$PATH"
    fi
    if ! command -v pio >/dev/null 2>&1; then
        # `pip install --user` fails outright on PEP 668-managed systems
        # (e.g. Arch Linux) — fall back to an isolated venv instead of
        # fighting the system package manager.
        VENV_DIR="${RAIL_VERIFY_VENV:-$HOME/.cache/rail/venv}"
        echo "Falling back to a venv at $VENV_DIR..."
        python3 -m venv "$VENV_DIR"
        "$VENV_DIR/bin/pip" install --quiet platformio
        PIO="$VENV_DIR/bin/pio"
    fi
    if [[ ! -x "$PIO" ]] && ! command -v "$PIO" >/dev/null 2>&1; then
        echo "error: PlatformIO install did not produce a runnable 'pio'; install manually and retry." >&2
        exit 1
    fi
fi

# ── 2. Clone or update CommandStation-EX ────────────────────────────
if [[ ! -d "$CACHE_DIR/.git" ]]; then
    echo "Cloning CommandStation-EX ($CS_EX_REF) into $CACHE_DIR..."
    mkdir -p "$(dirname "$CACHE_DIR")"
    git clone --branch "$CS_EX_REF" --depth 1 "$CS_EX_REPO" "$CACHE_DIR"
else
    echo "Updating cached CommandStation-EX checkout..."
    git -C "$CACHE_DIR" fetch --depth 1 origin "$CS_EX_REF"
    git -C "$CACHE_DIR" checkout --force "FETCH_HEAD"
fi

# ── 3. Drop the generated header into place ─────────────────────────
cp "$GENERATED_HEADER" "$CACHE_DIR/myAutomation.h"

# ── 4. Run the real compiler ─────────────────────────────────────────
echo
echo "Running: $PIO run -d '$CACHE_DIR' -e '$BOARD_ENV'"
if "$PIO" run -d "$CACHE_DIR" -e "$BOARD_ENV"; then
    echo
    echo "✓ $GENERATED_HEADER compiles cleanly against CommandStation-EX ($CS_EX_REF, env $BOARD_ENV)."
else
    status=$?
    echo
    echo "✗ Compilation failed — see PlatformIO output above for the real compiler's errors." >&2
    exit "$status"
fi
