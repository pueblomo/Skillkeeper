import '@xyflow/react/dist/style.css';
import type { Competency, Prerequisite } from '../../shared/api/curriculum';
import { recommendation, suffix } from '../../shared/ui/form';
import {
  BaseEdge,
  Controls,
  type FlowEdge,
  type FlowEdgeProps,
  type FlowNode,
  ReactFlow,
} from './flow';

// In React Flow units. Chosen together, so that arrows and labels stay readable: change none alone.
const width = 144;
const height = 56;
const columnPitch = 168;
const rowPitch = 152;

/** The top is reserved for the controls. */
const wholeGraph = {
  padding: { top: '60px', right: '8px', bottom: '24px', left: '8px' },
  maxZoom: 1,
} as const;
/** Readable names matter more at first than seeing everything. */
const firstView = { ...wholeGraph, minZoom: 0.8 };

/** The row of each competency: one below its deepest prerequisite. */
export function layers(edges: Prerequisite[]): Map<string, number> {
  const rows = new Map<string, number>();
  for (const { competencyId, prerequisiteId } of edges)
    rows.set(competencyId, 0).set(prerequisiteId, 0);
  // Once per competency is enough for any chain, and ends on a cycle too.
  for (let pass = 0; pass < rows.size; pass++)
    for (const { competencyId, prerequisiteId } of edges)
      rows.set(
        competencyId,
        Math.max(
          rows.get(competencyId) ?? 0,
          (rows.get(prerequisiteId) ?? 0) + 1,
        ),
      );
  return rows;
}

/** A straight arrow whose label is not in the middle, where labels would cover each other. */
function LabelledEdge({
  id,
  label,
  data,
  sourceX,
  sourceY,
  targetX,
  targetY,
  markerEnd,
}: FlowEdgeProps) {
  const share = data.labelOffset / (targetY - sourceY);
  return (
    <BaseEdge
      id={id}
      path={`M ${sourceX},${sourceY}L ${targetX},${targetY}`}
      label={label}
      labelX={sourceX + (targetX - sourceX) * share}
      labelY={sourceY + data.labelOffset}
      labelBgPadding={[4, 2]}
      markerEnd={markerEnd}
    />
  );
}

// Outside the component: a new object on each render makes React Flow redraw.
const edgeTypes = { labelled: LabelledEdge };

export default function PrerequisiteGraph({
  competencies,
  edges,
}: {
  competencies: Competency[];
  edges: Prerequisite[];
}) {
  const rows = layers(edges);
  const byRow: Competency[][] = [];
  for (const competency of competencies) {
    const row = rows.get(competency.id);
    if (row !== undefined) (byRow[row] ??= []).push(competency);
  }
  // reduce skips empty rows, which only a cycle could leave.
  const widest = byRow.reduce((most, row) => Math.max(most, row.length), 0);

  const columns = new Map<string, number>();
  const nodes = byRow.flatMap((members, row) =>
    members.map((competency, index): FlowNode => {
      const column = Math.floor((widest - members.length) / 2) + index;
      columns.set(competency.id, column);
      return {
        id: competency.id,
        position: {
          // Odd rows are shifted, so an arrow that skips one row passes between its nodes.
          x: column * columnPitch + (row % 2) * (columnPitch / 2),
          y: row * rowPitch,
        },
        data: {
          label: <span>{competency.name + suffix(competency.status)}</span>,
        },
        width,
        height,
        targetPosition: 'top',
        sourcePosition: 'bottom',
        handles: [
          { type: 'target', position: 'top', x: width / 2, y: 0 },
          { type: 'source', position: 'bottom', x: width / 2, y: height },
        ],
      };
    }),
  );

  const arrows = edges.map((edge): FlowEdge => {
    const { competencyId: target, prerequisiteId: source } = edge;
    const skipsRow = (rows.get(target) ?? 0) - (rows.get(source) ?? 0) > 1;
    const sum = (columns.get(source) ?? 0) + (columns.get(target) ?? 0);
    return {
      id: `${source}-${target}`,
      type: 'labelled',
      source,
      target,
      label: recommendation(edge),
      data: { labelOffset: skipsRow ? 12 : sum % 2 ? 60 : 36 },
      markerEnd: {
        type: 'arrowclosed',
        width: 20,
        height: 20,
        color: 'var(--muted)',
      },
      // It would be read as two ids. The list says the same in words.
      domAttributes: { 'aria-hidden': true },
    };
  });

  return (
    <div className="graph">
      <ReactFlow
        aria-label="Prerequisite graph"
        nodes={nodes}
        edges={arrows}
        edgeTypes={edgeTypes}
        fitView
        fitViewOptions={firstView}
        minZoom={0.2}
        maxZoom={1.5}
        nodesDraggable={false}
        nodesConnectable={false}
        nodesFocusable={false}
        edgesFocusable={false}
        elementsSelectable={false}
        preventScrolling={false}
        zoomOnScroll={false}
        zoomOnDoubleClick={false}
      >
        <Controls
          position="top-right"
          orientation="horizontal"
          showInteractive={false}
          fitViewOptions={wholeGraph}
        />
      </ReactFlow>
    </div>
  );
}
