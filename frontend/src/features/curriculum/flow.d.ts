// Only the parts of React Flow 13.1.0 that PrerequisiteGraph uses. Check them on every upgrade.
import type { ComponentType, ReactNode } from 'react';

type Side = 'top' | 'bottom';
type FitView = {
  padding: Record<'top' | 'right' | 'bottom' | 'left', `${number}px`>;
  minZoom?: number;
  maxZoom: number;
};

export type FlowNode = {
  id: string;
  position: { x: number; y: number };
  data: { label: ReactNode };
  width: number;
  height: number;
  sourcePosition: Side;
  targetPosition: Side;
  handles: {
    type: 'source' | 'target';
    position: Side;
    x: number;
    y: number;
  }[];
};

export type FlowEdge = {
  id: string;
  type: string;
  source: string;
  target: string;
  label: string;
  data: { labelOffset: number };
  markerEnd: {
    type: 'arrowclosed';
    width: number;
    height: number;
    color: string;
  };
  domAttributes: { 'aria-hidden': true };
};

export type FlowEdgeProps = Pick<FlowEdge, 'id' | 'label' | 'data'> & {
  sourceX: number;
  sourceY: number;
  targetX: number;
  targetY: number;
  markerEnd?: string;
};

export const BaseEdge: ComponentType<{
  id: string;
  path: string;
  label: string;
  labelX: number;
  labelY: number;
  labelBgPadding: [number, number];
  markerEnd: string | undefined;
}>;

export const Controls: ComponentType<{
  position: 'top-right';
  orientation: 'horizontal';
  showInteractive: boolean;
  fitViewOptions: FitView;
}>;

export const ReactFlow: ComponentType<{
  'aria-label': string;
  nodes: FlowNode[];
  edges: FlowEdge[];
  edgeTypes: Record<string, ComponentType<FlowEdgeProps>>;
  fitView: boolean;
  fitViewOptions: FitView;
  minZoom: number;
  maxZoom: number;
  onMove: (event: unknown, viewport: { zoom: number }) => void;
  nodesDraggable: boolean;
  nodesConnectable: boolean;
  nodesFocusable: boolean;
  edgesFocusable: boolean;
  elementsSelectable: boolean;
  preventScrolling: boolean;
  zoomOnScroll: boolean;
  zoomOnDoubleClick: boolean;
  children: ReactNode;
}>;
