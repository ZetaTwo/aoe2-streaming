# aoe2-groups frontend

Vue 3 + Vite single-page app: the index pages (tournament list at `/`,
bracket list at `/<tournament>`) and the standings overlay
(`/<tournament>/<bracket>`, or `/<tournament>/all`). See the
[README one level up](../README.md) for what the overlay does, the OBS
setup instructions, and the CSS customization classes. See
[CONTRIBUTE.md](CONTRIBUTE.md) for IDE setup and tooling recommendations.

In the cluster it's packaged in a Caddy image ([Dockerfile](Dockerfile),
[Caddyfile](Caddyfile)) that serves `index.html` for every path that isn't
a file, so the client-side routes work when opened directly. The API is
same-origin under `/api`.

## Project Setup

```sh
pnpm install
```

## Local Dev Data

The app needs one data source, configured via env vars in a gitignored
`.env.development` file — copy [.env.development.example](.env.development.example)
to get started (Vite loads `.env.development` automatically for `pnpm dev`):

- **Real backend** — the dev server proxies `/api` to a running
  [backend](../backend/README.md), `http://localhost:8080` by default
  (`cargo run`; see its README for setup, which needs Google Sheets
  credentials). Set `VITE_API_PROXY_TARGET` to use another URL.
- **Mock data** — set `VITE_USE_MOCK_DATA="true"` to skip the backend
  entirely and render static fixtures
  ([src/mocks/standings.ts](src/mocks/standings.ts)): one tournament,
  `mock`, whose brackets are the fixture's. No backend, Google Sheets
  access, or network needed — the quickest path for CSS/layout work, e.g.
  `http://localhost:5173/mock/Pikemen`.

## Compile and Hot-Reload for Development

```sh
pnpm dev
```

## Type-Check, Compile and Minify for Production

```sh
pnpm build
```

## Run Unit Tests with [Vitest](https://vitest.dev/)

```sh
pnpm test:unit
```

## Lint with [ESLint](https://eslint.org/)

```sh
pnpm lint
```
