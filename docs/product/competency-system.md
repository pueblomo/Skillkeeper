# Competency system

## Vocabulary

| Concept | Meaning | Example |
| --- | --- | --- |
| Skill | A broad learning area | Bass |
| Competency | Concrete, assessable capability | Connect chord tones in walking bass |
| Learning objective | Observable criterion within a competency | Build a bass line independently |
| Exercise | Repeatable learning activity | Practice connecting chord tones |
| Session | A performed learning activity | 15-minute practice |
| Assessment | Confirmed evaluation of competence | Self-assessment with evidence |
| Evidence | Supporting artifact or reference | Learner's own recording |
| Quest | Outcome-oriented goal linking competencies | Create a walking bass line |

A competency is phrased as a capability, not a broad topic. Exercise and session are separate; an exercise may be repeated or target multiple competencies.

## Competency graph

Use a per-user directed acyclic prerequisite graph, not a strict tree. Skill membership is many-to-many; for example, understanding intervals serves both piano and bass. Instrument-specific execution remains distinct when transfer is not justified.

Prerequisites are recommendations with optional target dimension/level, never a hard learning lock. Validate cycles across the complete graph, not only the current skill. Stable IDs preserve history through edits. Archive or remove membership rather than deleting historical evidence. A proposed change to criteria must not silently reinterpret past assessments.

## Dimensions

- Understanding: explain, recognize, reason about concepts.
- Application: carry out the capability in practice.
- Retention: derived from review history in MVP, not a claim of objective memory strength.

Knowledge-only and practical-only competencies may omit irrelevant dimensions. Unassessed is null, distinct from level 0.

## Mastery levels (initial rubric)

| Level | Label | Generic description |
| --- | --- | --- |
| 0 | Undiscovered | Known to be not yet learned |
| 1 | Novice | Understand basic concepts |
| 2 | Apprentice | Apply with guidance |
| 3 | Practitioner | Apply independently |
| 4 | Advanced | Apply flexibly in varied contexts |
| 5 | Master | Transfer, explain and adapt reliably |

Levels are ordinal self-assessments, not percentages or standardized credentials. Criteria are competency- and dimension-specific. For example, drawing perspective progresses from recognizing horizon/vanishing points to independently constructing objects and adapting perspective to unfamiliar scenes; PL/SQL exception handling progresses from understanding exceptions to designing and explaining robust handlers.

## Assessment

MVP: user selects dimension/level and records optional criteria checks, notes and evidence. Assessment types can represent self-assessment, knowledge checks, practical checks, project evidence or external feedback. Automated test scoring and AI feedback are optional later; the user must confirm any mastery update.

- Preserve immutable assessment history with rubric version or snapshot.
- Current mastery derives from latest confirmed assessment for the relevant dimension.
- Allow reassessment upwards or downwards, with history; inactivity alone never changes mastery.
- Clearly identify self-report versus verified artifact; do not imply that self-reported criteria are objectively verified.
- A session outcome is evidence and a recommendation signal, not an automatic level-up.

## Reviews and applying knowledge

Four modes: Learn, Practice, Review, Apply. Review theoretical knowledge and practical skills separately. A short review can support a competency even when its mastery remains unchanged. A Quest combines competencies into a meaningful result with explicit completion criteria.

## Gamification

Three separate measures:
1. Overall level from activity XP.
2. Mastery level from assessments.
3. Quest progress from completed objectives.

Illustrative rewards (subject to balancing): short knowledge review 5 XP; learning session 10; practical exercise session 15; assessment 20; newly achieved mastery level 30; quest completion 100. Do not reward repeated saves of the same event, or repeated reassessments of an already rewarded level. Avoid double-awarding a single activity inadvertently. No mandatory streaks, XP loss or competitive rankings. Hide gamification via preference without losing learning functionality.

Potential achievements: First Step, Jack of All Trades, Knowledge Weaver, Put Into Practice, Explorer, The Return. Basic XP/level/quest mechanics are P0; elaborate achievement collection is P1.

## Acceptance examples

- Reuse shared theoretical competency across two instruments without treating one instrument's practical skill as the other's.
- A self-assessment converts unassessed to assessed; the activity score remains distinct.
- A failed or difficult session suggests practice, not a mastery downgrade.
- Prerequisite A→B and B→A cannot coexist.
- Archiving an exercise or competency preserves session/assessment history.
- Repeating a completion request cannot create another XP ledger entry.
