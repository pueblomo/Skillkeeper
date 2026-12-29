---
id: CH-34-p0-s4-implement-quick-capture
stage: intent
status: draft
---

# [P0][S4] Implement Quick Capture, knowledge inbox and competency-linked notes/resources

## Ticket
> [P0][S4] Implement Quick Capture, knowledge inbox and competency-linked notes/resources
>
> GitHub issue: https://github.com/pueblomo/Skillkeeper/issues/12
>
> ## User story
> As a learner, I can quickly capture knowledge and organize it later.
>
> ## Business value
> Collected resources become actionable learning material.
>
> ## Scope
> Knowledge items for URL/book references, markdown notes and questions; inbox and resource statuses, tags, multi-competency links, optional attachment reference; quick capture UI. No external scraping.
>
> ## Acceptance criteria
> - [ ] Capture without membership; inbox supports later triage, edit, tag, status and multi-link.
> - [ ] Notes and links render safely; no script execution or automatic external file fetch.
> - [ ] Competency detail lists linked material, and archive does not destroy history.
> - [ ] Ownership, URL format and content size checks enforced.
>
> ## Test requirements
> Inbox capture/triage, persistent note, multi-link, dangerous markdown/URL, cross-user.
>
> ## Dependencies
> - [ ] #3 — Create, edit, pause and archive skills and competencies
> - [ ] #7 — Support safe local attachments and learning evidence
>
> ## References
> - Epic: E04; Vertical slice: S4; Priority: P0 (MVP)
> - [Design specification](https://github.com/pueblomo/Skillkeeper/blob/main/docs/product/mvp.md)
> - [Quality gates](https://github.com/pueblomo/Skillkeeper/blob/main/docs/engineering/quality-gates.md)

## Problem
A learner finds a link, a book passage, a thought or a question and has nowhere in Skillkeeper to put it.

"As a learner, I can quickly capture knowledge and organize it later."

## Who is affected
The signed-in learner, on the single Skillkeeper page.

## What better looks like
- Something can be saved in a few seconds, without choosing a skill or competency.
- Later it can be edited, tagged, given a status and linked to several competencies.
- Each competency shows its material, also after items or competencies are archived.
- Stored text and links are shown safely.

Both dependencies are already on `main`.

## Out of scope
- Search (issue #13), flashcards (#15), review schedules (#14).
- Fetching page titles, previews or files from the web.
- AI mapping suggestions.
