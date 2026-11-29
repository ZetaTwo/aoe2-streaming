# List available recipes
default:
    @just --list

# List outdated dependencies: crates, npm packages, then images, actions and toolchain pins (--all: list current ones too). Needs cargo-outdated.
outdated *args:
    -cd aoe2-groups/backend && cargo outdated --root-deps-only
    -cd aoe2-groups/frontend && pnpm outdated
    python3 scripts/outdated.py {{ args }}

# Static checks on aoe2-groups: fmt, clippy, cargo-deny, frontend lints, type check and audit (no test suites). The pre-push hook runs this.
check:
    scripts/check.sh

# Run `check` before every push (once per clone).
install-hooks:
    git config core.hooksPath .githooks
