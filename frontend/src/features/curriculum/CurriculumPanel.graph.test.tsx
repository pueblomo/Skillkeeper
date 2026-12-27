import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import type { Competency } from '../../shared/api/curriculum';
import { CurriculumPanel } from './CurriculumPanel';

// CH-42, requirement 19: the list does not depend on the graph view.

vi.mock('./PrerequisiteGraph', () => {
  throw new Error('chunk failed to load');
});

const account = { userId: 'u1', username: 'alice', csrfToken: 'csrf-123' };
const competency = (id: string, name: string): Competency => ({
  id,
  name,
  description: '',
  type: 'KNOWLEDGE',
  status: 'ACTIVE',
  revision: 1,
});

// React reports a caught error on the console.
beforeEach(() => {
  vi.spyOn(console, 'error').mockImplementation(() => {});
});
afterEach(() => {
  vi.restoreAllMocks();
});

it('keeps the list working when the graph cannot be loaded', async () => {
  let graph = {
    revision: 1,
    edges: [
      {
        competencyId: 'c1',
        prerequisiteId: 'c2',
        requiredDimension: null,
        recommendedLevel: null,
      },
    ],
  };
  vi.stubGlobal(
    'fetch',
    vi.fn<typeof fetch>().mockImplementation(async (input, init) => {
      const url = String(input);
      if (init?.method === 'DELETE') {
        graph = { revision: 2, edges: [] };
        return new Response(null, { status: 204 });
      }
      if (url === '/api/v1/graph') return Response.json(graph);
      return Response.json(
        url.includes('/competencies')
          ? [competency('c1', 'Testing'), competency('c2', 'Async')]
          : [],
      );
    }),
  );
  render(<CurriculumPanel account={account} />);
  fireEvent.click(await screen.findByRole('button', { name: 'Show graph' }));
  expect(await screen.findByRole('alert')).toHaveTextContent(
    'Could not load the graph. The list above has the same information.',
  );

  const name = 'Remove Async as prerequisite of Testing';
  fireEvent.click(screen.getByRole('button', { name }));
  await waitFor(() =>
    expect(screen.queryByRole('button', { name })).toBeNull(),
  );
  expect(screen.getByRole('button', { name: 'Edit Testing' })).toBeVisible();
});
