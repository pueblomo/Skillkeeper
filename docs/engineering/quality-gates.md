# Quality gates

Status: proposed engineering acceptance criteria. These are targets, not measured performance or claims of an implemented application.

## Resource budget

Measure the release build on a low-resource ARM64 system (e.g. Apple Silicon Linux container) with documented configuration, representative seeded data, and no competing artificial load. Record environment, database size, concurrency, tooling and sample window. Report app/container metrics separately from Docker VM, host and Hermes inference; do not treat them as total system usage.

| Metric | Initial target |
| --- | --- |
| Idle application container memory | ≤ 50 MB |
| Typical interactive use | ≤ 128 MB |
| Idle CPU utilization | ≤ 1% (define one-core normalization in test) |
| Runtime image size | ≤ 100 MB (state compressed or unpacked; establish baseline) |
| AI concurrency | 1 default |
| Required application services | 1 app container; optional existing Hermes endpoint |

Establish baseline and repeatable measurement protocol in early slices; refine budgets only with documented evidence. Resource targets exclude remote/local Hermes inference and shared host overhead. Avoid unnecessary polling, broad scans, large responses, unbounded upload buffering or AI context. Use pagination, selective indexes, async jobs, bounded queues and lazy graph loading. Native ARM64 support is mandatory; AMD64 release builds for portability.

## CI baseline

- Rust formatting, clippy/lint, unit and integration tests, release build.
- Frontend formatting/lint, TypeScript checks, unit tests and static production build.
- Dependency audit (known vulnerabilities), no secrets in source, validate lockfiles.
- Contract tests and documentation link check, reproducible container build.
- Playwright critical journeys using test database and controllable Hermes fake.
- Enforce domain boundaries (dependency/module tests or compiler visibility) and add regression tests for fixed defects.
- Migration test for clean install and representative upgrade. Test Docker smoke/health/restart.

## Domain invariant tests

- Every operation enforces ownership; cross-user IDs fail, including links, queries, uploads and context.
- Skill graph rejects self-edges, cycles including cross-skill, duplicate links and stale changes.
- Unassessed is distinct from level 0; level boundaries validated; only confirmed assessments update mastery.
- Completed sessions/reviews/quests/accepted suggestions are idempotent.
- XP ledger cannot double reward event or previously awarded milestone; XP has no write access to mastery.
- Archived resources and competencies preserve history and are omitted from normal suggestions.
- Recommendations respect time, active status, scope and optional preferences, explain reason and permit alternate; no work required from Hermes.
- Review rescheduling persists; no XP penalty or mastery decay after inactivity.
- File metadata and actual storage lifecycle, validation and backup integrity.

## AI gates

- Hermes optional; test no configuration, unavailable endpoint, authentication failure, timeout, malformed response, schema failure, stale revision, cancellation and restart.
- Schema and business validation before writes, explicit user review/approval, no arbitrary execution or direct DB changes; AI never autonomously changes mastery.
- Reject unauthorized references, cycles and abusive payloads; cap response, context and queue sizes; treat resource text as untrusted.
- Verify retries do not duplicate jobs or suggestions; use mock provider in CI. Optional live compatibility smoke test not a default dependency.
- Store secrets server-side, least-privilege profile, scoped context and consent; no credentials or private prompt data in logs/public artifacts.

## Security and operations

- Auth and authorization tests; first-run setup safe, cookie/session protections and rate limits appropriate for deployment. Validate paths/size/types for uploads and protect downloads.
- Document private network/TLS assumptions; container runs unprivileged with persistent local data and least access. AI endpoint configured only by trusted administrator.
- Data export contains all relevant user-owned records and attachments, with format/schema version. Exclude secrets.
- Consistent SQLite backup plus attachments; restore on fresh install and verify counts/checksums, graph/history, login access and no unexpected jobs. Document recovery.
- Test restart and migration, readiness without Hermes, bounded background jobs, clear failures in logs/UI.

## Definition of done per issue

Acceptance criteria covered by tests or documented manual verification, implementation scoped to slice, relevant contracts and docs updated, no new unresolved critical security or correctness defects, CI green, no unnecessary dependency/resource regressions.

## MVP release checklist

- [ ] All P0 epics and slices implemented and tested.
- [ ] Complete learner journeys for practical, creative and technical skills.
- [ ] Optional Hermes initial and adaptive generation works when configured, manual fallback when unavailable.
- [ ] No destructive autonomous changes or XP duplication.
- [ ] Clean install/upgrade, restart persistence, export and restore verified.
- [ ] Mobile and desktop usability, graph list fallback, accessibility basics.
- [ ] Resource budgets measured and any deviation accepted/documented.
- [ ] ARM64/AMD64 images, setup/config/backup docs and versioned release.
- [ ] Project license selected before distributing as open source.
