#!/bin/sh
# Every static check on aoe2-groups, without running the test suites: formatting, lints,
# dependency policy and the frontend type check. Fix formatting with `cargo fmt` (in
# aoe2-groups/backend/) and `pnpm format` (in aoe2-groups/frontend/).
# CI's `checks-backend`, `checks-frontend` and `audit` jobs run the same steps one by one
# (.github/workflows/ci.yml): keep them in step. Run by the pre-push hook and `just check`.
# Stops at the first failure.
set -eu
cd "$(dirname "$0")/../aoe2-groups"

step() {
    printf '\n\033[1m==> %s\033[0m\n' "$1"
}

# Cheapest first: formatters, then the lockfile checks, then what needs a build.
step "cargo fmt"
(cd backend && cargo fmt --check)

step "oxfmt"
(cd frontend && pnpm exec oxfmt --check src/)

step "cargo deny"
(cd backend && cargo deny --log-level error check)

step "frontend audit"
(cd frontend && pnpm audit)

step "oxlint"
(cd frontend && pnpm exec oxlint .)

step "eslint"
(cd frontend && pnpm exec eslint .)

step "frontend type check"
(cd frontend && pnpm exec vue-tsc --build)

step "cargo clippy"
(cd backend && cargo clippy --all-targets --locked -q -- -D warnings)

printf '\n\033[1;32mAll checks passed.\033[0m\n'
