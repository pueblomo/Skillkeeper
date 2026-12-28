---
id: CH-39-p0-s2-support-safe-local
stage: intent
status: draft
---

# [P0][S2] Support safe local attachments and learning evidence

## Ticket
> [P0][S2] Support safe local attachments and learning evidence
>
> GitHub issue: https://github.com/pueblomo/Skillkeeper/issues/7
>
> ## User story
> As a learner, I can attach my own work to sessions and later assessments.
>
> ## Business value
> Compare real evidence of skill development.
>
> ## Scope
> Persistent local attachment store, metadata/owner, streamed bounded upload, download, attach/unlink, cleanup and evidence references. File type/size policy; no external media fetching.
>
> ## Acceptance criteria
> - [ ] Upload supported file under configured size; bytes stored outside DB with safe key and metadata.
> - [ ] Only owner may download/link; reject path traversal, cross-owner, oversized/unsupported input.
> - [ ] Missing/failed upload does not break session completion; cleanup avoids orphaning referenced evidence.
> - [ ] Evidence references can later be used by assessment and quest modules.
>
> ## Test requirements
> Upload/download, invalid type/size/path, cross-user and restart, failed upload cleanup.
>
> ## Dependencies
> - [ ] #6 — Implement session player, free practice, completion and reflection
>
> ## References
> - Epic: E06/E13; Vertical slice: S2; Priority: P0 (MVP)
> - [Design specification](https://github.com/pueblomo/Skillkeeper/blob/main/docs/architecture/technical-architecture.md)
> - [Quality gates](https://github.com/pueblomo/Skillkeeper/blob/main/docs/engineering/quality-gates.md)

## Problem
A learner can record that they practised, for how long and how it went. They cannot keep the result itself: the drawing, the recording, the text. So there is no "real evidence of skill development" to compare later.

## Who is affected
The signed-in learner, in the "Practice session" card: during a session, while finishing it, and when looking at the history.

## What better looks like
- The learner adds a file to a running or ended session and finds it there later, also after a server restart.
- They can download it and remove it.
- Nobody else can see, download or link it.
- A refused or broken upload is explained and leaves nothing behind. Finishing the session still works.
- Assessments and quests can later refer to the same stored files.

## Out of scope
- Assessments and quests themselves.
- Fetching files from a URL.
- Previews, players and image processing.
- Backup and export of the files (issue #29 and the export ticket).
