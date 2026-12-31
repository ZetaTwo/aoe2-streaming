# Age of Empires 2 - Streaming Utilities

[![CI](https://github.com/ZetaTwo/aoe2-streaming/actions/workflows/ci.yml/badge.svg)](https://github.com/ZetaTwo/aoe2-streaming/actions/workflows/ci.yml)

This repository contains various things that are useful if you want to stream Age of Empires 2 matches.

- [Streaming Overlay for Map and Civ Drafts](aoe2cm-obs)
- [Streaming Overlay for Tournament Groups](aoe2-groups)
- [Streaming Overlay for Player Head-to-Head](aoe2insights-overlay)
- [AoE2 Replay File Type Association](aoe2record-association)
- [Capture Age Sound Event Hooking](cade-hooking)

## Checks

`just check` runs every static check on [aoe2-groups](aoe2-groups) without
the test suites: `cargo fmt --check`, clippy with warnings denied,
`cargo deny` (policy in [deny.toml](aoe2-groups/backend/deny.toml)), oxfmt,
oxlint and ESLint on the frontend, its type check, and `pnpm audit`. CI runs
the same checks, and a failure blocks the deploy. Run them before every push
with a git hook, once per clone:

```sh
just install-hooks     # sets core.hooksPath to .githooks
```

`git push --no-verify` skips it for one push.
