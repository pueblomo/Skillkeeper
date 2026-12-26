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

describe('removing a membership', () => {
  it.each([
    [404, false],
    [500, true],
  ])('answered with %i shows an error: %s', async (status, fails) => {
    let members = ['c1'];
    vi.stubGlobal(
      'fetch',
      vi.fn<typeof fetch>().mockImplementation(async (input, init) => {
        if (init?.method === 'DELETE') {
          if (status === 404) members = [];
          return Response.json({ error: 'x' }, { status });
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
    const remove = await screen.findByRole('button', {
      name: 'Remove Testing from Rust',
    });
    remove.focus();
    fireEvent.click(remove);
    if (fails) {
      expect(await screen.findByRole('alert')).toBeInTheDocument();
      await waitFor(() => expect(remove).toHaveFocus());
    } else {
      const heading = screen.getByRole('heading', { name: 'Rust' });
      await waitFor(() => expect(heading).toHaveFocus());
      expect(remove).not.toBeInTheDocument();
      expect(screen.queryByRole('alert')).toBeNull();
    }
  });
});
