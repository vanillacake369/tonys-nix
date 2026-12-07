#!/usr/bin/env bash
set -euo pipefail

ZELLIJ_NAV_TEST_TARGET=$(mktemp -d)
export ZELLIJ_NAV_TEST_TARGET
trap 'rm -rf "$ZELLIJ_NAV_TEST_TARGET"' EXIT

if [[ ${1:-all} == all ]]; then
  cargo test --locked --target-dir "$ZELLIJ_NAV_TEST_TARGET" --manifest-path dotfiles/zellij/nav/Cargo.toml
fi
bats tests/*.bats
