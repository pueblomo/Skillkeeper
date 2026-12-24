# Quality gates

Status: the CI harness in the [Quality Gates workflow](../../.github/workflows/quality-gates.yml) and initial application scaffold are defined. The repository owner configured the active [Protect main ruleset](https://github.com/pueblomo/Skillkeeper/rules/30415226), requiring the `Quality Gate` status check with strict up-to-date branches, pull requests, no force pushes/deletion and no bypass actors. Full validation on the bootstrap PR is required before autonomous feature development.

## Mandatory merge gate

All changes must use a pull request. Protect main with required status check **Quality Gate**, require the branch to be current with main, prevent direct pushes/force pushes/deletions and disallow bypass where possible. The aggregate job fails for failure, cancellation, skip or missing success from any required stage. GitHub-hosted CI is separate from the self-hosted application. An owner must review changes to CI, tests, thresholds, security policy and dependency/toolchain configuration, except for strictly eligible dependency-version-only updates under the owner-authorized dependency auto-merge policy below. CODEOWNERS provides review routing, not merge protection by itself. A solo maintainer cannot approve their own PR; do not require a reviewer that cannot exist without arranging an independent reviewer or explicit owner-controlled policy process.

### Enforced CI stages

| Job | Blocking checks |
| --- | --- |
| Repository policy and secrets | actionlint, pinned-action/permission checks, Markdown reference checks, gate evaluator unit tests with negative controls, Gitleaks full Git-history scan |
| Rust quality, tests and dependencies | locked Cargo inputs, rustfmt, Clippy warnings-as-errors, no production unsafe/unwrap/expect/panic/todo/unimplemented, RustSec audit, tests, ≥80% lines and ≥75% functions, doctests, release build |
| TypeScript quality, tests and dependencies | locked npm install, audit high/critical, Prettier, ESLint zero warnings, TypeScript build checks, Vitest real tests and source coverage, Vite production build |
| CodeQL (Rust and JavaScript/TypeScript) | security-extended static analysis; SARIF evaluator fails on security severity ≥7.0 or error-level finding, malformed/missing report; review remaining findings |
| Browser integration tests | Playwright Chromium with no retries, real tests, no external Hermes |
| Container build, vulnerability scan and smoke test | compose validation, actual Docker build, nonzero numeric UID, unpacked image ≤100 MiB, Grype high/critical including unfixed, health and restart under 128 MiB memory limit with AI disabled |
| Quality Gate | Every mandatory job must succeed; no skipped/neutral bypass |

Frontend thresholds: 80% lines/statements, 75% functions/branches; zero-denominator branches/functions can only be not applicable where none exist. Coverage is a floor, not a substitute for meaningful domain assertions. Do not exclude code merely to meet thresholds. Security scans are useful signals, not proof of absence of vulnerabilities.

### Bootstrap contract (Issue #1)

Implement real backend/Cargo.toml, Cargo.lock, src/lib.rs and src/main.rs with a pinned Rust toolchain; frontend/package.json and package-lock.json, tsconfig.json, index.html, actual source, strict TypeScript configuration, ESLint/Prettier, Vitest + coverage, Playwright config defining a chromium project and real tests. Include production Dockerfile and compose.yml with explicit numeric non-root USER, default port 8080, persistent /data, /health endpoint and optional AI disabled (including SKILLKEEPER_AI_ENABLED=false). Playwright config starts a local test server with isolated data and no real Hermes. No production code is included by the quality-gate harness alone. All dev tooling must be present in lockfiles, no arbitrary downloads by test scripts. If an install lifecycle script is legitimately required, request a reviewed narrow policy change rather than disabling install controls broadly.

### AI-SDLC guardrails

See [AGENTS.md](../../AGENTS.md). AI agents may not weaken CI, coverage thresholds, tests, lint, dependency auditing or auth/owner constraints to make a task pass. Any exception requires an explicit separately reviewed policy change and recorded rationale. Test negative cases, not only happy paths. The actual GitHub ruleset/required check must be independently verified before authorizing autonomous development.

### Validation status

The evaluator has automated positive/negative controls in scripts/ci/test_gates.py. The active ruleset was verified via GitHub. Run the initial bootstrap PR and deliberately incomplete negative-control PR to demonstrate positive and negative merge behavior before progressing to feature issues. Track evidence and owner authorization in [#36](https://github.com/pueblomo/Skillkeeper/issues/36). Real resource benchmark targets below are separate from CI smoke limits.

## Dependency maintenance

[Automated dependency maintenance](dependency-maintenance.md) adds weekly Dependabot version checks, security-update PRs when enabled and daily read-only vulnerability auditing. Every dependency PR must pass the full required Quality Gate. The owner-authorized trusted-main auto-merge workflow additionally verifies genuine signed Dependabot commits, version-only changes, all reported checks and the exact head; otherwise the PR stays open for owner review. The exact workflow and evaluator fingerprints define the only contents-write exception to the workflow policy. The daily audit does not replace the required PR checks or deploy updates to a running instance.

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
