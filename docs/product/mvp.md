# MVP specification

Status: planning baseline. P0 = required for initial public MVP; P1 = next increment, not a release blocker. The latest decision makes initial AI curriculum generation and reviewed dynamic expansion P0 while preserving a fully functioning non-AI learning loop.

| Epic | Feature | Priority |
| --- | --- | --- |
| E01 | Skill management | P0 |
| E02 | Competency graph and learning paths | P0 |
| E03 | Learning goals / Quests | P0 |
| E04 | Knowledge library and inbox | P0 |
| E05 | Practice management | P0 |
| E06 | Learning sessions and reflection | P0 |
| E07 | Mastery and moderate gamification | P0 |
| E08 | Smart recommendations | P0 |
| E09 | Knowledge and practice reviews | P0 |
| E10 | Hermes curriculum / exercise assistance | P0 subset |
| E11 | Today dashboard and Journey | P0 |
| E12 | Skill templates | P1 |
| E13 | Self-hosting and data ownership | P0 |

## E01 Skill management

Features: create, edit, categorize, prioritize, pause and archive skills.
Benefit: follow multiple interests without losing progress.
Stories:
- As a learner, I can create multiple skills and describe my initial knowledge.
- I can pause a skill and return without losing history.
Acceptance: multiple active skills coexist; paused/archived skills remain accessible but do not appear in default practice recommendations; ownership is enforced.

## E02 Competency graph and learning paths

Features: reusable competencies, prerequisites, learning objectives, mastery criteria, graphical and list views. Competency membership across skills.
Benefit: identify missing foundations and avoid duplicated learning.
Stories:
- I can break a skill into actionable competencies and see how they relate.
- I can reuse a competency from another skill and change my path.
Acceptance: node/edge editing, no cycles even across skills, soft prerequisites, no history loss when adjusting the graph; mobile list fallback.

## E03 Goals and Quests

Features: outcome-oriented quests, objectives, linked competencies, optional milestones/dates and completion assessment.
Benefit: exercises lead toward meaningful real outcomes.
Stories:
- I can set a project goal and link multiple required competencies.
- I can track progress and confirm completion with optional evidence.
Acceptance: completion criteria are visible; progress is based on actual objective states; quest completion is idempotent and user-confirmed. Quest is the goal model, not a second duplicate entity.

## E04 Knowledge management

Features: quick capture of links, book references, Markdown notes and questions; inbox, tags/search, resource status and multiple competency associations; basic flashcards.
Benefit: collected material becomes relevant learning content.
Stories:
- I can save a link immediately without deciding where it belongs.
- I can retrieve resources related to a particular competency and record my own understanding.
Acceptance: unassigned inbox items supported; searchable texts; multi-competency links; no automated external downloads required.

## E05 Practice management

Features: reusable exercises with steps, expected duration, difficulty, mode, materials, learning purpose and success criteria.
Benefit: less time planning and more time practicing.
Stories:
- I can define an exercise and repeat it whenever appropriate.
- I can find exercises that fit my time and target competency.
Acceptance: exercises may train several competencies; duration/difficulty filters work; historical sessions preserve their original exercise context.

## E06 Sessions

Features: start/finish activity, optional timer, duration, self-reported result, optional reflection and evidence/attachment.
Benefit: remember where to resume and improve future recommendations.
Stories:
- I can record a session with minimal interaction, even without predefined exercise.
- I can record difficulties and compare prior evidence.
Acceptance: session completion works without notes or upload; abandoned sessions are handled; repeated completion does not duplicate activity or XP.

## E07 Mastery and gamification

Features: separate understanding/application levels, configurable rubric, assessment history, optional evidence, XP ledger, overall level, quest rewards.
Benefit: visible progress without confusing activity with actual skill.
Stories:
- I can assess myself against concrete criteria and see past assessments.
- I can see rewards for activity without artificially increasing mastery.
Acceptance: unassessed differs from level 0; only confirmed assessments update mastery; XP events are idempotent; no streak punishment; gamification can be hidden.

## E08 Recommendations

Features: deterministic ranking with time filter, optional energy and skill preference, goals, review demand, difficulty and previous practice.
Benefit: make a useful next action easy to choose.
Stories:
- I can request an activity suitable for 5–60 minutes.
- I can understand why an activity was recommended and request another.
Acceptance: respects hard filters including permission/status/time; gives reason; works offline from Hermes; sensible empty state; dismissal does not automatically infer weakness.

## E09 Review

Features: basic knowledge flashcards, practical reviews, review schedule and self-reported review outcomes.
Benefit: consolidate knowledge and practice after initial acquisition.
Stories:
- I can revisit previously learned material and adjust intervals based on difficulty.
- I can repeat practical skills without losing existing mastery.
Acceptance: schedule persists; results update future interval; no backlog avalanche; overdue status does not reduce mastery or XP.

## E10 AI learning assistance

P0: Hermes connection/capability check, versioned prompts and context, background jobs, initial curriculum, safe dynamic curriculum proposals, missing exercise generation, gap interpretation when requested.
P1: full contextual tutor, richer resource mapping, reflection summaries, assessment advisor, quest generation, external MCP integrations.
Benefit: reduce planning and make the curriculum adaptive.
Stories:
- I can describe a goal and review an initial skill path.
- I can receive context-based changes and accept, edit or reject them individually.
- I can obtain a new exercise when no existing one fits.
Acceptance: no autonomous mastery or destructive edits; schema and domain validation; stale proposal check; AI failures never block ordinary learning; no direct database access; context is scoped by ownership and consent. See [AI design](../architecture/ai-learning-engine.md).

## E11 Today and Journey

Features: continue learning, recommendations, reviews, active skills/quests, activity timeline and basic mastery history.
Benefit: a clear entrance to learning and a meaningful historical view.
Stories:
- I can resume my last activity from the dashboard or choose a recommendation.
- I can see what has changed across my learning history.
Acceptance: responsive navigation; dashboard has useful empty and returning states; display metrics with their meaning, not misleading proficiency percentages.

## E12 Templates (P1)

Features: import/export versioned skill graph and learning-path templates; predefined examples; imported content editable. No public marketplace.
Benefit: start quickly and share reusable curricula.
Stories: I can import a path instead of starting from scratch and export a template without exporting private progress.
Acceptance: schema validation, explicit consent to merge links, no duplicated history or inadvertent private data.

## E13 Self-hosting and data ownership

Features: one deployable application container, local SQLite and persistent attachments, auth, migrations, documented API, data export and backup/restore.
Benefit: control data, minimize operational overhead.
Stories:
- I can install on affordable hardware and keep my data across updates.
- I can export my data, restore a backup and run without a configured LLM.
Acceptance: clean and upgrade installs; consistent backup and restore, export includes user-owned data and attachments; protected operations require auth; isolated users; resource gates per [quality specification](../engineering/quality-gates.md).

## MVP boundaries

Core release consists of P0 features above and the vertical slices in the [roadmap](../engineering/roadmap.md). P1 is explicitly deferred. Detailed implementation issues and final schema should be created incrementally, not all upfront.
