# Skillkeeper

> A lightweight, self-hosted personal learning platform that helps you acquire real-world skills, retain knowledge, and decide what to learn next.

Skillkeeper combines personal learning management, competency graphs, knowledge management, deliberate practice, and moderate RPG-inspired progression. It supports both theoretical and practical domains, from programming to music and visual arts.

The learner owns their data and their learning path. A configurable Hermes Agent can propose improvements, but the core learning loop works without AI.

**Status:** Product and architecture planning. No production implementation is available yet.

## Product principles

- Learn by doing: minimize the effort required to begin a useful learning activity.
- Adaptive progression: grow the curriculum just in time rather than producing a giant syllabus.
- Meaningful progression: XP measures activity; mastery measures demonstrated or self-assessed competency.
- Flexible planning: no mandatory schedules, streaks, penalties, or leaderboards.
- User control: AI suggestions are reviewed before they change the curriculum.
- Lightweight self-hosting: one application container, embedded SQLite, no mandatory external database or AI service.

## Documentation

| Document | Purpose |
| --- | --- |
| [Product vision](docs/product/vision.md) | Scope, users, principles and decisions |
| [MVP specification](docs/product/mvp.md) | Epics, features, benefits, user stories and acceptance criteria |
| [Competency system](docs/product/competency-system.md) | Skill graph, mastery, assessment and progression |
| [User journeys and UX](docs/product/user-experience.md) | Navigation, screens, interaction flows and design direction |
| [AI learning engine](docs/architecture/ai-learning-engine.md) | Hermes integration, adaptive curriculum, recommendations and guardrails |
| [Domain model](docs/architecture/domain-model.md) | Module ownership, entities, relationships and invariants |
| [Technical architecture](docs/architecture/technical-architecture.md) | Rust/Axum, SQLite, React, APIs, deployment and security |
| [Architecture decisions](docs/architecture/decisions.md) | Decision records and rationale |
| [Delivery roadmap](docs/engineering/roadmap.md) | Vertical slices, dependencies and MVP release scope |
| [Quality gates](docs/engineering/quality-gates.md) | Engineering standards, tests, resource targets and release criteria |

## Proposed technology stack

Rust, Axum, Tokio, SQLx, SQLite, React, TypeScript, Vite, Tailwind CSS, React Flow and Hermes Agent. The production frontend consists of static assets served by the Rust application.

The repository does not yet contain runnable application code. The documentation is the baseline for implementation and will evolve through versioned decisions.

## License

A project license has not yet been selected.
