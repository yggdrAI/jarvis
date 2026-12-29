# JARVIS

Local-first AI assistant: Rust workspace in `crates/`, React app in
`apps/jarvis-ui`. Read `docs/ARCHITECTURE.md` before changing how parts talk to
each other, and keep it and `docs/ROADMAP.md` current.

## Checks

Run all of these before calling work finished:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
npm --prefix apps/jarvis-ui run lint
npm --prefix apps/jarvis-ui test
npm --prefix apps/jarvis-ui run build
```

Unit tests use a fake provider. For changes to chat or streaming, also try the
real flow through the interface to Ollama.

## Testing beside a running copy

The user often has JARVIS running on 3000 and 5173. Do not stop it. Use spare
ports with `JARVIS_PORT`, `JARVIS_ALLOWED_ORIGINS` and `JARVIS_API_URL`, and
always a temporary `JARVIS_DATA_DIR`, never the user's real database. Vite
allows only one dev and one preview server per project at a time.

## Rules

- Never run shell commands produced by a model. System actions must be typed
  tools with permissions, approval for destructive ones, and an audit log.
- The API binds to 127.0.0.1 only. Keep the checks in `guard.rs`.
- New API routes go in the `private` router in `app.rs`, and in `PRIVATE_ROUTES`
  in the tests. Read `docs/SECURITY.md` before touching authentication.
- Never log, store or return a token or pairing code, except where it is issued.
- Local inference is the default. Cloud providers are opt-in.
- Validate every API input. Clients get safe messages, details go to the log.
- Never show invented data or controls for features that do not exist.
- Ask before deleting project files, changing system configuration, or pushing.
- The user's shell is Fish. Do not give them Bash heredocs or `VAR=x cmd` lines.

## Conventions

- API code depends on the `ModelProvider` trait, not on Ollama.
- SQL stays in `jarvis-memory`, with bound parameters. Never edit a migration
  that has been committed. Add a new one.
- `qwen3:4b` always reasons. Do not send `think: false`.
- UI colours come from the semantic tokens in `src/index.css`, so both themes
  keep working.
