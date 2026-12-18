#!/usr/bin/env bash
set -e
cd "$(dirname "$0")/.."
source scripts/env.sh
# Isolate todo-core: build it standalone (workspace currently references apps/desktop)
cd crates/todo-core
cargo build --release 2>&1 | tail -30
