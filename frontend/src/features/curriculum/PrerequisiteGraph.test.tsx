import { render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { Competency } from '../../shared/api/curriculum';
import PrerequisiteGraph, { layers } from './PrerequisiteGraph';

// CH-42, requirement 16.

type Edge = {
  competencyId: string;
  prerequisiteId: string;
  requiredDimension: 'UNDERSTANDING' | 'APPLICATION' | null;
  recommendedLevel: number | null;
};
const edge = (
  competencyId: string,
  prerequisiteId: string,
  requiredDimension: Edge['requiredDimension'] = null,
  recommendedLevel: number | null = null,
): Edge => ({
  competencyId,
  prerequisiteId,
  requiredDimension,
  recommendedLevel,
});
const competency = (
  id: string,
  name: string,
  status: Competency['status'] = 'ACTIVE',
): Competency => ({
  id,
  name,
  description: '',
  type: 'KNOWLEDGE',
  status,
  revision: 1,
});

beforeEach(() => {
  // React Flow uses both; jsdom has neither.
  vi.stubGlobal(
    'ResizeObserver',
    class {
      observe() {}
      unobserve() {}
      disconnect() {}
    },
  );
  Object.defineProperty(SVGElement.prototype, 'getBBox', {
    configurable: true,
    value: () => ({ x: 0, y: 0, width: 0, height: 0 }),
  });
});

describe('layers', () => {
  it('puts each competency one row below its deepest prerequisite', () => {
    // Given in the wrong order on purpose: c needs b, b needs a.
    expect(layers([edge('c', 'b'), edge('b', 'a')])).toEqual(
      new Map([
        ['a', 0],
        ['b', 1],
        ['c', 2],
      ]),
    );
    // A diamond with a short cut: d needs a, b and c.
    expect(
      layers([
        edge('d', 'a'),
        edge('d', 'b'),
        edge('d', 'c'),
        edge('c', 'b'),
        edge('b', 'a'),
      ]),
    ).toEqual(
      new Map([
        ['a', 0],
        ['b', 1],
        ['c', 2],
        ['d', 3],
      ]),
    );
    expect(layers([])).toEqual(new Map());
  });

  it('ends on a cycle, which the server never sends', () => {
    const rows = layers([edge('a', 'b'), edge('b', 'c'), edge('c', 'a')]);
    expect([...rows.keys()].sort()).toEqual(['a', 'b', 'c']);
    for (const row of rows.values()) expect(Number.isFinite(row)).toBe(true);
  });
});

describe('graph', () => {
  it('draws connected competencies and an arrow from each prerequisite', () => {
    const { container } = render(
      <PrerequisiteGraph
        competencies={[
          competency('c1', 'Async'),
          competency('c2', 'Testing'),
          competency('c3', 'Lifetimes', 'PAUSED'),
          competency('c4', 'Alone'),
          competency('c5', 'Retired', 'ARCHIVED'),
        ]}
        edges={[
          edge('c1', 'c2', 'UNDERSTANDING', 3),
          edge('c1', 'c3', 'APPLICATION'),
          edge('c5', 'c1'),
        ]}
      />,
    );
    for (const name of [
      'Async',
      'Testing',
      'Lifetimes (paused)',
      'Retired (archived)',
    ])
      expect(screen.getByText(name)).toBeInTheDocument();
    expect(screen.queryByText('Alone')).toBeNull();
    expect(screen.getByText('Understanding, level 3')).toBeInTheDocument();
    expect(screen.getByText('Application')).toBeInTheDocument();

    // React Flow names an edge after the ids of its ends.
    for (const [from, to] of [
      ['c2', 'c1'],
      ['c3', 'c1'],
      ['c1', 'c5'],
    ])
      expect(
        screen.getByLabelText(`Edge from ${from} to ${to}`),
      ).toBeInTheDocument();
    const paths = container.querySelectorAll('.react-flow__edge-path');
    expect(paths).toHaveLength(3);
    for (const path of paths) expect(path).toHaveAttribute('marker-end');
  });

  it('draws the rest when an edge names an unknown competency', () => {
    render(
      <PrerequisiteGraph
        competencies={[competency('c1', 'Async'), competency('c2', 'Testing')]}
        edges={[edge('c1', 'c2'), edge('c1', 'gone')]}
      />,
    );
    expect(screen.getByText('Async')).toBeInTheDocument();
    expect(screen.getByText('Testing')).toBeInTheDocument();
  });
});
