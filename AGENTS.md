# AGENTS.md

A link-in-bio app.

- `web/`: Astro. Bun installs, builds and serves it. No API routes here.
- `api/`: Rust (axum, tokio). All data, auth and business logic.
- `factory/`: the board, dashboard and backlog for `/factory`, which builds a feature from spec to merge. Its steps are in `.claude/skills/factory/SKILL.md`.

## Commands

Use `bun` and `bunx`, never npm, pnpm or yarn.

`make check` at the root runs these for each folder that exists:

- `web/`: `bunx astro check`, `bun run build`, `bun test`
- `api/`: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`
- `factory/`: `bun test`

`make dev` runs both: the page at `http://127.0.0.1:8082/learnwithparam`, the API on 8083.
Set `WEB_PORT` and `API_PORT` to change them, such as to run a worktree beside `main`.
`API_ADDR` sets where the API listens, and `API_URL` tells `web/` where to find it.
`STATS_PASSWORD` opens the stats page at `/stats`, with any username. Under 32 characters, or unset, nobody can open it.
`DATABASE_PATH` sets the SQLite file for clicks. The default is `clicks.db` where the API runs, so `api/clicks.db`.

`make factory` serves the dashboard at `http://127.0.0.1:8084/dashboard.html`. `make dev` does not start it, so run both to see everything.
The port is fixed. If that URL already responds, the dashboard is running: use it, do not start another.

A weekly scheduled task is planned to run `/factory remote` in the cloud and open one PR. Spec 03 describes it, and it is created by hand after that spec is merged.

Done means `make check` passes with no warnings and you ran the changed page or route.

## Read before writing

- `coding_standard.md`: any code.
- `design.md`: any UI.
