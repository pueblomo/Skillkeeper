import {
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { App } from './App';

// Requirements 14 and 18: exercises are shown when signed in and follow the panel above.

function stubServer(signedIn: boolean) {
  const competencies: object[] = [];
  vi.stubGlobal(
    'fetch',
    vi.fn<typeof fetch>().mockImplementation(async (input, init) => {
      const url = String(input);
      if (url === '/health') return Response.json({ status: 'ok' });
      if (url === '/api/v1/auth/setup')
        return Response.json({ required: false });
      if (!signedIn)
        return Response.json({ error: 'unauthenticated' }, { status: 401 });
      if (url === '/api/v1/auth/session')
        return Response.json({
          userId: 'u1',
          username: 'alice',
          csrfToken: 'csrf-123',
        });
      if (init?.method === 'POST') {
        competencies.push({
          ...JSON.parse(String(init.body)),
          id: 'c1',
          status: 'ACTIVE',
          revision: 1,
        });
        return Response.json({ id: 'c1' }, { status: 201 });
      }
      if (url === '/api/v1/graph')
        return Response.json({ revision: 0, edges: [] });
      return Response.json(
        url.startsWith('/api/v1/competencies') ? competencies : [],
      );
    }),
  );
}

it('offers a competency added above in the exercise form and filter', async () => {
  stubServer(true);
  render(<App />);
  const exercises = within(
    await screen.findByRole('region', { name: 'Exercises' }),
  );
  expect(
    await exercises.findByText(
      'No competencies yet. Add one above to link it.',
    ),
  ).toBeVisible();

  const add = screen.getByRole('button', { name: 'Add competency' });
  const form = add.closest('form');
  if (!form) throw new Error('no competency form');
  fireEvent.change(within(form).getByLabelText('Name'), {
    target: { value: 'Ownership' },
  });
  fireEvent.click(add);

  expect(
    await exercises.findByRole('checkbox', { name: 'Ownership' }),
  ).toBeVisible();
  const filters = within(
    exercises.getByRole('group', { name: 'Filter exercises' }),
  );
  expect(
    within(filters.getByLabelText('Competency')).getByRole('option', {
      name: 'Ownership',
    }),
  ).toBeInTheDocument();
});

it('shows no exercises when signed out', async () => {
  stubServer(false);
  render(<App />);
  await waitFor(() =>
    expect(screen.getByRole('button', { name: 'Sign in' })).toBeVisible(),
  );
  expect(screen.queryByRole('heading', { name: 'Exercises' })).toBeNull();
});
