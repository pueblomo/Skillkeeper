import {
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { CurriculumPanel } from './CurriculumPanel';

const account = { userId: 'u1', username: 'alice', csrfToken: 'csrf-123' };
const retry = () => screen.getByRole('button', { name: 'Retry loading' });
const offline = async (): Promise<Response> => {
  throw new TypeError('offline');
};

describe('focus after a failed retry', () => {
  it('returns focus to Retry when the first load fails again', async () => {
    vi.stubGlobal('fetch', vi.fn<typeof fetch>().mockImplementation(offline));
    render(<CurriculumPanel account={account} />);
    const first = await screen.findByRole('button', { name: 'Retry loading' });
    first.focus();
    fireEvent.click(first);
    await waitFor(() => expect(retry()).toHaveFocus());
    expect(retry()).not.toBe(first);
  });

  it('keeps focus on Retry, not the heading, when a reload fails again', async () => {
    const rust = {
      id: 's1',
      name: 'Rust',
      description: '',
      targetDescription: '',
      priority: 'NORMAL',
      status: 'ACTIVE',
      revision: 1,
      createdAt: 1,
      updatedAt: 1,
      competencyIds: [],
    };
    const mock = vi
      .fn<typeof fetch>()
      .mockImplementation(async (input) =>
        Response.json(
          String(input) === '/api/v1/graph'
            ? { revision: 0, edges: [] }
            : String(input).includes('/skills')
              ? [rust]
              : [],
        ),
      );
    vi.stubGlobal('fetch', mock);
    render(<CurriculumPanel account={account} />);
    const add = await screen.findByRole('button', { name: 'Add skill' });
    // The write succeeds, every later read fails.
    mock.mockImplementation(async (_input, init) => {
      if (init?.method && init.method !== 'GET')
        return new Response(null, { status: 204 });
      return offline();
    });
    const form = add.closest('form');
    if (!form) throw new Error('no form around Add skill');
    fireEvent.change(within(form).getByLabelText('Name'), {
      target: { value: 'Go' },
    });
    fireEvent.click(add);
    const first = await screen.findByRole('button', { name: 'Retry loading' });
    await waitFor(() => expect(first).toBeEnabled());
    first.focus();
    fireEvent.click(first);
    await waitFor(() => expect(retry()).toHaveFocus());
    expect(screen.getByRole('button', { name: 'Edit Rust' })).toBeVisible();
  });
});
