import {
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import type { Competency } from '../../shared/api/curriculum';
import { ExercisePanel } from './ExercisePanel';

const account = { userId: 'u1', username: 'alice', csrfToken: 'csrf-123' };
const testing: Competency = {
  id: 'c1',
  name: 'Testing',
  description: '',
  type: 'KNOWLEDGE',
  status: 'ACTIVE',
  revision: 1,
};
const kata = {
  id: 'e1',
  title: 'Kata',
  instructions: '',
  mode: 'PRACTICE',
  durationMinutes: 25,
  difficulty: 'MEDIUM',
  materials: '',
  successCriteria: '',
  status: 'ACTIVE',
  revision: 1,
  createdAt: 1,
  updatedAt: 1,
  competencyIds: [],
};

// Requirements 3 and 16
it.each(['Add exercise', 'Save'])(
  'keeps a ticked competency that is archived before "%s"',
  async (submit) => {
    const bodies: unknown[] = [];
    vi.stubGlobal(
      'fetch',
      vi.fn<typeof fetch>().mockImplementation(async (_url, init) => {
        if (!init?.body) return Response.json([kata]);
        bodies.push(JSON.parse(String(init.body)));
        return init.method === 'POST'
          ? Response.json({ id: 'e2' }, { status: 201 })
          : new Response(null, { status: 204 });
      }),
    );
    const view = render(
      <ExercisePanel account={account} competencies={[testing]} />,
    );
    fireEvent.click(await screen.findByRole('button', { name: 'Edit Kata' }));
    const form = within(
      screen.getByRole('form', {
        name: submit === 'Save' ? 'Edit exercise' : 'New exercise',
      }),
    );
    fireEvent.change(form.getByLabelText('Title'), {
      target: { value: 'Typed' },
    });
    fireEvent.change(form.getByLabelText('Duration (minutes)'), {
      target: { value: '5' },
    });
    fireEvent.click(form.getByRole('checkbox', { name: 'Testing' }));

    view.rerender(
      <ExercisePanel
        account={account}
        competencies={[{ ...testing, status: 'ARCHIVED' }]}
      />,
    );
    expect(
      form.getByRole('checkbox', { name: 'Testing (archived)' }),
    ).toBeChecked();
    fireEvent.click(form.getByRole('button', { name: submit }));
    // Once saved, the archived competency is no longer offered.
    await waitFor(() => expect(screen.queryByRole('checkbox')).toBeNull());
    expect(bodies).toEqual([
      expect.objectContaining({ title: 'Typed', competencyIds: ['c1'] }),
    ]);
  },
);
