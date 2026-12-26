import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { CurriculumPanel } from './CurriculumPanel';

const account = { userId: 'u1', username: 'alice', csrfToken: 'csrf-123' };
const item = { description: '', status: 'ACTIVE', revision: 1 };
const times = { createdAt: 1, updatedAt: 1 };
const testing = {
  ...item,
  ...times,
  id: 'c1',
  name: 'Testing',
  type: 'PRACTICAL',
};
const rust = {
  ...item,
  ...times,
  id: 's1',
  name: 'Rust',
  targetDescription: '',
  priority: 'NORMAL',
  competencyIds: ['c1'],
};

describe('stale lists', () => {
  it('reloads when the membership was already removed elsewhere', async () => {
    let members = ['c1'];
    vi.stubGlobal(
      'fetch',
      vi.fn<typeof fetch>().mockImplementation(async (input, init) => {
        if (init?.method === 'DELETE') {
          members = [];
          return Response.json({ error: 'not_found' }, { status: 404 });
        }
        if (String(input) === '/api/v1/graph')
          return Response.json({ revision: 0, edges: [] });
        return Response.json(
          String(input).includes('/skills')
            ? [{ ...rust, competencyIds: members }]
            : [testing],
        );
      }),
    );
    render(<CurriculumPanel account={account} />);
    const remove = 'Remove Testing from Rust';
    fireEvent.click(await screen.findByRole('button', { name: remove }));
    await waitFor(() =>
      expect(screen.queryByRole('button', { name: remove })).toBeNull(),
    );
  });

  it('marks paused competencies in the link picker', async () => {
    vi.stubGlobal(
      'fetch',
      vi
        .fn<typeof fetch>()
        .mockImplementation(async (input) =>
          Response.json(
            String(input) === '/api/v1/graph'
              ? { revision: 0, edges: [] }
              : String(input).includes('/skills')
                ? [{ ...rust, competencyIds: [] }]
                : [{ ...testing, status: 'PAUSED' }],
          ),
        ),
    );
    render(<CurriculumPanel account={account} />);
    expect(
      await screen.findByRole('option', { name: 'Testing (paused)' }),
    ).toBeInTheDocument();
  });
});
