---
id: CH-38-p0-s3-implement-competency-objectives
stage: intent
status: draft
---

# [P0][S3] Implement competency objectives, rubrics and confirmed mastery assessments

## Ticket
> [P0][S3] Implement competency objectives, rubrics and confirmed mastery assessments
>
> GitHub issue: https://github.com/pueblomo/Skillkeeper/issues/8
>
> ## User story
> As a learner, I can assess actual understanding and application against concrete criteria.
>
> ## Business value
> Progress is meaningful and separate from effort.
>
> ## Scope
> Objectives/criteria per dimension and level, null unassessed, 0–5 rubric, optional assessment notes/evidence, confirmed immutable history and current mastery. UI for competency detail and assessment.
>
> ## Acceptance criteria
> - [ ] Knowledge/practical/mixed types allow appropriate nullable dimensions; unassessed ≠ 0.
> - [ ] User views and edits rubric, assesses dimension/level and confirms; store rubric version/snapshot.
> - [ ] Only confirmed assessment updates mastery, upwards/downwards; practice and inactivity do not change it.
> - [ ] Past records/evidence survive edits; owner checks and range/criterion validations enforced.
>
> ## Test requirements
> Unassessed, level bounds, history, snapshot, reassessment, no session-driven change, ownership.
>
> ## Dependencies
> - [ ] #4 — Implement competency graph, soft prerequisites and responsive editor
> - [ ] #7 — Support safe local attachments and learning evidence
>
> ## References
> - Epic: E07; Vertical slice: S3; Priority: P0 (MVP)
> - [Design specification](https://github.com/pueblomo/Skillkeeper/blob/main/docs/product/competency-system.md)
> - [Quality gates](https://github.com/pueblomo/Skillkeeper/blob/main/docs/engineering/quality-gates.md)

## Problem
A learner can list competencies and practise, but cannot say how good they are at one. Practice time shows effort, not "actual understanding and application against concrete criteria".

## Who is affected
Every signed-in learner, in the Competencies list on the start page.

## What better looks like
- For each competency the learner writes down what each level means, in their own words.
- They choose a dimension and a level, tick what they can do, add notes and confirm.
- The competency then shows that level. It moves up or down only by another confirmed assessment.
- Old assessments stay readable exactly as they were, also after the criteria are rewritten.

## Out of scope
- Files on an assessment. Issue #7 (ticket #39) is merged and adds files to practice sessions only. Evidence of an assessment stays a text, as accepted.
- XP, rewards and the Journey page: later S3 tickets.
- Retention: it comes from review history.
- Assessments proposed or scored by AI.
