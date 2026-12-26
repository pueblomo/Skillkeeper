RUN: 241

# Competency graph and soft prerequisites — design

The texts, labels and messages in `plan.md` steps 8 and 9 are exact and tested. This file adds layout, semantics and behaviour. It repeats a text only where it needs placing.

## Existing design
**Reuse**
- `frontend/src/features/curriculum/CurriculumPanel.tsx`: `skillItem` is the pattern for the new parts of `competencyItem`: rows with Remove, a small form, the alert, a focusable `h3`.
- `frontend/src/shared/ui/form.tsx`: `Alert`, `sentence`, `suffix`.
- `frontend/src/shared/ui/usePanel.ts`: loading, writing, pending, focus.
- `frontend/src/styles.css`: `.status-card`, `.item-list`, `.field`, `.button-quiet`, `.status-detail`, `.form-error`.

**Conventions**
- One column of cards inside `.curriculum`, at most 34rem wide, 1.5rem apart.
- Actions inside a list item are quiet buttons. Solid is for a card's main action.
- Status is always words, never colour alone.
- Light and dark follow `prefers-color-scheme` through the tokens.

**Unchanged**
- All tokens and existing CSS rules.
- The Skills, Practice session and Exercises cards, the "Show" filter and the two "New …" forms.
- In a competency item: name, type, description, "In: …" and Edit.

## Interaction and states
### Journeys
- **Add:** in the competency's item, choose what to learn first → optionally a level → Add. The new row above the form is the confirmation. No success message.
- **Remove:** one press, no confirmation dialog. It is easy to add again.
- **See the graph:** Show graph → pan and zoom → Hide graph. Editing stays in the list.

### List states
| State | What is shown |
| --- | --- |
| No prerequisites | No "Learn first:" line and no empty text. The form is enough. |
| Leads to nothing | No "Leads to:" line. |
| Nothing left to offer | No form. An alert for this item still shows, in the form's place. |
| Write pending | Remove and Add are disabled like all buttons of the panel. Selects stay usable. |
| Refused | Alert between the selects and Add. Both selects keep their values. |
| Item is being edited | The edit form replaces the whole item, as today. |

- An alert from Remove shows in the same place as one from Add: one place per item, as in a skill.

### Graph card states
| State | Below the advice text |
| --- | --- |
| No edges | "No prerequisites yet." |
| Closed | Show graph |
| Loading the chunk | Hide graph, then `p.status-detail` "Loading graph…" |
| Open | Hide graph, then the graph |
| Chunk failed | Hide graph, then the alert. No retry button: a page reload loads it again. |

- "No edges" means no edge with both competencies in the loaded list. Then there is nothing to draw.
- Show/Hide is never disabled by a pending write. It only changes the view.
- The graph starts closed. Its state is not stored.
- When an edit changes the graph while it is open, fit the view again. Give `PrerequisiteGraph` the graph revision as `key`. Otherwise a new node can lie outside the view.

### Focus and keyboard
- Tab order is DOM order: Remove buttons, Learn first, Recommended level, Add, Edit.
- Remove, or Add when its form is gone → the competency's `h3`. Add with choices left → stays on Add. A refused write → the pressed button.
- Show/Hide keeps focus on itself. It must stay the same button element.
- Inside the graph, only Zoom In, Zoom Out, Fit View and the "React Flow" link take focus. Nodes and edges do not.

### Screen readers
- The card is a region labelled by its `h2`. Node names are plain text, not headings.
- Pass `aria-label="Prerequisite graph"` to `ReactFlow`. It has the role `application`, which needs a name.
- React Flow names each arrow after two ids. Read aloud, these are long meaningless strings. Give every edge `domAttributes: { 'aria-hidden': true }`. The label attribute stays in place for the locked tests, and the list says the same in words.
- No new live region.

### Touch and wheel
- The mouse wheel over the graph scrolls the page. Dragging pans the graph.
- On touch, a swipe that starts on the graph pans it and does not scroll the page. The height limit below keeps page area around it to scroll with.

## Design contract
### Competency item
```
h3                                 {name}, id + tabIndex -1
p.status-detail                    type
[p]                                description
p                                  "In: …" / "Unassigned"
[p]                                "Learn first:"
[ul > li]                          span "{first} · Understanding, level 3 (paused)" + quiet "Remove"
[p]                                "Leads to: X, Y"
[form]
  div.field                        select "Learn first for {name}"
  div.field                        select "Recommended level for {name}"
  [alert]
  p > button.button-quiet          "Add"
button.button-quiet                "Edit"
```
- No new CSS here. `.item-list` already styles all of it, also with 120-character names.
- The form gets no heading. Its labels name the competency.
- "Leads to" names other competencies with `suffix`, as "In:" does for skills.
- An option in "Learn first" is name plus `suffix`. No `optgroup` in the level select.

### Graph card
```
section.status-card                aria-labelledby → h2
  h2                               "Prerequisite graph"
  p.status-detail                  the advice
  p.status-detail                  "No prerequisites yet."
  or
  button.button-quiet              "Show graph" / "Hide graph", aria-expanded
  [Suspense, error catch]
    div.graph                      React Flow
```
- The button is quiet: the graph is a second view of the list, not the main action.
- The card keeps the 34rem width.

### Graph layout
Numbers are React Flow units (px at zoom 1). They are chosen together, so change none alone.
- Node: 144 × 56. Name plus `suffix`, centred, at most 2 lines, then "…". The full name is in the list.
- Wrap the name in a `span`: the line limit needs its own element.
- Row pitch 152, column pitch 168. Row 0 at the top, arrows point down.
- Column of a row's first node: `floor((widest row − this row) / 2)`. Then shift odd rows by half a column (84). An arrow that skips one row and stays in its column then runs through the gap, not behind a node.
- Nodes in a row keep the order of `competencies`.
- Handles: `target` at the top centre, `source` at the bottom centre, both hidden.
- Straight arrows with a closed arrowhead at the target, 20 × 20, colour `var(--muted)`.
- Same colours for every node and arrow. Paused and archived are in the words.

**Arrow labels need a small custom edge.** React Flow puts a label at the middle of its arrow. With only two labelled prerequisites for one competency, the labels cover each other. I saw this in a prototype. The label position cannot be set on the built-in edges.
- Export `BaseEdge` from `flow.js` too, and type it in `flow.d.ts`.
- The edge type is about ten lines: a straight path, passed to `BaseEdge` with `label`, `labelX`, `labelY`, `markerEnd` and `labelBgPadding={[4, 2]}`.
- Put the label on the line, this far below the source:
  - arrow that skips a row: 12
  - otherwise 36 when source column + target column is even, 60 when it is odd
- No label without a dimension.
- Keep `edgeTypes` outside the component. A new object on each render makes React Flow warn and redraw.

### View and controls
- `fitView` with padding top 60px, right 8px, bottom 24px, left 8px. The top is reserved for the controls. Start between zoom 0.8 and 1, so names are readable. A larger graph starts cropped.
- `minZoom` 0.2, `maxZoom` 1.5.
- "Fit View" shows the whole graph: same padding, at most zoom 1, without the 0.8 limit.
- `Controls` at the top right, horizontal, `showInteractive={false}`.
- Also switch off `zoomOnDoubleClick`. The other switches are in plan step 9.
- Keep the React Flow attribution link.

### `styles.css`
Add only this, at the end. No new tokens. The `.graph` prefix is needed: the global `button` rule and the library's own rules would win otherwise.
```css
.graph {
  height: min(24rem, 60vh);
  margin-top: 1rem;
  border: 1px solid var(--border);
  border-radius: 0.5rem;
  overflow: hidden;
}
.graph .react-flow {
  --xy-background-color: var(--background);
  --xy-node-background-color: var(--surface);
  --xy-node-color: var(--text);
  --xy-node-border: 1px solid var(--muted);
  --xy-node-border-radius: 0.5rem;
  --xy-edge-stroke: var(--muted);
  --xy-edge-label-background-color: var(--background);
  --xy-edge-label-color: var(--text);
  --xy-attribution-background-color: transparent;
}
.graph .react-flow__node {
  display: grid;
  align-items: center;
  padding: 0.25rem 0.5rem;
  font-size: 0.875rem;
  line-height: 1.3;
}
.graph .react-flow__node span {
  display: -webkit-box;
  overflow: hidden;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
}
.graph .react-flow__handle {
  visibility: hidden;
}
.graph .react-flow__edge-text {
  font-size: 0.75rem;
}
.graph .react-flow__attribution a {
  color: var(--muted);
}
.graph .react-flow__controls {
  gap: 0.25rem;
  margin: 0.5rem;
  box-shadow: none;
}
.graph .react-flow__controls-button {
  width: 44px;
  height: 44px;
  border: 1px solid var(--muted);
  background: var(--surface);
  color: var(--accent);
}
.graph .react-flow__controls-button svg {
  max-width: 1rem;
  max-height: 1rem;
}
```

### What was tried
A throwaway prototype outside the repo, with the real `styles.css` and React Flow 13.1.0, in headless Chrome:
- No horizontal page overflow at 1280, 375 and 320px, with a 120-character unbroken name.
- Zoom buttons are 44 × 44px. The wheel over the graph scrolled the page.
- Dark was looked at only at 375px, light at all three widths.
- The four locked tests in `PrerequisiteGraph.test.tsx` passed with this layout.
- Contrast from the token values: names and labels at least 11:1 on the page background, `--muted` lines at least 5.7:1.

Not tried: touch, the content security policy, Safari and Firefox, and the built app.

**Known limits**
- With about five or more labelled prerequisites for one competency, some arrow labels still overlap.
- An arrow that skips two or more rows can pass behind a node.
- The list always has the full information. Do not add a layout library for this.

No icons, badges, legend, minimap, background pattern, node colours, tooltips or animation.

## Verification
Use a browser against a local server with a temporary data directory and setup token. Headless Chrome through `@playwright/test` with `channel: 'chrome'` worked here. If no browser is available, say which checks did not run.

**List**, at 1280×800 and 375×812, light and dark
- [ ] The new parts look like the member rows and link form of a skill.
- [ ] Remove, Add and both selects are at least 44px high.
- [ ] A prerequisite with a 120-character unbroken name, dimension, level and "(paused)" wraps inside the card, also at 320px.
- [ ] The Skills card looks as before.

**Graph**, at 1280×800, 375×812 and 320×568, light and dark
- [ ] Two labelled prerequisites for one competency: both labels are fully readable.
- [ ] A chain A → B → C plus A → C: all three arrows are visible, and none runs behind B.
- [ ] On opening, the controls cover no node of a two-row graph.
- [ ] Seven prerequisites for one competency: Fit View shows all eight nodes.
- [ ] A 120-character name stays inside its node and ends in "…".
- [ ] Paused and archived are written in the node.
- [ ] `scrollWidth <= clientWidth` with the graph open.
- [ ] The wheel over the graph scrolls the page, and dragging pans the graph.
- [ ] At 320×568 page area stays visible above or below the graph.

**States**
- [ ] No edges, closed, loading, open and failed chunk look as in the table. Block the chunk request for the last one.
- [ ] With the graph open, add and remove a prerequisite: the graph follows and the new node is in view.
- [ ] Remove the last prerequisite with the graph open: "No prerequisites yet." and no button.
- [ ] Two tabs: change the graph in A, then add in B. The alert shows above Add, both selects keep their values, and the second press works.
- [ ] A loop is refused with its message in the right item.
- [ ] No content security policy error in the console with the graph open.

**Keyboard only**
- [ ] Add with a level, remove it, show the graph, zoom, fit, hide.
- [ ] Focus follows the rules above, never ends on `body` after an action, and is visible in both themes, also on the zoom buttons.
- [ ] Tab reaches no node and no arrow.

**Accessibility snapshot**
- [ ] Region "Prerequisite graph" with an `application` of the same name inside.
- [ ] Node names are read. No text like "Edge from … to …" is exposed.
- [ ] Zoom buttons have names.

**Covered by locked tests** (do not edit): texts, options, request bodies, messages, kept values, most focus moves, card order, the toggle and the failed chunk (`CurriculumPanel.prerequisites.test.tsx`, `CurriculumPanel.graph.test.tsx`), rows, names and arrow direction (`PrerequisiteGraph.test.tsx`), and the real-server flow at 375px (`frontend/e2e/auth.spec.ts`, CI only).

**Not covered by tests:** label positions, hidden handles, target sizes, contrast, wrapping, the loading text, refitting after an edit and hidden arrows for screen readers. The designer review checks these.
