CH-42-p0-s1-implement-competency-graph: Competency graph and soft prerequisites

Learners can say which competency builds on which, in the existing competency list, and see it all as a graph. The server checks every edit in one write transaction, so no loop can be stored. It extends the `curriculum` module and `CurriculumPanel`, builds on the helpers in `shared/` and `web.rs`, and adds one dependency, React Flow, loaded only when the graph is opened.

Plan: `docs/changes/CH-42-p0-s1-implement-competency-graph/plan.md`

## Requirements

Backend tests are in `backend/tests/curriculum.rs`. "List", "graph" and "failed chunk" are `CurriculumPanel.prerequisites.test.tsx`, `PrerequisiteGraph.test.tsx` and `CurriculumPanel.graph.test.tsx`.

| Requirement | Code | Test |
| --- | --- | --- |
| 1, 3, 4, 5 | `repository.rs` `graph`, `add_prerequisite`, `remove_prerequisite` | `prerequisites_are_added_read_back_and_removed`, `edges_of_the_same_time_are_ordered_by_ids` |
| 2 | `domain.rs` `valid_recommendation`, `Dimension` | `malformed_prerequisite_edits_write_nothing`, unit tests in `domain.rs` |
| 6, 8, 9 | `add_prerequisite`, `remove_prerequisite`, `api.rs` `edited` | `duplicates_repeats_and_stale_edits_change_nothing` |
| 7 | recursive query in `add_prerequisite` | `cycles_of_any_length_are_refused_across_skills_and_statuses`, `a_diamond_is_accepted` |
| 10 | `owner_id` in every query, composite foreign keys | `another_users_graph_is_neither_shown_nor_changed` |
| 11 | `BEGIN IMMEDIATE` | `of_two_simultaneous_edits_exactly_one_is_accepted` |
| 12 | existing session and CSRF layer | `the_graph_needs_a_session_and_its_edits_the_csrf_token` |
| 13, 17 | no other route reads the edges | `prerequisites_survive_a_status_change_and_lock_nothing`, list |
| 14, 15, 18 | `CurriculumPanel.tsx` `prerequisiteParts`, `messageFor` | list, `frontend/e2e/auth.spec.ts` |
| 16 | `PrerequisiteGraph.tsx` | graph, `PrerequisiteGraph.view.test.tsx`, `frontend/e2e/auth.spec.ts` |
| 19 | the catch on the lazy import | failed chunk |

## Risk
- New migration `0005_prerequisites.sql`. The previous version refuses a database that has it, so back up `/data` before upgrading.
- New pinned dependency `@xyflow/react` 13.1.0 (MIT) with 19 transitive packages (MIT, ISC, BSD-3-Clause). npm reported 0 vulnerabilities when it was installed.

## Open findings
Dashboard check, rounds 4 to 6 (the same refusal each time):
- blocker, open, needs a human: "the accepted spec changed after plan approval". No commit can fix this. To approve the spec, comment `accept spec` on the ticket.
  - `spec.md` has not changed since commit 1052cf3. The latest "accepted" commit, 1cb328f, came right after it and holds the same file.
  - It does differ from the version accepted before that, in ec7fa78. The dashboard may be comparing with that one; its message does not say.
  - Differences from ec7fa78, all from merging the session player (CH-40):
    - Requirement 17 also names practice sessions.
    - The migration is `0005_prerequisites.sql`, not `0004`.
    - The design names the practice session next to the exercises, and says `SessionPanel` needs no change.
    - The concerns on domain events and shared code mention CH-40's table and `sessions.ts`.
  - The spec was not reverted: the old text would contradict the code.
  - Checked again in rounds 5 and 6: `spec.md` is still the file in 1cb328f, and no code or test changed. Another builder round will not clear this; only the comment will.

Design review, round 1:
- major, fixed: arrow labels cover each other in small graphs.
- minor, fixed: keyboard focus is lost at the zoom limit.
- minor, fixed: loading and error text stick to the button.
- nit, fixed: the focus ring of the attribution link is cut off.

Design review, round 2:
- minor, fixed: arrow lines run through the labels of other arrows.
- minor, fixed: labels can overlap, depending on the order prerequisites were added.

Still open:
- nit, declined: in dense graphs, such as three competencies that all need the same three, two pairs of arrow labels still overlap. Avoiding that needs a layout library, which the plan leaves out. The list has everything.
- nit, declined: at 375 px, "Fit View" cannot show a row of nine or more competencies completely. The design fixes the minimum zoom at 0.2, and names are unreadable there anyway. Dragging shows the rest, and the list has everything.
- nit, declined: the coverage run prints a parse error for `flow.d.ts` and leaves it out. The file holds types only. Avoiding the message means changing the test config, which is a gate.

## Decisions made without the human
- The words for dimension and level are one helper, `recommendation`, in `frontend/src/shared/ui/form.tsx`, a file the plan did not list.
- A failed graph chunk is caught on the import itself, not by an error boundary. An error inside React Flow while drawing is not caught.
- `flow.js` also exports `BaseEdge`, as design.md asks, and `EdgeLabelRenderer`, as its review asks. Labels are therefore HTML with their own CSS rule, `.graph-label`, instead of React Flow's SVG label.
- Arrow labels take the first free of four heights. This replaces the formula in design.md, and the one its review proposed: that one still overlapped when two competencies share three prerequisites.
- The attribution link gets 5px padding and a ring 1px outside it. The review's ring, 3px inside, covered the link's small text.

## Follow-ups
none
