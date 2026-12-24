# Skillkeeper engineering guardrails

Read README.md, docs/engineering/roadmap.md, docs/engineering/quality-gates.md, docs/architecture/technical-architecture.md, and the relevant product/domain specification before working on an issue. Work on one scoped issue/branch and use a pull request against main. Do not push directly to main, merge around a failing check, or close an issue without evidence.

## Non-negotiable quality policy

- All mandatory CI jobs and the aggregate **Quality Gate** must pass. Failure, cancellation, missing input, disabled/skipped job, missing coverage or scanner output is not success.
- Implement actual tests for behavior, failure cases and the acceptance criteria. No placeholder assertions, fake coverage, skipped/focused tests, ignored errors, disabled security checks, or `continue-on-error` to make CI green.
- Do not change, weaken, remove or bypass workflows, coverage thresholds, scanners, tests, dependency lockfiles, lint configs, script checks, or protected branch rules to hide failures. Legitimate changes need an explicit separate rationale and owner review. Do not mark an exception approved yourself. Feature changes may update lockfiles with necessary pinned dependency changes and review.
- Keep production Rust free of unsafe code, unchecked unwrap/expect, panic/todo/unimplemented; use explicit errors. Warnings fail CI. Prefer small pure domain functions and explicit module boundaries.
- Keep TypeScript strict; avoid untyped escape hatches, unnecessary deps, lint disable comments, or test-only behavior in production. Tests should verify outcomes and unauthorized negative cases.
- Always enforce authenticated owner scoping on read/write/reference IDs, validate boundaries, parameterize SQL, and treat external/AI content as untrusted. Never log or commit secrets.
- Hermes is optional, asynchronous, least-privilege, and cannot write directly to the DB or auto-change mastery. Use fake provider in CI. No external model credentials in CI.
- Preserve SQLite transactions, migrations and idempotent domain events; no long DB transactions across calls. Keep runtime lightweight and one app service.
- Any discovered new security or correctness defect should be fixed or explicitly recorded as blocking, not silently waived.

## Owner-authorized dependency auto-merge

- The sole automated merge exception is an authentic, signed Dependabot dependency-only PR that passes every applicable check, the full Quality Gate and existing branch protection on the exact head. Human changes, source changes, CI policy and toolchain migrations remain subject to owner review.
- The dedicated trusted-main Dependency Auto-Merge workflow may use a short-lived repository contents-write token to perform a SHA-guarded squash merge through GitHub. It must not execute PR code, consume PR artifacts, use a bypass identity, or access the deployed server. Changes to the merger, its permissions/fingerprint, allowlist or acceptance conditions require separate owner review; agents must not expand the exception.

## PR evidence

Include issue link, acceptance criteria addressed, exact test commands/results, relevant edge cases, dependency/security changes, and resource impact. Do not claim tests ran if they did not. No self-certification for policy changes. Human owner reviews sensitive changes. Ensure the actual protected-branch status check is configured before feature agents are authorized.
