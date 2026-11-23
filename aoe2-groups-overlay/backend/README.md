# aoe2-groups-proxy

Tiny Rust+Axum HTTP proxy that fetches tournament standings from Google
Sheets on behalf of the [groups overlay](../frontend) frontend. Runs on
the k3s cluster managed by the `infrastructure` repo, authenticates to
Sheets as a service account, and lets the frontend drop its public API key.

## API

- `GET /healthz` → `OK`
- `GET /tournaments/:slug` → `{ "brackets": [BracketStanding, …] }`

`BracketStanding` matches the frontend types in
[`standings.ts`](../frontend/src/stores/standings.ts):

```jsonc
{
  "brackets": [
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
  ]
}
```

Status codes:
- `404` — slug not in [tournaments.toml](tournaments.toml).
- `502` — Sheets API call failed (auth, transient, or the sheet isn't
  shared with the runtime SA).

## Config split

Two files feed the proxy at startup:

- [tournaments.toml](tournaments.toml) — slugs, bracket names, A1 group
  ranges. Checked into git, baked into the Docker image. Editing it
  requires a new image (CI rebuilds on push to `main`).
- `sheet-ids.toml` — `[sheet_ids]` table mapping each slug to its Google
  Sheets document ID. **Not in this repo.** The deployed copies are
  ansible-vault-encrypted in the `infrastructure` repo at
  `ansible/roles/aoe2_groups_proxy/files/{production,staging}/sheet-ids.toml`
  (one per environment, kept identical), applied as the
  `aoe2-groups-proxy-secrets` k8s Secret and mounted at
  `/etc/aoe2-groups-proxy/sheet-ids.toml`. Locally, copy
  [sheet-ids.example.toml](sheet-ids.example.toml) and fill in real IDs.

The split exists because the upstream tournament sheets are configured with
"edit with link" sharing — knowing an ID is enough to vandalize the data.
Keeping IDs out of git removes one disclosure path; the runtime SA's
implicit access (the SA is added as Viewer separately, see
[../terraform/README.md](../terraform/README.md)) is what authorizes reads.

Adding or editing a tournament:
1. Edit `tournaments.toml` (slug + brackets); push to `main`.
2. In the `infrastructure` repo, add `slug = "<sheet_id>"` to both vaulted
   files, then commit and `make ansible-apply`:
   ```sh
   ansible-vault edit ansible/roles/aoe2_groups_proxy/files/production/sheet-ids.toml \
     --vault-password-file ansible/.vault_pass
   ansible-vault edit ansible/roles/aoe2_groups_proxy/files/staging/sheet-ids.toml \
     --vault-password-file ansible/.vault_pass
   ```
   The proxy reads the file only at startup, so restart the deployments
   afterwards if the image didn't change
   (`kubectl -n aoe2-groups-proxy rollout restart deploy/aoe2-groups-proxy`,
   same for `aoe2-groups-proxy-staging`).
3. Share the sheet with the runtime SA as Viewer.

Adding a *placeholder* tournament (e.g. before its sheet is ready) only
needs step 1 with an empty `brackets = []`. The handler short-circuits to
`{"brackets":[]}` without consulting Sheets, so no ID is required yet.

## Local development

The proxy uses Google Application Default Credentials. Two ways to provide
them locally:

```sh
# Option A: download a service-account key (do NOT check it in).
GOOGLE_APPLICATION_CREDENTIALS=./service-account.json \
    SHEET_IDS_PATH=./sheet-ids.toml cargo run

# Option B: impersonate the runtime SA with your own gcloud identity.
gcloud auth application-default login \
    --impersonate-service-account groups-proxy@aoe2-streaming.iam.gserviceaccount.com
SHEET_IDS_PATH=./sheet-ids.toml cargo run
```

(`./sheet-ids.toml` is a gitignored copy of
[sheet-ids.example.toml](sheet-ids.example.toml) with real IDs filled in.)

Then:
```sh
curl http://localhost:8080/healthz                # → OK
curl http://localhost:8080/tournaments/ttlc2 | jq  # → {"brackets": …}
```

`tests`:
```sh
cargo test           # parse + config unit tests
cargo clippy --all-targets --tests -- -D warnings
cargo fmt --check
```

## Running in Docker

```sh
make                  # builds the image
make test             # runs locally with ./service-account.json mounted
```

`make test` exposes port 8080 and points the container at a SA key file in
the project root.

## Deployment

The [backend-deploy workflow](../../.github/workflows/backend-deploy.yml)
builds the image, pushes it to GHCR and triggers the `infrastructure`
repo's deploy, which rolls it out via Flux. Every push to `main` deploys to
staging; production only updates on a `vX.Y.Z` tag push (see
[release.yml](../../.github/workflows/release.yml)). The k8s manifests live
in `infrastructure`'s `k8s/aoe2-groups-proxy/`; the runtime service account
is managed by Terraform here — see [../terraform/README.md](../terraform/README.md).

## Environment variables

Read at startup:

| Var | Purpose | Default |
|---|---|---|
| `PORT` | TCP port to listen on. | `8080` |
| `ALLOWED_ORIGINS` | Comma-separated CORS origins. Empty → `*`. | empty |
| `RUST_LOG` | Tracing env filter. | `info` |
| `TOURNAMENTS_PATH` | Path to tournaments.toml. | `tournaments.toml` |
| `SHEET_IDS_PATH` | Path to sheet-ids.toml (mounted from the k8s Secret in prod). | `/etc/aoe2-groups-proxy/sheet-ids.toml` |
| `CONFIG_PATH` | Optional extra TOML config file. | `config.toml` (skipped if missing) |
| `GOOGLE_APPLICATION_CREDENTIALS` | Service-account key path (mounted from the k8s Secret in prod). | unset |

The optional `config.toml` accepts a `[server]` section to override the
above without setting env vars:

```toml
[server]
bind_addr = "0.0.0.0"
port = 8080
allowed_origins = ["http://localhost:5173", "https://aoe2streaming.zeta-two.com"]
```
