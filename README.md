# Skillkeeper

> A lightweight, self-hosted personal learning platform that helps you acquire real-world skills, retain knowledge, and decide what to learn next.

Skillkeeper combines personal learning management, competency graphs, knowledge management, deliberate practice, and moderate RPG-inspired progression. It supports both theoretical and practical domains, from programming to music and visual arts.

The learner owns their data and their learning path. A configurable Hermes Agent can propose improvements, but the core learning loop works without AI.

**Status:** Early application (S1). The Rust server, compiled React shell, health endpoint, container definition, first-run sign-in, skills and competencies (create, edit, pause, archive, link), recommended prerequisites between competencies with a graph view, an exercise library (create, edit, archive, filter, link to competencies), practice sessions (start, time, finish with a result, abandon, history) with files as evidence (upload, download, remove), mastery (own criteria per level, confirmed self-assessments, history), and a knowledge inbox (quick capture of links, books, notes and questions, tags, competency links, files) are available. Other learning features are not implemented yet; use this build for development only.

## Product principles

- Learn by doing: minimize the effort required to begin a useful learning activity.
- Adaptive progression: grow the curriculum just in time rather than producing a giant syllabus.
- Meaningful progression: XP measures activity; mastery measures demonstrated or self-assessed competency.
- Flexible planning: no mandatory schedules, streaks, penalties, or leaderboards.
- User control: AI suggestions are reviewed before they change the curriculum.
- Lightweight self-hosting: one application container, embedded SQLite, no mandatory external database or AI service.

## Documentation

| Document | Purpose |
| --- | --- |
| [Product vision](docs/product/vision.md) | Scope, users, principles and decisions |
| [MVP specification](docs/product/mvp.md) | Epics, features, benefits, user stories and acceptance criteria |
| [Competency system](docs/product/competency-system.md) | Skill graph, mastery, assessment and progression |
| [User journeys and UX](docs/product/user-experience.md) | Navigation, screens, interaction flows and design direction |
| [AI learning engine](docs/architecture/ai-learning-engine.md) | Hermes integration, adaptive curriculum, recommendations and guardrails |
| [Domain model](docs/architecture/domain-model.md) | Module ownership, entities, relationships and invariants |
| [Technical architecture](docs/architecture/technical-architecture.md) | Rust/Axum, SQLite, React, APIs, deployment and security |
| [Architecture decisions](docs/architecture/decisions.md) | Decision records and rationale |
| [Delivery roadmap](docs/engineering/roadmap.md) | Vertical slices, dependencies and MVP release scope |
| [Quality gates](docs/engineering/quality-gates.md) | Engineering standards, tests, resource targets and release criteria |
| [Dependency maintenance](docs/engineering/dependency-maintenance.md) | Scheduled dependency updates, security audits and review process |

## Proposed technology stack

Rust, Axum, Tokio, SQLx, SQLite, React, TypeScript, Vite, Tailwind CSS, React Flow and Hermes Agent. The production frontend consists of static assets served by the Rust application.

The runtime is one Rust process serving compiled frontend assets. SQLite is embedded and holds accounts and sessions. Hermes support is planned in a later issue.

## Run the bootstrap

Prerequisites: Docker Engine/Desktop with Compose v2. From the repository root, choose a setup token of at least 16 characters:

```sh
export SKILLKEEPER_SETUP_TOKEN="$(openssl rand -hex 16)"
echo "$SKILLKEEPER_SETUP_TOKEN"
docker compose up --build -d
curl --fail http://127.0.0.1:8080/health
docker compose ps
```

Open http://127.0.0.1:8080. The health endpoint returns `{"status":"ok"}` when the HTTP process is running. It does not assert database or AI readiness; the field `failedEvents` and `"status":"degraded"` are described under [Domain events](#domain-events). The container runs as UID/GID 10001, uses a read-only root filesystem in Compose, and keeps the SQLite database and uploaded files on a named volume at `/data`. `docker compose down` stops the service without deleting the data volume. Keep the port local/private and do not expose it publicly. No Hermes connection is made.

### Domain events

Completed sessions and confirmed assessments are stored as events in the same transaction as the change. A worker delivers each event to each consumer at least once, with at most five attempts (waits of 10 s, 1 min, 5 min and 30 min). This build has no consumer yet, so events only wait.

Each failed attempt is logged. When deliveries are given up, `/health` adds their number as `failedEvents`; if it cannot count them, the status is `degraded` (still HTTP 200). To retry them after fixing the cause, stop the server and run this on `skillkeeper.db`:

```sql
UPDATE event_deliveries SET attempts = 0, next_attempt_at = 0 WHERE done_at IS NULL AND attempts >= 5;
```

### First-run setup

Open the app, enter the setup token and choose a username (3–64 characters) and password (12–128 characters). This creates the only account; setup is then closed, and you can remove the token. Without a token setup is disabled. There is no default password, no password reset and no second account yet.

The session cookie is `Secure` by default and lasts 7 days. Browsers drop it over plain HTTP on a LAN address (Safari also on `http://localhost`): use HTTPS, or set `SKILLKEEPER_COOKIE_SECURE=false` and accept that the session travels unencrypted. Setup and sign-in share a limit of 10 attempts per minute for the whole server.

## Local development

Prerequisites: Rust 1.100.1 (via the checked-in toolchain file), Node.js 24 and npm. First compile the frontend:

```sh
cd frontend
npm ci --ignore-scripts
npm run build
cd ../backend
cargo run --locked
```

The Rust server reads `SKILLKEEPER_BIND_ADDR` (default `127.0.0.1:8080`) and `SKILLKEEPER_STATIC_DIR` (default `../frontend/dist`, relative to the process working directory). It fails to start if the compiled index is missing or empty. `SKILLKEEPER_DATA_DIR` (default `../data`) holds `skillkeeper.db` and the uploaded files in `attachments/`. Back up both together, with the server stopped. `SKILLKEEPER_MAX_UPLOAD_MB` (default `25`, a whole number from 1 to 1024) limits the size of one file. `SKILLKEEPER_SETUP_TOKEN` enables first-run setup (unset or empty: disabled; shorter than 16 characters: startup fails). `SKILLKEEPER_COOKIE_SECURE` is `true` (default) or `false`. `SKILLKEEPER_AI_ENABLED=false` is reserved for later optional integration; there is no AI execution in this build. For frontend hot reload, start `npm run dev` in `frontend/` while the Rust server is running; Vite proxies `/health` and `/api` to port 8080.

Run the local checks from each directory:

```sh
# backend/
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo test --locked
cargo llvm-cov --locked --workspace --all-features --all-targets --fail-under-lines 80 --fail-under-functions 75
cargo build --locked --release

# frontend/
npm run format:check
npm run lint
npm run typecheck
npm run test:coverage
npm run build
npm audit --audit-level=high
./node_modules/.bin/playwright install chromium
npm run test:e2e
```

The coverage command requires `cargo-llvm-cov`; Playwright starts an isolated Rust server on port 4173 and serves real compiled assets. The complete CI, including dependency audits, CodeQL, Gitleaks and container scan, is specified in the [quality gates](docs/engineering/quality-gates.md).

## License

A project license has not yet been selected.
