# Delivery roadmap

Planning baseline, not a commitment to dates or completed work. Develop vertical slices so every increment is deployable and testable. Dependencies are ordered, but use short feedback loops and avoid implementing every planned entity upfront. P0 and P1 scope defined in the [MVP specification](../product/mvp.md).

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

During S1 implement basic CI (format, lint, test, build), security foundation, DB migrations and health checks. Durable event/outbox and job mechanics are introduced when needed by subsequent slices. Store no live secrets in git. Include mobile UX, empty/loading/error states and tests in each relevant slice.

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

This document is the planning roadmap, not a populated GitHub issue backlog. Detailed issues should be generated in a dedicated next step and refined against the actual repository and implementation state.

## Release milestones

- S1 deployable foundation, S2 personal practice alpha.
- S5 useful non-AI learning loop, S6 integrated goals.
- S8 adaptive MVP candidate, S9 release readiness.
- After launch: personal use with piano, figure drawing and PL/SQL to validate generic modeling and learning effectiveness.
