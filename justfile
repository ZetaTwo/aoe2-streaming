# List available recipes
default:
    @just --list

# List outdated dependencies: crates, npm packages, then images, actions and toolchain pins (--all: list current ones too). Needs cargo-outdated.
outdated *args:
    -cd aoe2-groups-overlay/backend && cargo outdated --root-deps-only
    -cd aoe2-groups-overlay/frontend && pnpm outdated
    python3 scripts/outdated.py {{ args }}
