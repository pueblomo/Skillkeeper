import { fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, expect, it, vi } from 'vitest';
import type { Competency, Prerequisite } from '../../shared/api/curriculum';
import PrerequisiteGraph from './PrerequisiteGraph';

// CH-42, design review rounds 1 and 2: readable arrow labels, and focus at the zoom limits.

const edge = (competencyId: string, prerequisiteId: string): Prerequisite => ({
  competencyId,
  prerequisiteId,
  requiredDimension: 'UNDERSTANDING',
  recommendedLevel: 3,
});

function draw(edges: Prerequisite[]) {
  const ids = new Set(
    edges.flatMap((item) => [item.competencyId, item.prerequisiteId]),
  );
  const competencies = [...ids].sort().map((id): Competency => ({
    id,
    name: id,
    description: '',
    type: 'KNOWLEDGE',
    status: 'ACTIVE',
    revision: 1,
  }));
  return render(
    <PrerequisiteGraph competencies={competencies} edges={edges} />,
  );
}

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

it.each([
  ['two that share two', ['c-a', 'c-b', 'd-a', 'd-b']],
  ['two that share three', ['y-a', 'z-a', 'y-b', 'z-b', 'y-c', 'z-c']],
  [
    'two that share three, unlucky order',
    ['d-a', 'd-b', 'e-a', 'e-c', 'd-c', 'e-b'],
  ],
  ['four for one', ['z-a', 'z-b', 'z-c', 'z-d']],
  ['a chain with a short cut', ['b-a', 'c-b', 'c-a']],
])('keeps the arrow labels apart: %s', (_, pairs) => {
  const { container } = draw(
    pairs.map((pair) => edge(pair.slice(0, 1), pair.slice(2))),
  );
  const labels = [
    ...container.querySelectorAll<HTMLElement>(
      '.react-flow__edgelabel-renderer .graph-label',
    ),
  ].map(({ style }) => [parseFloat(style.left), parseFloat(style.top)]);
  expect(labels).toHaveLength(pairs.length);
  labels.forEach(([x = NaN, y = NaN], index) => {
    for (const [otherX = NaN, otherY = NaN] of labels.slice(index + 1))
      // In Chrome a label is at most 136 wide and 19 high.
      expect(Math.abs(x - otherX) >= 136 || Math.abs(y - otherY) >= 19).toBe(
        true,
      );
  });
});

it('draws no label without a dimension', () => {
  const { container } = draw([
    { ...edge('b', 'a'), requiredDimension: null, recommendedLevel: null },
  ]);
  expect(container.querySelectorAll('.react-flow__edge-path')).toHaveLength(1);
  expect(container.querySelector('.graph-label')).toBeNull();
});

it.each(['Zoom In', 'Zoom Out'])(
  'moves the focus to Fit View when %s reaches its limit',
  (name) => {
    draw([edge('b', 'a')]);
    const button = screen.getByRole('button', { name });
    button.focus();
    fireEvent.click(button);
    expect(button).toHaveFocus();
    for (let press = 0; press < 20 && !button.matches(':disabled'); press++)
      fireEvent.click(button);
    expect(button).toBeDisabled();
    expect(screen.getByRole('button', { name: 'Fit View' })).toHaveFocus();
  },
);
