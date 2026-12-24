# User experience

Status: proposed UX direction; requires usability testing. Mobile-first responsive web/PWA, desktop graph editor and mobile competency list. Dark forest green, charcoal, warm beige and restrained gold achievement accents; support light and dark themes. Prefer accessible contrast, clarity, and meaningful information over decorative complexity.

## Navigation

| Area | Purpose | Child views |
| --- | --- | --- |
| Today | Continue and choose next activity | recommendations, reviews, current quests, resume |
| Skills | Manage learning areas | overview, graph/list, competency detail, exercises, assessments |
| Library | Capture and use knowledge | inbox, resources, notes, flashcards |
| Quests | Outcome-oriented goals | active, available, completed, detail |
| Journey | Understand progression | activity timeline, mastery history, XP/levels |

Global actions: Quick Capture and contextual AI access. The AI suggestion inbox is reachable from Today and relevant Skill/Competency views. Settings for profile, theme, gamification visibility, Hermes connection, privacy and data export. The first release can use contextual generation actions rather than a full chat panel.

## User journeys

### UJ-01 — Create a learning area
Enter goal and optional prior experience → create a skill immediately → optionally ask Hermes for a bounded initial curriculum → receive preview with criteria and rationale → accept/edit/reject suggestions → identify first exercise or quest.
Benefit: a learner does not need to design a complete syllabus. Empty/manual skill creation is always available, and AI running/failure never blocks the new skill.

### UJ-02 — Start a daily session
Open Today → optionally specify time, desired skill and energy → see at most a small set of relevant actions and reasons → choose Learn, Practice, Review or Apply → session begins.
Benefit: reduce decision time. Avoid asking for preferences every time; provide defaults, alternatives and free practice. If no activities fit, give a clear empty state and manual/AI creation option.

### UJ-03 — Complete session
Finish or log duration → choose optional self-assessment (struggled / mostly worked / confident) → optionally add notes and evidence → save → show confirmation and XP if enabled → new recommendations.
Benefit: maintain useful feedback without mandatory journaling. No automatic mastery change from a session.

### UJ-04 — Capture knowledge
Quick Capture → save link, note, reference or question → optionally link competency/tag → leave unassigned in inbox → later organize and make exercise/review. Optional AI mapping suggestions after MVP.
Benefit: convert resource collection into learning; no mandatory classification before save.

### UJ-05 — Return after pause
Today shows last active learning areas and gentle short review/continue options → choose an activity → resume. Paused areas can be reactivated manually.
Benefit: no lost XP, overdue avalanche, streak failure or reset. Do not equate time away with skill loss.

### UJ-06 — Follow a quest
Choose outcome → identify criteria and competencies → practice/review → tick objective criteria based on evidence → confirm completion → XP reward once.
Benefit: practical goals combine skills. Quest detail shows actual criteria and links; progress is completed criteria / total, not a mastery percentage.

### UJ-07 — Adapt curriculum
A user request or learning signal triggers a bounded Hermes job → proposals show suggested change, reason, target and impact → user reviews, edits, accepts or rejects each → resulting graph updates with fresh validation. Stale suggestions need revalidation. No forced syllabus expansion.

### UJ-08 — Assess competency
Open a competency → choose dimension and target level → see level-specific criteria → self-assess and add optional evidence → confirm → mastery history updates. Optional AI assistance after core flow.
Benefit: meaningful progress, distinct from XP.

## Screens and requirements

| Screen | Priority | Key content/actions |
| --- | --- | --- |
| Onboarding | P0 | Explain purpose, create first skill, optionally connect Hermes; skip AI |
| Today | P0 | Continue, contextual recommendations, reviews, current goals |
| Skill list/detail | P0 | Active/paused/archive, summary, graph/list, edit |
| New Skill Wizard | P0 | Goal, prior understanding, manual or AI draft |
| Skill graph | P0 | Node/edge editor, prerequisite hints, link existing competency, zoom/list |
| Competency detail | P0 | Description, objectives, rubric/mastery, exercises/resources, evidence |
| Exercise detail/player | P0 | Instructions, duration, materials, start/finish, optional timer |
| Session reflection | P0 | Result, optional note/evidence, confirm |
| Library / Inbox | P0 | Capture, search, tags, link competencies, triage |
| Review | P0 | Knowledge retrieval or practical exercise, outcome, next date |
| Quest overview/detail | P0 | Criteria, linked competencies, activity and completion |
| Self-assessment | P0 | Criteria, dimension, evidence, confirm |
| Journey | P0 | Timeline, mastery history and overall level |
| AI suggestion review | P0 | Reason, diff, status, edit/accept/reject |
| Settings | P0 | Auth/profile, connection check, AI privacy, export |
| Full AI tutor chat | P1 | Context-aware conversational help |
| Advanced statistics/achievements/template gallery | P1 | Richer exploration |

## UX edge cases and accessibility

- Pending/error states for background AI jobs; cancellation/retry without loading lock.
- Empty skills, exercise library, inbox and reviews all have clear next actions.
- Support keyboard navigation, focus states, text labels, responsive layouts and accessible contrast. Do not rely on color alone for graph statuses.
- Prefer meaningful mastery labels and counts of independently applicable competencies to opaque percentage scores.
- Show a compact set of recommendations; allow dismiss/alternate without penalties.
- AI output must be clearly identifiable and editable before applying.
- Avoid unnecessary confirmation for ordinary learning, but require confirmation for consequential AI changes and quest/mastery completion.
