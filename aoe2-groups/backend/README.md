# aoe2-groups-backend

Tiny Rust+Axum HTTP service that fetches tournament standings from Google
Sheets for the [aoe2-groups frontend](../frontend). It runs next to the
frontend on the k3s cluster managed by the `infrastructure` repo, behind one
hostname: the Ingress sends `/api` here and every other path to the
frontend, so there is no CORS. It authenticates to Sheets as a service
account.

## API

Everything is under `/api`:

- `GET /api/healthz` → `OK`
- `GET /api/tournaments` → the tournament list, from config alone (no
  Sheets call):
  `{ "tournaments": [{ "slug": "royal-tcc", "name": "Royal TCC", "brackets": ["Emperor", …] }, …] }`
- `GET /api/tournaments/:slug` → `{ "brackets": [BracketStanding, …] }`,
  every bracket of the tournament.
- `GET /api/tournaments/:slug/brackets/:bracket` → one `BracketStanding`,
  fetching only that bracket's ranges.

`BracketStanding` matches the frontend types in
[`standings.ts`](../frontend/src/stores/standings.ts):

```jsonc
{
  "name": "Champions",
  "groups": [
    {
      "name": "Group A",
      "players": [
        { "rank": 1, "name": "TheViper",
          "setsWon": 2, "setsLost": 0, "mapsWon": 4, "mapsLost": 1 }
      ]
    }
  ]
}
```

Status codes:
- `404` — slug not in `tournaments.toml`, or bracket not in that tournament.
- `502` — Sheets API call failed (auth, transient, or the sheet isn't
  shared with the runtime SA).

## Configuration

Nothing tournament-specific is in the image. Two files are mounted at
startup:

- `tournaments.toml` (`TOURNAMENTS_PATH`) — slugs, display names, bracket
  names and A1 group ranges; see
  [tournaments.example.toml](tournaments.example.toml) for the format. The
  deployed file is `k8s/aoe2-groups/base/tournaments.toml` in the
  `infrastructure` repo, mounted from a ConfigMap that kustomize's
  `configMapGenerator` names after the file's hash, so editing it rolls the
  pods.
- `sheet-ids.toml` (`SHEET_IDS_PATH`) — `[sheet_ids]` table mapping each
  slug to its Google Sheets document ID; see
  [sheet-ids.example.toml](sheet-ids.example.toml). The deployed copies are
  ansible-vault-encrypted in the `infrastructure` repo at
  `ansible/roles/aoe2_groups/files/{production,staging}/sheet-ids.toml`
  (kept identical) and applied as the `aoe2-groups-secrets` k8s Secret.

The IDs are kept out of git because the upstream tournament sheets are
configured with "edit with link" sharing: knowing an ID is enough to
vandalize the data. The runtime SA is added to each sheet as Viewer
separately (see [Google service account](#google-service-account)).

Adding or editing a tournament (all in the `infrastructure` repo, except
step 3):
1. Edit `k8s/aoe2-groups/base/tournaments.toml`. New tournaments go at the
   top, since the index page lists them in file order.
2. Add `slug = "<sheet_id>"` to both vaulted files, then
   `just ansible-apply aoe2_groups`:
   ```sh
   ansible-vault edit ansible/roles/aoe2_groups/files/production/sheet-ids.toml \
     --vault-password-file ansible/.vault_pass
   ansible-vault edit ansible/roles/aoe2_groups/files/staging/sheet-ids.toml \
     --vault-password-file ansible/.vault_pass
   ```
3. Share the sheet with the runtime SA as Viewer.
4. Commit and push. Flux applies the new ConfigMap, which restarts the
   backend in both environments, and the backend then also reads the
   updated Secret. Do step 2 before this push: the backend refuses to start
   if a tournament with brackets has no sheet ID.

A *placeholder* tournament (e.g. before its sheet is ready) only needs step
1 with an empty `brackets = []`. Its endpoints return no brackets without
consulting Sheets, so no ID is required yet.

## Local development

Copy the deployed `tournaments.toml` (or the example) and
[sheet-ids.example.toml](sheet-ids.example.toml) to `./tournaments.toml`
and `./sheet-ids.toml` (both gitignored) and fill in real IDs. The proxy
uses Google Application Default Credentials. Two ways to provide them
locally:

```sh
# Option A: download a service-account key (do NOT check it in).
GOOGLE_APPLICATION_CREDENTIALS=./service-account.json cargo run

# Option B: impersonate the runtime SA with your own gcloud identity.
gcloud auth application-default login \
    --impersonate-service-account groups-proxy@aoe2-streaming.iam.gserviceaccount.com
cargo run
```

Then:
```sh
curl http://localhost:8080/api/healthz                    # → OK
curl http://localhost:8080/api/tournaments | jq           # → {"tournaments": …}
curl http://localhost:8080/api/tournaments/royal-tcc | jq # → {"brackets": …}
```

The frontend's dev server proxies `/api` to `http://localhost:8080`, see
[../frontend/README.md](../frontend/README.md).

Tests and checks:
```sh
cargo test           # unit tests, plus route tests that never call Sheets
just check           # from the repo root: fmt, clippy, cargo deny, and the frontend's checks
```

`cargo deny`'s policy is in [deny.toml](deny.toml). `unwrap`, `expect` and
`panic` are denied outside tests (Cargo.toml `[lints.clippy]`).

## Running in Docker

```sh
just image-backend    # builds the image
just run-backend      # runs it with the local config files and ./service-account.json mounted
```

## Deployment

[CI](../../.github/workflows/ci.yml) builds the binary and the site, and
the [deploy workflow](../../.github/workflows/deploy.yml) packages them as
the backend and frontend images, pushes them to GHCR and triggers the
`infrastructure` repo's deploy, which rolls them out via Flux. Every push
to `main` deploys to staging (`aoe2-groups.zetatwo.dev`, behind the login
gate); production (`aoe2-groups.zeta-two.com`) only updates on a `vX.Y.Z`
tag push (see [release.yml](../../.github/workflows/release.yml)). The k8s
manifests live in `infrastructure`'s `k8s/aoe2-groups/`.

## Google service account

Staging and production read the sheets as
`groups-proxy@aoe2-streaming.iam.gserviceaccount.com`, with a key from the
`aoe2-groups-secrets` k8s Secret. Don't delete the account: the running
backends depend on it. It has no IAM roles; its only access is the sheets
shared with it.

- **New tournament sheet**: open it, click **Share** and add the address as
  Viewer.
- **Rotate the key**:
  1. Create a new key, encrypt it for both environments and apply it, as in
     `infrastructure`'s `docs/app-setup.md`, "One-time aoe2-groups secrets
     bootstrap" (leave `sheet-ids.toml` as it is).
  2. Restart the backends, so they read the new Secret:
     ```sh
     k3s kubectl rollout restart -n aoe2-groups-staging deploy/aoe2-groups-backend
     k3s kubectl rollout restart -n aoe2-groups deploy/aoe2-groups-backend
     ```
  3. Once both show standings, delete the old key:
     ```sh
     sa=groups-proxy@aoe2-streaming.iam.gserviceaccount.com
     gcloud iam service-accounts keys list --iam-account=$sa --managed-by=user
     gcloud iam service-accounts keys delete <old key id> --iam-account=$sa
     ```
- **Create it from scratch**, e.g. in a new Google Cloud project. Then create
  a key as above and share every sheet with the new address:
  ```sh
  gcloud services enable sheets.googleapis.com --project=aoe2-streaming
  gcloud iam service-accounts create groups-proxy --project=aoe2-streaming \
    --display-name="aoe2 groups proxy runtime" \
    --description="Runtime identity for the aoe2-groups-proxy app (Sheets API access)"
  ```

## Environment variables

Read at startup:

| Var | Purpose | Default |
|---|---|---|
| `AOE2_GROUPS_SERVER__PORT` | TCP port to listen on (overrides `[server] port`). | `8080` |
| `AOE2_GROUPS_SERVER__BIND_ADDR` | Address to listen on (overrides `[server] bind_addr`). | `0.0.0.0` |
| `RUST_LOG` | Tracing env filter. | `info` |
| `TOURNAMENTS_PATH` | Path to tournaments.toml (mounted from a ConfigMap in prod). | `tournaments.toml` |
| `SHEET_IDS_PATH` | Path to sheet-ids.toml (mounted from the k8s Secret in prod). | `sheet-ids.toml` |
| `CONFIG_PATH` | Optional extra TOML config file. | `config.toml` (skipped if missing) |
| `GOOGLE_APPLICATION_CREDENTIALS` | Service-account key path (mounted from the k8s Secret in prod). | unset |

The optional `config.toml` accepts a `[server]` section to override the
above without setting env vars:

```toml
[server]
bind_addr = "0.0.0.0"
port = 8080
```
