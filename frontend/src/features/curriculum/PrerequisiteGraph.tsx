import '@xyflow/react/dist/style.css';
import type { Competency, Prerequisite } from '../../shared/api/curriculum';
import { recommendation, suffix } from '../../shared/ui/form';
import {
  BaseEdge,
  Controls,
  EdgeLabelRenderer,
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
/** Distances of an arrow's label below its source, best first. */
const labelOffsets = [32, 52, 72, 12];
/** More than the longest label, "Understanding, level 5", needs. */
const labelSize = { width: 144, height: 20 };

/** The top is reserved for the controls. */
const wholeGraph = {
  padding: { top: '60px', right: '8px', bottom: '24px', left: '8px' },
  maxZoom: 1,
} as const;
/** Readable names matter more at first than seeing everything. */
const firstView = { ...wholeGraph, minZoom: 0.8 };

const zoomLimits = { minZoom: 0.2, maxZoom: 1.5 };

/** A zoom button is disabled at its limit and would drop the focus. Fit View never is. */
function keepFocus(_: unknown, { zoom }: { zoom: number }) {
  const { activeElement } = document;
  if (
    (zoom >= zoomLimits.maxZoom &&
      activeElement?.matches('.react-flow__controls-zoomin')) ||
    (zoom <= zoomLimits.minZoom &&
      activeElement?.matches('.react-flow__controls-zoomout'))
  )
    activeElement.parentElement
      ?.querySelector<HTMLElement>('.react-flow__controls-fitview')
      ?.focus();
}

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
    <>
      <BaseEdge
        id={id}
        path={`M ${sourceX},${sourceY}L ${targetX},${targetY}`}
        markerEnd={markerEnd}
      />
      {label && (
        // Above all arrows, or a later arrow would run through the text.
        <EdgeLabelRenderer>
          <span
            className="graph-label"
            aria-hidden="true"
            style={{
              left: sourceX + (targetX - sourceX) * share,
              top: sourceY + data.labelOffset,
            }}
          >
            {label}
          </span>
        </EdgeLabelRenderer>
      )}
    </>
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

  const lefts = new Map<string, number>();
  const nodes = byRow.flatMap((members, row) =>
    members.map((competency, index): FlowNode => {
      const column = Math.floor((widest - members.length) / 2) + index;
      // Odd rows are shifted, so an arrow that skips one row passes between its nodes.
      const x = column * columnPitch + (row % 2) * (columnPitch / 2);
      lefts.set(competency.id, x);
      return {
        id: competency.id,
        position: { x, y: row * rowPitch },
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

  const left = (id: string) => lefts.get(id) ?? 0;
  const labels: { x: number; y: number }[] = [];
  /** The first offset where the label covers no earlier one. */
  function placeLabel(source: string, target: string): number {
    const top = (rows.get(source) ?? 0) * rowPitch;
    const drop = (rows.get(target) ?? 0) * rowPitch - top - height;
    const from = left(source);
    const across = left(target) - from;
    const at = (offset: number) => ({
      x: from + (across * offset) / drop,
      y: top + offset,
    });
    const free = labelOffsets.find((offset) => {
      const { x, y } = at(offset);
      return labels.every(
        (label) =>
          Math.abs(label.x - x) >= labelSize.width ||
          Math.abs(label.y - y) >= labelSize.height,
      );
    });
    // shortcut: labels can still overlap when nothing is free, use a layout library if graphs grow.
    const offset = free ?? 32;
    labels.push(at(offset));
    return offset;
  }

  // A fixed order, so that labels do not depend on which edge was added first.
  const ordered = [...edges].sort(
    (a, b) =>
      left(a.prerequisiteId) - left(b.prerequisiteId) ||
      left(a.competencyId) - left(b.competencyId) ||
      (rows.get(a.competencyId) ?? 0) - (rows.get(b.competencyId) ?? 0),
  );
  const arrows = ordered.map((edge): FlowEdge => {
    const { competencyId: target, prerequisiteId: source } = edge;
    const label = recommendation(edge);
    return {
      id: `${source}-${target}`,
      type: 'labelled',
      source,
      target,
      label,
      data: { labelOffset: label ? placeLabel(source, target) : 0 },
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
        {...zoomLimits}
        onMove={keepFocus}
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
