# Architecture decision records

Consolidated planning decisions. "Selected" reflects current design direction; not yet implemented or benchmarked. Specific libraries/thresholds may change with evidence. Supersedes earlier conversational Spring Boot/PostgreSQL proposals.

| ADR | Status | Decision |
| --- | --- | --- |
| ADR-001 | Selected | Modular monolith, not microservices |
| ADR-002 | Selected | Embedded SQLite, not mandatory PostgreSQL |
| ADR-003 | Selected | Existing Hermes Agent for AI runtime |
| ADR-004 | Selected | Per-owner directed acyclic competency graph |
| ADR-005 | Selected | Separate mastery, XP, and quest completion |
| ADR-006 | Selected | User approval for AI domain changes |
| ADR-007 | Selected | Deterministic recommendations with AI assistance |
| ADR-008 | Selected | Persistent asynchronous AI jobs |
| ADR-009 | Proposed | Transactional outbox and idempotent handlers |
| ADR-010 | Selected | Single-container self-hosting and private access |
| ADR-011 | Selected | Rust/Axum backend and compiled React frontend |
| ADR-012 | Selected | Flexible planning and no punitive mechanics |
| ADR-013 | Proposed | Local attachment files and consistent backup |
| ADR-014 | Selected | Token-protected first-run setup and server-side sessions |

## Rationale and consequences

- **ADR-001:** Modular monolith reduces operational overhead while preserving explicit context boundaries. Enforce module access through typed ports; avoid service decomposition until justified.
- **ADR-002:** SQLite requires no separate database service, appropriate to single-host/limited concurrency. Use WAL, short writes, consistent backup. Accept one writer and avoid network filesystems. PostgreSQL may be reconsidered if measured concurrency requires it.
- **ADR-003:** Reuse the user's configurable Hermes installation to avoid building an agent runtime. Separate least-privilege profile recommended; verify installed endpoint support. Core learning functions do not require AI availability.
- **ADR-004:** Reusable competencies can belong to several skills. Dependency graph must be acyclic; prerequisites guide rather than lock activity. Preserve IDs/history and revalidate mutations.
- **ADR-005:** XP rewards activity, mastery is explicitly assessed, Quest measures objectives. No automatic mastery from XP or time. Retention/review status separate.
- **ADR-006:** AI proposes structured, scoped changes with reasons/revisions; user reviews and edits. Server validates and applies atomically; no autonomous destructive or mastery edits.
- **ADR-007:** Deterministic ranking and reviews remain quick, explainable and usable without model calls. Hermes generates missing content and interprets gaps. Weights and triggers are unvalidated heuristics.
- **ADR-008:** Slow or offline local inference cannot stall learning. Persist jobs with deduplication, bounded retries, cancellation and recovery. Default one parallel job.
- **ADR-009:** Transactional event/outbox for reliable async side effects with idempotent consumers, no external broker. Avoid event sourcing or unnecessary abstraction for simple commands.
- **ADR-010:** One app container with local volume, ARM64/AMD64 builds, separate optional existing Hermes service. No required external database, Redis, broker, Node runtime or proxy service.
- **ADR-011:** Rust/Axum/Tokio/SQLx choice prioritizes resource limits; React/TypeScript build output served by backend. Go considered; Spring Boot superseded. Validate actual footprint.
- **ADR-012:** No mandatory schedule, streak penalties, leaderboards or progress loss after pauses. Moderate optional RPG mechanics.
- **ADR-013:** Store binary attachments outside database with metadata, safe keys, limits, consistent backup and restore, and explicit retention/deletion.
- **ADR-014:** The operator sets a setup token; only the first account can be created, with no default credentials and no public registration. Argon2id passwords. Opaque random session tokens in an HttpOnly, SameSite=Strict, Secure cookie, stored only as SHA-256, with a 7-day absolute lifetime, server-side revocation and a per-session CSRF token. A global attempt limit means anyone who reaches the port can delay sign-in by up to a minute. No password change or reset yet.

Further decisions: license; review algorithm and XP levels; concrete import/export schema; dependency and version choice at implementation; resource measurement protocol. Amend ADRs with consequences and evidence rather than silently changing the baseline.
