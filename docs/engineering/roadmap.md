# Delivery roadmap

Planning baseline, not a commitment to dates or completed work. Develop vertical slices so every increment is deployable and testable. Dependencies are ordered, but use short feedback loops and avoid implementing every planned entity upfront. P0 and P1 scope defined in the [MVP specification](../product/mvp.md).

## S0 — Quality gate foundation (precondition)

- [#36 — Enforce protected main and prove quality gates before autonomous development](https://github.com/pueblomo/Skillkeeper/issues/36). The workflow and policy tests are committed; the initial GitHub Actions run [failed closed as intended](https://github.com/pueblomo/Skillkeeper/actions/runs/51560325807) because the app does not exist yet, while repository policy, workflow syntax and secret scan passed.
- Configure branch protection and verify a blocked merge on a deliberately failing PR. Complete only the minimal owner-approved S1 bootstrap (#1) to demonstrate that the full gate passes on real code. No autonomous feature work (#2 onward) before both #36 and #1 are complete.

## P0 vertical slices

| Slice | Deliverable | Primary benefit | Exit criteria |
| --- | --- | --- | --- |
| S1 My first skill | Rust/React build, migrations, auth, app shell, create skill and competency, deploy | First real user flow | Clean compose install, authenticated CRUD, owner isolation, graph membership, health check, initial tests |
| S2 My first practice | Exercise library, free/defined sessions, outcome, optional reflection | Actual learning starts | Start/complete/replay safe; session history; persisted through restart |
| S3 My first progression | Mastery rubrics and self-assessment, XP ledger, basic Journey | Progress and motivation | Assessment history; XP once; no mastery changed by practice/XP; pause/resume history |
| S4 My first knowledge | Quick Capture/inbox, linked resources/notes/search, flashcards/reviews | Connect theory and practice | Save unassigned, retrieve by competency, review schedule/outcome and search |
| S5 My first recommendation | Rules, preferences, gap signals, reviews and Today dashboard | Eliminate decision friction | Time/skill/status filtering, explainable candidates, empty/returning states, no Hermes dependency |
| S6 My first quest | Outcome-oriented goals, objectives, links, completion and rewards | Real-world application | Objective tracking and confirmed rewarding completion, no double reward |
| S7 My first AI path | Hermes adapter, configuration, background jobs, prompts, schema, initial curriculum and exercise draft | Reduce syllabus work | Valid initial path preview, acceptance and rejection, safe fallback and fake/live contract tests |
| S8 Adaptive learning | Bounded dynamic proposals, graph revision/validation, dedup and gap interpretation | Adaptive learning | Safe extension/reuse, validated diff, stale rejection, failure/cancellation, no autonomous mutations |
| S9 Release readiness | Complete export, backup/restore, docs, ARM64/AMD64 release images, performance and security checks | Usable self-hosted release | All P0 stories complete; E2E and quality gates verified; three representative domain journeys pass |

The S1 bootstrap must satisfy the existing [mandatory quality gates](quality-gates.md) before domain features begin. Implement the security foundation, DB migrations and health checks in S1. Durable event/outbox and job mechanics are introduced when needed by subsequent slices. Store no live secrets in git. Include mobile UX, empty/loading/error states and tests in each relevant slice.

## P1 after MVP

Full contextual AI tutor, resource mapping, rich reflection/assessment assistance, generated quests, reusable templates, richer achievements/analytics, offline sync, OIDC, MCP read/proposal tools, integrations with knowledge and flashcard services. Prioritize based on actual use rather than implementing speculative platform features.

## Engineering issue contract

Create small actionable issues scoped to one deliverable with:
- Title and stable Epic/Slice reference.
- User story or technical need.
- Business value.
- In scope / explicitly out of scope.
- Technical requirements and affected module.
- Acceptance criteria and test cases.
- Dependencies and relevant ADRs/quality gates.

The initial P0 engineering backlog is now tracked in [GitHub Issues](https://github.com/pueblomo/Skillkeeper/issues). Each issue includes scope, benefit, acceptance criteria, test requirements, dependencies and specification links. The issue titles encode priority and vertical slice; refine task size as implementation progresses.

## Implementation issue index

| Slice | Issue | Depends on |
| --- | --- | --- |
| S0 | [#36 — Enforce protected main and prove quality gates](https://github.com/pueblomo/Skillkeeper/issues/36) | Owner-approved #1 for positive validation |
| S1 | [#1 — Bootstrap Rust/Axum + React application and CI](https://github.com/pueblomo/Skillkeeper/issues/1) | S0 branch protection before merge |
| S1 | [#2 — Implement first-run identity, authentication and owner authorization](https://github.com/pueblomo/Skillkeeper/issues/2) | [#1](https://github.com/pueblomo/Skillkeeper/issues/1), [#36](https://github.com/pueblomo/Skillkeeper/issues/36) |
| S1 | [#3 — Create, edit, pause and archive skills and competencies](https://github.com/pueblomo/Skillkeeper/issues/3) | [#2](https://github.com/pueblomo/Skillkeeper/issues/2) |
| S1 | [#4 — Implement competency graph, soft prerequisites and responsive editor](https://github.com/pueblomo/Skillkeeper/issues/4) | [#3](https://github.com/pueblomo/Skillkeeper/issues/3) |
| S2 | [#5 — Build reusable exercise library and exercise detail](https://github.com/pueblomo/Skillkeeper/issues/5) | [#3](https://github.com/pueblomo/Skillkeeper/issues/3) |
| S2 | [#6 — Implement session player, free practice, completion and reflection](https://github.com/pueblomo/Skillkeeper/issues/6) | [#5](https://github.com/pueblomo/Skillkeeper/issues/5), [#2](https://github.com/pueblomo/Skillkeeper/issues/2) |
| S2 | [#7 — Support safe local attachments and learning evidence](https://github.com/pueblomo/Skillkeeper/issues/7) | [#6](https://github.com/pueblomo/Skillkeeper/issues/6) |
| S3 | [#8 — Implement competency objectives, rubrics and confirmed mastery assessments](https://github.com/pueblomo/Skillkeeper/issues/8) | [#4](https://github.com/pueblomo/Skillkeeper/issues/4), [#7](https://github.com/pueblomo/Skillkeeper/issues/7) |
| S3 | [#9 — Add durable domain-event outbox and idempotent handlers](https://github.com/pueblomo/Skillkeeper/issues/9) | [#6](https://github.com/pueblomo/Skillkeeper/issues/6), [#8](https://github.com/pueblomo/Skillkeeper/issues/8) |
| S3 | [#10 — Implement XP ledger, overall level and optional gamification](https://github.com/pueblomo/Skillkeeper/issues/10) | [#9](https://github.com/pueblomo/Skillkeeper/issues/9) |
| S3 | [#11 — Build Journey timeline and mastery history](https://github.com/pueblomo/Skillkeeper/issues/11) | [#10](https://github.com/pueblomo/Skillkeeper/issues/10) |
| S4 | [#12 — Implement Quick Capture, knowledge inbox and competency-linked notes/resources](https://github.com/pueblomo/Skillkeeper/issues/12) | [#3](https://github.com/pueblomo/Skillkeeper/issues/3), [#7](https://github.com/pueblomo/Skillkeeper/issues/7) |
| S4 | [#13 — Add bounded knowledge search and filters](https://github.com/pueblomo/Skillkeeper/issues/13) | [#12](https://github.com/pueblomo/Skillkeeper/issues/12) |
| S4 | [#14 — Implement persistent review schedules and practical review outcomes](https://github.com/pueblomo/Skillkeeper/issues/14) | [#6](https://github.com/pueblomo/Skillkeeper/issues/6), [#8](https://github.com/pueblomo/Skillkeeper/issues/8) |
| S4 | [#15 — Create basic flashcards and knowledge-review flow](https://github.com/pueblomo/Skillkeeper/issues/15) | [#12](https://github.com/pueblomo/Skillkeeper/issues/12), [#14](https://github.com/pueblomo/Skillkeeper/issues/14) |
| S5 | [#16 — Implement deterministic next-action recommendation engine](https://github.com/pueblomo/Skillkeeper/issues/16) | [#5](https://github.com/pueblomo/Skillkeeper/issues/5), [#14](https://github.com/pueblomo/Skillkeeper/issues/14), [#15](https://github.com/pueblomo/Skillkeeper/issues/15), [#8](https://github.com/pueblomo/Skillkeeper/issues/8) |
| S5 | [#17 — Build Today dashboard and quick-start/resume UX](https://github.com/pueblomo/Skillkeeper/issues/17) | [#16](https://github.com/pueblomo/Skillkeeper/issues/16), [#11](https://github.com/pueblomo/Skillkeeper/issues/11) |
| S5 | [#18 — Record explainable learning-gap hypotheses and recommendation feedback](https://github.com/pueblomo/Skillkeeper/issues/18) | [#16](https://github.com/pueblomo/Skillkeeper/issues/16), [#9](https://github.com/pueblomo/Skillkeeper/issues/9) |
| S6 | [#19 — Implement quests with outcome criteria and competency links](https://github.com/pueblomo/Skillkeeper/issues/19) | [#17](https://github.com/pueblomo/Skillkeeper/issues/17), [#4](https://github.com/pueblomo/Skillkeeper/issues/4) |
| S6 | [#20 — Confirm quest completion and award quest XP once](https://github.com/pueblomo/Skillkeeper/issues/20) | [#19](https://github.com/pueblomo/Skillkeeper/issues/19), [#10](https://github.com/pueblomo/Skillkeeper/issues/10), [#7](https://github.com/pueblomo/Skillkeeper/issues/7) |
| S7 | [#21 — Configure and verify existing Hermes Agent API connection](https://github.com/pueblomo/Skillkeeper/issues/21) | [#2](https://github.com/pueblomo/Skillkeeper/issues/2), [#1](https://github.com/pueblomo/Skillkeeper/issues/1) |
| S7 | [#22 — Implement persistent asynchronous AI jobs with bounded execution](https://github.com/pueblomo/Skillkeeper/issues/22) | [#21](https://github.com/pueblomo/Skillkeeper/issues/21), [#9](https://github.com/pueblomo/Skillkeeper/issues/9) |
| S7 | [#23 — Build scoped learning context and versioned structured AI task contracts](https://github.com/pueblomo/Skillkeeper/issues/23) | [#22](https://github.com/pueblomo/Skillkeeper/issues/22), [#19](https://github.com/pueblomo/Skillkeeper/issues/19), [#12](https://github.com/pueblomo/Skillkeeper/issues/12), [#18](https://github.com/pueblomo/Skillkeeper/issues/18) |
| S7 | [#24 — Implement versioned suggestion inbox and atomic review/apply workflow](https://github.com/pueblomo/Skillkeeper/issues/24) | [#23](https://github.com/pueblomo/Skillkeeper/issues/23), [#4](https://github.com/pueblomo/Skillkeeper/issues/4), [#5](https://github.com/pueblomo/Skillkeeper/issues/5) |
| S7 | [#25 — Generate bounded initial curricula from a learning goal using Hermes](https://github.com/pueblomo/Skillkeeper/issues/25) | [#24](https://github.com/pueblomo/Skillkeeper/issues/24), [#3](https://github.com/pueblomo/Skillkeeper/issues/3) |
| S7 | [#26 — Generate a reviewable exercise proposal for a competency and time budget](https://github.com/pueblomo/Skillkeeper/issues/26) | [#25](https://github.com/pueblomo/Skillkeeper/issues/25), [#16](https://github.com/pueblomo/Skillkeeper/issues/16) |
| S8 | [#27 — Evolve existing curricula with bounded, goal-relevant Hermes suggestions](https://github.com/pueblomo/Skillkeeper/issues/27) | [#26](https://github.com/pueblomo/Skillkeeper/issues/26), [#18](https://github.com/pueblomo/Skillkeeper/issues/18), [#24](https://github.com/pueblomo/Skillkeeper/issues/24), [#20](https://github.com/pueblomo/Skillkeeper/issues/20) |
| S9 | [#28 — Implement complete versioned learner export and data ownership controls](https://github.com/pueblomo/Skillkeeper/issues/28) | [#27](https://github.com/pueblomo/Skillkeeper/issues/27), [#20](https://github.com/pueblomo/Skillkeeper/issues/20), [#15](https://github.com/pueblomo/Skillkeeper/issues/15), [#11](https://github.com/pueblomo/Skillkeeper/issues/11) |
| S9 | [#29 — Provide consistent SQLite and attachment backup/restore with upgrade tests](https://github.com/pueblomo/Skillkeeper/issues/29) | [#28](https://github.com/pueblomo/Skillkeeper/issues/28), [#7](https://github.com/pueblomo/Skillkeeper/issues/7), [#22](https://github.com/pueblomo/Skillkeeper/issues/22) |
| S9 | [#30 — Verify security boundaries and harden production configuration](https://github.com/pueblomo/Skillkeeper/issues/30) | [#27](https://github.com/pueblomo/Skillkeeper/issues/27), [#28](https://github.com/pueblomo/Skillkeeper/issues/28), [#29](https://github.com/pueblomo/Skillkeeper/issues/29) |
| S9 | [#31 — Measure resource budgets and publish ARM64/AMD64 release images](https://github.com/pueblomo/Skillkeeper/issues/31) | [#27](https://github.com/pueblomo/Skillkeeper/issues/27), [#29](https://github.com/pueblomo/Skillkeeper/issues/29), [#1](https://github.com/pueblomo/Skillkeeper/issues/1) |
| S9 | [#32 — Validate end-to-end learner journeys and MVP release readiness](https://github.com/pueblomo/Skillkeeper/issues/32) | [#30](https://github.com/pueblomo/Skillkeeper/issues/30), [#31](https://github.com/pueblomo/Skillkeeper/issues/31), [#29](https://github.com/pueblomo/Skillkeeper/issues/29), [#28](https://github.com/pueblomo/Skillkeeper/issues/28), [#27](https://github.com/pueblomo/Skillkeeper/issues/27), [#20](https://github.com/pueblomo/Skillkeeper/issues/20), [#17](https://github.com/pueblomo/Skillkeeper/issues/17) |

## Release milestones

- S1 deployable foundation, S2 personal practice alpha.
- S5 useful non-AI learning loop, S6 integrated goals.
- S8 adaptive MVP candidate, S9 release readiness.
- After launch: personal use with piano, figure drawing and PL/SQL to validate generic modeling and learning effectiveness.
