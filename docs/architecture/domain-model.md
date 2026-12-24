# Domain model

Logical model, not an exhaustive physical schema. Introduce fields and tables as vertical slices require them. All private entities are owned by a user; enforce ownership on every command/query, including relation targets and AI context. Stable UUIDs, timestamps, optimistic revisions where concurrent edits matter; archive historical entities rather than silently deleting their history.

## Module ownership

| Context | Owns |
| --- | --- |
| Identity | users, authentication, preferences and access |
| Curriculum | skills, competencies, memberships, prerequisites, objectives/rubrics |
| Knowledge | resources, notes, flashcards, inbox, knowledge links |
| Practice | exercise definitions, sessions, reflections, evidence |
| Mastery | assessments and current assessed mastery |
| Learning Engine | review schedules/attempts, gaps, recommendations |
| Quests | goals/quests, objectives, milestones, completion |
| Gamification | XP transactions, levels, achievements |
| AI Integration | provider configuration, jobs, prompts, suggestions, decisions |
| Journey | read projection of activities and progression, not another source of truth |

```mermaid
erDiagram
  USER ||--o{ SKILL : owns
  USER ||--o{ COMPETENCY : owns
  SKILL ||--o{ SKILL_MEMBERSHIP : includes
  COMPETENCY ||--o{ SKILL_MEMBERSHIP : belongs_to
  COMPETENCY ||--o{ PREREQUISITE : depends_on
  COMPETENCY ||--o{ PREREQUISITE : prerequisite_for
  COMPETENCY ||--o{ LEARNING_OBJECTIVE : defines
  COMPETENCY ||--o{ ASSESSMENT : evaluated_by
  COMPETENCY ||--o{ EXERCISE_COMPETENCY : trained_by
  EXERCISE ||--o{ EXERCISE_COMPETENCY : targets
  EXERCISE o|--o{ LEARNING_SESSION : instantiated_as
  LEARNING_SESSION ||--o| REFLECTION : has
  QUEST ||--o{ QUEST_OBJECTIVE : contains
  QUEST ||--o{ QUEST_COMPETENCY : targets
  COMPETENCY ||--o{ QUEST_COMPETENCY : supports
```

## Curriculum

- Skill: id, ownerId, name, description, targetDescription, priority, status (ACTIVE/PAUSED/ARCHIVED), timestamps.
- Competency: id, ownerId, name, description, type (KNOWLEDGE/PRACTICAL/MIXED), origin (MANUAL/AI/TEMPLATE), revision, status.
- SkillMembership: skillId, competencyId, unique membership; shared competencies retain their own identity.
- CompetencyPrerequisite: competencyId, prerequisiteId, optional requiredDimension and recommendedLevel, unique directed edge. No self-edges or cycles, check entire owner graph in transaction.
- LearningObjective / MasteryCriterion: competencyId, description, dimension, intended level, rubric version. Model criteria as an objective subtype or separate table when justified. Preserve criterion snapshot for historic assessments.
- Graph revision: owner or relevant graph scope revision, increment on accepted edits; stale AI proposals revalidate.

## Knowledge

- KnowledgeItem: id, ownerId, kind (RESOURCE/NOTE/FLASHCARD), title, content/URL/reference as relevant, status (INBOX/SAVED/IN_PROGRESS/COMPLETED/ARCHIVED), timestamps.
- Flashcard: front/back (or prompt/response); child of knowledge item or dedicated type.
- KnowledgeCompetencyLink: many-to-many; inbox items can remain unlinked.
- Tags and associations, search via database indexes/FTS when introduced.
- Attachment: metadata (id, ownerId, safe storage key, name, mime type, byte size, checksum); bytes on persistent local storage. Evidence and resource links reference attachment, not arbitrary paths.

## Practice

- Exercise: ownerId, title, description, steps, estimated duration, difficulty, mode (LEARN/PRACTICE/REVIEW/APPLY), materials, success criteria, origin, revision, archive state.
- ExerciseCompetency: many-to-many.
- LearningSession: id, ownerId, optional exerciseId and exercise snapshot/revision, mode, startedAt, endedAt, duration, status (STARTED/COMPLETED/ABANDONED), optional result. Free practice may have no exercise.
- SessionCompetency: many-to-many, record actual targeted competency.
- Reflection: optional text/questions/difficulties/subjective outcome per session.
- Evidence: reference to own artifact, note or link; many-to-many session/assessment/competency associations as needed.
- Completion is transactional, idempotent and preserves historical context. No mandatory note/upload/timer.

## Mastery

- CompetencyMastery: ownerId, competencyId, nullable understandingLevel/applicationLevel (0–5 if assessed), revision, lastAssessmentAt.
- Assessment: id, ownerId, competencyId, dimension, proposed/confirmed level, source, timestamp, rubric version/snapshot and notes. Confirmed history is append-only; corrections create new assessment.
- AssessmentResult: criterion-level checks and optional assessment evidence.
- Mastery is updated only by confirmed assessments. Retention is derived from review history in the MVP. XP does not write mastery.

## Learning Engine

- ReviewSchedule: ownerId, typed target (knowledge item, exercise, competency), lastReviewedAt, nextReviewAt, interval, status; enforce valid target with explicit references or validated tagged union.
- ReviewAttempt: scheduleId, session/reference, outcome, reviewedAt, updated interval. Atomic and idempotent schedule update.
- LearningGap: ownerId, competencyId, type, evidence references, reason, status (hypothesis/open/resolved/dismissed).
- LearnerPreferences: default available time, optional energy preference, active skill preferences; do not retain sensitive context unnecessarily.
- Recommendation: candidate action, target, reason and score (derived or short-lived); feedback stores acceptance, dismissal, skip with optional reason.

## Quests

- Quest: ownerId, title, description, type (LEARNING/PRACTICE/PROJECT/ASSESSMENT), status, optional target date.
- QuestObjective: observable criterion, status; QuestCompetency links needed competencies.
- QuestMilestone optional; completion record contains confirmation timestamp and evidence references. Objective completion ratio is not mastery.
- One confirmed completion reward per quest. Quest represents goal; no duplicated independent learning-goal aggregate.

## Gamification

- XPTransaction: id, ownerId, sourceEventId, rewardRule, amount, reason, createdAt. Unique (ownerId, sourceEventId, rewardRule); first attainment rewards use stable milestone keys to avoid repeat farming.
- PlayerProgress: derived overall XP and level; formula is configurable design question.
- AchievementDefinition and AchievementUnlock (unique user/achievement) may be extended in P1. Hidden gamification has no effect on core operations.

## AI Integration

- AIProviderConfig: trusted endpoint, optional capability metadata, key stored securely (not returned/exported in plaintext), enabled flag.
- AIJob: id, ownerId, task type/status, dedup key, context refs/snapshot as appropriate, prompt/schema versions, attempts, timestamps, cancellation request and error category. One concurrent job initially; no long DB transaction.
- AIResult: bounded structured result/provenance; raw output minimal retention.
- Suggestion: id, ownerId, type, target, baseRevision, status, reason, payload, jobId. SuggestionDecision tracks edits/accept/reject with time and actor. Apply and mark accepted in one transaction, revalidate edited/stale data.
- PromptVersion: task name, schema/prompt version; version-controlled templates.

## Cross-context events and consistency

Use internal interfaces and a durable transactional outbox for asynchronously consumed events. Domain update and outbox row commit together; processing is at-least-once, with idempotent handlers. Keep local commands synchronous where invariants require it. Post-commit jobs can be delayed without corrupting core learning data.

| Event | Example consumers |
| --- | --- |
| SkillCreated | optional initial curriculum request |
| CompetencyLinked / GraphChanged | recommendations, stale proposal check |
| LearningSessionCompleted | XP, Journey, recommendation signals |
| AssessmentCompleted / MasteryLevelChanged | mastery history, milestone/reward checks |
| ReviewCompleted | review schedule, recommendations |
| QuestCreated / QuestCompleted | recommendation priorities, XP |
| ResourceAdded | optional mapping proposal |
| LearningGapDetected | optional AI analysis |
| SuggestionAccepted | relevant domain command, history |

Do not have consumers read other modules' repositories directly; use internal query/command ports. Account for failures, restarts, bounded retries and duplicate delivery. Journey can initially query appropriate module read interfaces and does not require full event sourcing.
