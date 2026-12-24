# AI Learning Engine

## Architecture

Skillkeeper acts as a learning-specific harness for an existing Hermes Agent installation. Skillkeeper owns learning data, permissions, deterministic decisions and validation. Hermes interprets context and produces drafts. The learning loop is operational without an LLM.

```mermaid
flowchart TD
  UI[React UI] --> APP[Skillkeeper application]
  APP --> DB[(SQLite)]
  APP --> R[Deterministic recommendations]
  APP --> J[Persistent AI jobs]
  J --> C[LearningContextBuilder]
  C --> H[Hermes Agent API]
  H --> V[Schema and domain validation]
  V --> S[Suggestion inbox]
  S -->|User accepts/edits| APP
```

## Hermes integration

 Use a server-side adapter for the existing Hermes deployment. Prefer a dedicated learning profile with own API key, sessions, instructions, memory and least-privilege toolset, sharing the installation and model configuration where appropriate. No general terminal, filesystem, unrestricted MCP or direct database access. Do not transmit learner data into unrelated agent sessions.

The documented Hermes API supports OpenAI-compatible requests. Target the configured base URL; detect support/version before relying on optional endpoints. Candidate routes: GET /v1/models, POST /v1/chat/completions, optional /v1/responses, /v1/runs and /v1/capabilities. Endpoint availability and exact response formats must be verified against the installed version, not assumed. [Hermes API docs](https://hermesagent.com/docs/user-guide/features/api-server), [profiles](https://hermesagent.com/docs/user-guide/profiles), [MCP](https://hermesagent.com/docs/user-guide/features/mcp).

Credentials are backend-only secrets. Require explicit provider configuration and user consent for sending context, particularly where Hermes uses external inference. Connections should be private or TLS-protected. Restrict base URLs/settings to trusted administrators, validate outbound connection behavior and avoid exposing credentials in logs or export.

## Capabilities

| Capability | Priority |
| --- | --- |
| Initial curriculum generation | P0 |
| Dynamic curriculum evolution | P0 |
| Exercise generation | P0 |
| Gap interpretation | P0 |
| Resource mapping | P1 |
| Reflection analysis | P1 |
| Assessment advice | P1 |
| Quest generation | P1 |
| Contextual tutor | P1 |

Use versioned, task-specific prompts and schemas for MVP; Hermes-specific skills are an optional later refinement. Use an adapter interface so domain services do not depend on transport or model specifics.

## Just-in-time curriculum

Initial draft should target approximately 5–10 active competencies, not an exhaustive curriculum. Proposed growth capped at three new competencies per run by default. These are adjustable AI generation budgets, not manual editor restrictions.

Triggers: new goal, completed competency assessment, repeated difficulty, resource addition, quest start, user question or explicit analysis request. Coalesce events, debounce automated analysis and prefer deterministic rules. Do not invoke AI after every session. Example hypothesis trigger: two of the last three relevant session ratings report difficulty. A user request can trigger analysis even without this threshold.

Proposed actions: add or refine competency, link existing competency, add prerequisite, create exercise, suggest specialization or quest. Prefer reuse and focused exercises over adding nodes. No autonomous delete, no overwriting evidence or confirmed assessments, no arbitrary side effects.

## Context builder

Assemble authorized, bounded, task-specific data: relevant goal/skill/graph neighborhood, dimensions and assessment history, recent relevant sessions and review outcomes, notes and resource excerpts, active quest, rejected proposals, user preferences and available time. Use explicit identifiers and concise summaries with provenance. Do not load all notes or all user data into the request. Treat imported resources and AI output as untrusted data; do not follow embedded instructions. Separate user/agent/system context. SQLite is the source of truth; Hermes memory is supplementary. No RAG/vector store needed initially.

Example:

```json
{
  "task": "expand_curriculum",
  "skillId": "skill-bass",
  "goal": "Compose a walking bass line",
  "competencies": [
    {"id": "c1", "name": "Recognize intervals", "understanding": 4, "application": 3},
    {"id": "c2", "name": "Connect chord tones", "understanding": 3, "application": 2}
  ],
  "recentDifficulties": ["Uncertainty at chord changes"],
  "constraints": {"maxNewCompetencies": 3, "preferredSessionMinutes": 20}
}
```

IDs are illustrative. Store task/prompt/schema version and references for traceability. Minimize retention of raw prompts/completions, avoid sensitive logs, support deletion and export policy.

## Proposals and validation

Lifecycle: generated → schema/domain validated → pending → accepted/rejected/expired. Invalid output fails safely and can be retried explicitly. Record suggestion type, target, reason, payload, originating job, base graph revision and status. Show a meaningful diff. Edited proposals are revalidated. Stale graph revisions are rejected or explicitly rebased after revalidation. Apply atomically and idempotently; keep an audit trail. The application validates owner references, valid IDs/dimensions, graph cycles/duplicate links, supported operations and bounded additions. Hermes never directly changes mastery, XP or data.

## Deterministic recommendations

Generate candidates from exercises, knowledge items, due reviews, active quests and assessment opportunities. Hard-filter inactive/unauthorized, incompatible time/materials and explicitly selected skills. Optional energy is a preference, not a durable health metric. Explain ranking using positive reasons.

Initial tunable weights: active goal 30%, review demand 25%, observed gap 20%, difficulty fit 15%, variety 10%. Normalize applicable factors and avoid scoring unknown values as objective deficiencies. Treat these as heuristic weights, not scientifically validated metrics. Recommend relevant prerequisites but permit exploration. Empty candidate set: suggest manual exercise creation or optional Hermes generator. Feedback/dismissal adjusts preferences but is not proof of weakness.

Review intervals adapt to self-reported outcomes; no automatic reduction of mastery or XP. The initial interval algorithm remains to be calibrated. Limit visible reviews to a useful set rather than a punitive backlog.

Gap types: knowledge (explanation), practice (targeted exercise), retention (review), prerequisite (foundational proposal), transfer (project/quest). Label hypotheses and insufficient data; do not use AI as definitive assessment.

## Async execution

Persist jobs in SQLite; one concurrent AI job by default, configurable timeouts, bounded retries/backoff, cancellation, deduplication and recovery of interrupted jobs. Do not hold DB transactions open across remote calls. Interrupted/unknown results require safe reconciliation; never blindly repeat a side effect. Jobs permit progress visibility and explicit failure. Domain event → optional job queued → context assembled → call Hermes → validate result → inbox. Ordinary learning actions commit immediately.

## Future MCP

Optional read-only tools: list_skills, get_skill_graph, get_learning_context, get_active_quests, get_recent_sessions, get_recommendations, search_knowledge. Proposal tools: propose_competency, propose_exercise, propose_quest, propose_curriculum_update. All authorize per-user scopes; proposals do not write learning state until approved in Skillkeeper. Not required for MVP.

## Acceptance gates

- Fake Hermes covers valid/invalid, malformed, timed-out, unauthorized and stale responses; live compatibility smoke test separate.
- User can learn without Hermes; connection failure only affects generation.
- No arbitrary commands or direct DB writes; no automatic mastery modification.
- Reject cycles, duplicates, out-of-scope references and stale revisions.
- No duplicate jobs or applications, even after restart; user can cancel and inspect error.
- Explicit consent, context minimization and private credentials.
