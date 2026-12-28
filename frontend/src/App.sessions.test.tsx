import {
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { App } from './App';

// CH-40 requirements 1, 3, 16, 17 and 19 through the whole page.

const exercise = (id: string, title: string) => ({
  id,
  title,
  instructions: `Steps of ${title}`,
  mode: 'APPLY',
  durationMinutes: 25,
  difficulty: 'MEDIUM',
  materials: '',
  successCriteria: '',
  status: 'ACTIVE',
  revision: 1,
  competencyIds: [],
});

type Sent = { url: string; csrf: string | null; body: unknown };

function stubServer(signedIn = true) {
  const state = {
    sessions: [] as object[],
    writes: [] as Sent[],
    fail: null as number | null,
  };
  const session = {
    id: 's1',
    status: 'STARTED',
    mode: 'APPLY',
    startedAt: 1_800_000_000,
    endedAt: null,
    elapsedSeconds: 600,
    durationMinutes: null,
    outcome: null,
    reflection: '',
    competencyIds: [],
    exerciseId: 'e1',
    title: 'Kata',
    instructions: 'Steps of Kata',
    materials: '',
    successCriteria: '',
    plannedMinutes: 25,
    difficulty: 'MEDIUM',
    evidenceCount: 0,
  };
  vi.stubGlobal(
    'fetch',
    vi.fn<typeof fetch>().mockImplementation(async (input, init) => {
      const url = String(input).split('?')[0] ?? '';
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
        const body: unknown = init.body ? JSON.parse(String(init.body)) : null;
        const csrf = new Headers(init.headers).get('X-CSRF-Token');
        state.writes.push({ url, csrf, body });
        if (state.fail !== null)
          return Response.json({ error: 'refused' }, { status: state.fail });
        if (url === '/api/v1/sessions') {
          state.sessions = [session];
          return Response.json({ id: 's1' }, { status: 201 });
        }
        state.sessions = [
          {
            ...session,
            status: 'COMPLETED',
            endedAt: session.startedAt + 600,
            durationMinutes: 10,
          },
        ];
        return new Response(null, { status: 204 });
      }
      if (url === '/api/v1/sessions') return Response.json(state.sessions);
      if (url === '/api/v1/graph')
        return Response.json({ revision: 0, edges: [] });
      return Response.json(
        url === '/api/v1/exercises'
          ? [exercise('e1', 'Kata'), exercise('e2', 'Reading')]
          : [],
      );
    }),
  );
  return state;
}

const button = (name: string) => screen.getByRole('button', { name });

it('starts an exercise, finishes it and shows it in the history', async () => {
  const state = stubServer();
  render(<App />);
  const kata = await screen.findByRole('button', { name: 'Start Kata' });
  await waitFor(() => expect(kata).toBeEnabled());
  fireEvent.click(kata);

  const practice = within(
    screen.getByRole('region', { name: 'Practice session' }),
  );
  expect(
    await practice.findByRole('heading', { level: 3, name: 'Kata' }),
  ).toBeVisible();
  expect(practice.getByText('Steps of Kata')).toBeVisible();
  expect(practice.getByRole('timer')).toHaveTextContent(/^10:0\d$/);
  await waitFor(() => expect(practice.getByText('Finish')).toBeEnabled());
  for (const title of ['Kata', 'Reading'])
    expect(button(`Start ${title}`)).toBeDisabled();

  fireEvent.click(practice.getByRole('button', { name: 'Finish' }));
  expect(practice.getByLabelText('Duration (minutes)')).toHaveValue(10);
  fireEvent.click(practice.getByRole('button', { name: 'Save session' }));
  expect(await practice.findByText('History (1)')).toBeVisible();
  await waitFor(() => expect(button('Start Reading')).toBeEnabled());

  expect(state.writes[0]).toEqual({
    url: '/api/v1/sessions',
    csrf: 'csrf-123',
    body: { exerciseId: 'e1' },
  });
  expect(state.writes[1]?.url).toBe('/api/v1/sessions/s1/complete');
  expect(state.writes).toHaveLength(2);
});

it('shows a failed start next to the exercise', async () => {
  const state = stubServer();
  state.fail = 404;
  render(<App />);
  const kata = await screen.findByRole('button', { name: 'Start Kata' });
  await waitFor(() => expect(kata).toBeEnabled());
  fireEvent.click(kata);
  const alert = await screen.findByRole('alert');
  expect(alert).toHaveTextContent(
    'This exercise or a competency is no longer available. Reload the page.',
  );
  expect(alert.closest('li')).toContainElement(button('Start Kata'));
  await waitFor(() => expect(button('Start Kata')).toBeEnabled());
});

it('places the card between competencies and exercises, only when signed in', async () => {
  stubServer();
  const { unmount } = render(<App />);
  await screen.findByRole('region', { name: 'Practice session' });
  const headings = screen
    .getAllByRole('heading', { level: 2 })
    .map((heading) => heading.textContent);
  expect(headings.slice(-2)).toEqual(['Practice session', 'Exercises']);
  unmount();

  stubServer(false);
  render(<App />);
  expect(await screen.findByRole('button', { name: 'Sign in' })).toBeVisible();
  expect(
    screen.queryByRole('heading', { name: 'Practice session' }),
  ).toBeNull();
});
