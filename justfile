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

# Build the backend image locally, as CI does: a release binary copied into the runtime image.
image-backend tag="aoe2-groups-backend:local":
    #!/usr/bin/env bash
    set -euo pipefail
    cd aoe2-groups/backend
    cargo build --release --locked
    context="$(mktemp -d)"
    trap 'rm -r "$context"' EXIT
    cp target/release/aoe2-groups-backend "$context/"
    docker build --file Dockerfile --tag "{{ tag }}" "$context"

# Run the local backend image with the local config files and service-account key in aoe2-groups/backend, to check the Sheets API calls against real tournament sheets.
run-backend tag="aoe2-groups-backend:local":
    docker run --rm -it --user 0 \
        -v "$PWD/aoe2-groups/backend/tournaments.toml:/etc/aoe2-groups/config/tournaments.toml:ro" \
        -v "$PWD/aoe2-groups/backend/sheet-ids.toml:/etc/aoe2-groups/secrets/sheet-ids.toml:ro" \
        -v "$PWD/aoe2-groups/backend/service-account.json:/etc/aoe2-groups/secrets/service-account.json:ro" \
        -e TOURNAMENTS_PATH=/etc/aoe2-groups/config/tournaments.toml \
        -e SHEET_IDS_PATH=/etc/aoe2-groups/secrets/sheet-ids.toml \
        -e GOOGLE_APPLICATION_CREDENTIALS=/etc/aoe2-groups/secrets/service-account.json \
        -p 8080:8080 \
        "{{ tag }}"

# Build the frontend image locally, as CI does: the production build served by Caddy.
image-frontend tag="aoe2-groups-frontend:local":
    cd aoe2-groups/frontend && pnpm build
    docker build --tag "{{ tag }}" aoe2-groups/frontend
