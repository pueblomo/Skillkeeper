# Product vision

Status: agreed direction; detailed design proposals remain subject to implementation validation.

## Mission

Skillkeeper helps independent learners acquire, retain and apply knowledge and skills across domains. It answers five questions: What do I want to learn? What can I already do? What is missing? What should I do next? How am I progressing?

The product closes the gap between collecting resources, following a curriculum, practicing, and demonstrating competence. It is not a course marketplace, a generic wiki, a habit tracker, or an AI chat wrapper.

## Target users and use cases

- Self-directed learners with multiple concurrent interests and irregular schedules.
- Creative practitioners (drawing, painting, instruments) needing repeatable exercises and evidence.
- Technical learners (programming, databases) needing conceptual understanding and practical projects.
- Privacy-conscious self-hosters seeking low operating cost and control of their data.

A common domain model must serve all these use cases without domain-specific code.

## Product decisions

| Topic | Direction |
| --- | --- |
| Learning management | Skills, reusable competencies, objectives and learning paths |
| AI companion | Use an existing configurable Hermes Agent, not a bespoke agent runtime |
| Curriculum | Dynamically expanded through AI proposals, explicitly accepted by the user |
| Planning | Flexible recommendations based on context, not mandatory schedules |
| RPG mechanics | Moderate: XP, overall levels, mastery levels, quests and achievements |
| Assessment | Self-assessment with optional AI feedback; user confirms updates |
| Knowledge management | Capture, organize, link and retrieve material as part of learning |
| Practice management | Reusable activities, sessions, reflection and evidence |
| Hosting | Resource-conscious, single-container self-hosting; core works without AI |

## Learning loop

Goal → identify competencies → learn → practice → reflect/assess → review or apply → adapt curriculum.

Four activity modes: **Learn** (new knowledge), **Practice** (targeted training), **Review** (retrieval and consolidation), **Apply** (integrated real-world work).

### Design principles

- Learning over administration; users can log a session without notes, timer or uploads.
- Progress based on demonstrated/self-assessed skill, not time or XP alone.
- No required streaks, penalties, competitive leaderboards or automatic mastery loss.
- Pause and resume without losing history or presenting an overdue-task avalanche.
- Explain recommendations and AI proposals; offer alternatives and dismissal.
- Keep curricula scoped to current goals. Do not generate encyclopedic plans upfront.
- Keep personal data under user control; minimize context transmitted to AI.
- No dependency on an AI provider for ordinary CRUD, practice, review or recommendations.

## MVP success

A learner can use one self-hosted installation for piano, figure drawing and PL/SQL learning: create each path, capture resources, practice, document feedback, assess competencies, receive next steps, and complete a Quest. At least one path can be created or expanded by Hermes, reviewed, and applied safely. The same generic feature set supports all three.

Measure qualitative usability first: time from dashboard to useful activity, low-friction session completion, appropriateness of recommendations, ease of returning after a pause, and whether the learner can explain their progress. Specific numerical UX thresholds require testing.

## Explicit non-goals for MVP

Native mobile apps, social networking, public profiles, leaderboards, multiplayer, marketplace, complex avatar customization, autonomous mastery assessment, automated audio/video performance scoring, complex RAG or vector databases, large plugin ecosystem, public collaboration, and enterprise-scale multi-tenancy. Offline-first synchronization and broad external integrations are post-MVP.

## Unresolved

Project license, target deployment hardware benchmarks, exact AI compatibility with installed Hermes versions, final assessment rubrics, reminder policies, and quantitative recommendation tuning. The documents are design specifications, not claims of implementation or educational validation.
