# Technical architecture

Status: proposed implementation architecture following the explicit lightweight technology decision. Replaces earlier Spring Boot/PostgreSQL proposals. Application should run natively on ARM64 and in one container with an existing remote or local Hermes endpoint.

## Stack

| Component | Choice |
| --- | --- |
| Backend | Rust, Axum, Tokio |
| Database | SQLite embedded, SQLx and versioned SQL migrations |
| Serialization | Serde |
| HTTP integration | Reqwest |
| Static serving/middleware | tower-http |
| API spec | OpenAPI (Utoipa candidate) |
| Graph validation | petgraph candidate or small explicit DFS |
| Logs/errors | tracing, thiserror |
| Password hashing | Argon2id |
| Frontend | React, TypeScript, Vite, Tailwind, shadcn/ui, React Flow, TanStack Query candidates |
| Tests | Rust unit/integration, Vitest, Playwright |
| CI | GitHub Actions |
| AI Runtime | existing Hermes Agent installation |

Pin versions during bootstrap, audit dependencies and avoid unnecessary runtime features. No JVM or running Node process, separate DB, broker, vector store, reverse proxy or Kubernetes required. Frontend assets compiled during image build, delivered by Axum. Alternative Go was considered; Rust chosen for resource-focused deployment and typed domain logic.

## Structure

```text
backend/
  src/
    identity/
    curriculum/
    knowledge/
    practice/
    mastery/
    learning/
    quests/
    gamification/
    ai/
    journey/
    infrastructure/
  migrations/
  tests/
  Cargo.toml
frontend/
  src/
    app/
    pages/{today,skills,library,quests,journey}/
    features/
    entities/
    shared/
    api/
deployment/
docs/
Dockerfile
compose.yml
```

A modular monolith; modules expose typed internal ports/commands/queries. Complex modules can separate domain/application/infrastructure/api, straightforward CRUD need not add unnecessary layers. Domain does not depend on HTTP, SQLite clients or Hermes transport. No direct access to other modules' repositories. Use typed application errors and consistent HTTP responses.

## SQLite and storage

- Local persistent volume, not a network filesystem. SQLite WAL allows overlapping readers and a single writer; maintain short transactions and bounded connection pool. See [SQLite WAL](https://www.sqlite.org/wal.html).
- Enable foreign keys per connection, configure busy timeout, appropriate durability/synchronous policy; test write contention and migrations. Validate graph changes and revision in one write transaction.
- Files stored under controlled local attachment keys; metadata in DB. Stream inputs, enforce size/type limits, reject path traversal. Coordinate attachment lifecycle with DB and cleanup.
- SQLx migrations, relational tables, constraints and selective indexes. FTS5 when needed for notes. Avoid full table scans per job or dashboard render.
- Use SQLite-supported consistent backup (e.g. online backup API) with synchronized attachment manifest, not naive copy of the active DB. Document restore and test it, including migrations and attachments.
- SQLite scope is a single application instance/host; no distributed writes. Revisit only if real multi-user concurrency warrants a different DB.

## Runtime architecture

```mermaid
flowchart TD
  U[Browser/PWA] -->|HTTPS via private access| A[Axum application]
  A --> F[Compiled React static assets]
  A --> M[Modular domain services]
  M --> D[(SQLite local volume)]
  M --> O[Persistent outbox and AI job worker]
  M --> B[Attachment storage]
  O -->|Server-side API| H[Existing Hermes agent]
```

A single app process coordinates persistent jobs, bounded idle polling with wakeups/backoff, and event handlers. Start with one AI job in flight and configurable resource limits. Do not hold transactions across network calls. AI work optional and asynchronous. No continuous model inference in the application.

## API design (illustrative, versioned)

Prefix /api/v1. JSON, stable error codes and validation details; pagination for collections, authorization/owner binding, conditional/revision checks on graph changes, explicit idempotency where appropriate.

| Method | Route |
| --- | --- |
| POST / GET | /skills |
| GET | /graph |
| POST | /competencies |
| POST | /competencies/{id}/prerequisites |
| POST | /exercises |
| POST | /sessions |
| POST | /sessions/{id}/complete |
| GET / PUT | /competencies/{id}/rubric |
| GET / POST | /competencies/{id}/assessments |
| GET | /recommendations |
| POST | /reviews/{id}/complete |
| POST | /quests |
| POST | /quests/{id}/complete |
| POST | /ai/jobs |
| GET | /ai/jobs/{id} |
| POST | /ai/jobs/{id}/cancel |
| GET | /suggestions |
| POST | /suggestions/{id}/accept |
| POST | /suggestions/{id}/reject |
| GET | /journey |
| GET | /export |

Additional lifecycle and knowledge routes developed per slice. Generate frontend API types from a checked versioned contract or enforce contract parity in tests. Sessions, review, assessment, quests and accepting suggestions are commands with business validations, not direct generic table writes.

## Deployment and configuration

- Multi-stage Docker build; compile backend and frontend during build, minimal non-root runtime; publish native Linux ARM64 and AMD64 images. Persist /data on local storage. Do not run dev servers in production.
- One compose app service with port and persistent volume; no embedded AI model. Existing Hermes reached over a private authenticated URL. TLS can be handled by the user's existing reverse proxy/Tailscale setup rather than an extra required service.
- Health/readiness checks cover app and DB, not availability of optional Hermes. Separate AI connectivity status.
- Configuration: data path, bind/port, trusted origin/base URL, AI endpoint and auth secret, timeout, concurrency and retention, runtime logging; fail closed on missing production auth config.
- Clean install and upgrade documentation, backup/export and restore procedures; do not expose credentials in exported data or logs. Test no unexpected persistence in container layer.

## Security

Application auth in addition to private network access. Locally managed users initially, secure password hashing; session expiry and revocation, secure HttpOnly cookie where appropriate, CSRF defenses, sane rate limits and authorization on every read/write. Owner ID from authenticated context, not arbitrary body. First-run registration/admin provisioning safe by design; no default shared password. Explicitly protect uploads/downloads and graph/import validation. Use secrets server-side. Scope all AI context by owner/consent. Treat AI and external content as untrusted; no terminal access, execution, or unapproved mutations. OIDC is optional later.

## Resource goals

See [quality gates](../engineering/quality-gates.md). No claimed benchmarks yet. Measure idle/active application container, disk and latency independently of Hermes and shared Docker overhead. Consider using lower-memory settings or native service if actual measurements require it. No unnecessary background scans or large unbounded contexts.
