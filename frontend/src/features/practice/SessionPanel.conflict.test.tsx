import {
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { Alert } from '../../shared/ui/form';
import { SessionPanel } from './SessionPanel';

const running = {
  id: 's1',
  status: 'STARTED',
  mode: 'PRACTICE',
  startedAt: 1_800_000_000,
  endedAt: null,
  elapsedSeconds: 60,
  durationMinutes: null,
  outcome: null,
  reflection: '',
  competencyIds: [],
  exerciseId: null,
  title: null,
  instructions: '',
  materials: '',
  successCriteria: '',
  plannedMinutes: null,
  difficulty: null,
  evidenceCount: 0,
};

it('explains a refused exercise start above the session that is running elsewhere', async () => {
  let sessions: object[] = [];
  vi.stubGlobal(
    'fetch',
    vi.fn<typeof fetch>().mockImplementation(async (_, init) => {
      if (init?.method !== 'POST') return Response.json(sessions);
      sessions = [running];
      return Response.json({ error: 'conflict' }, { status: 409 });
    }),
  );
  render(
    <SessionPanel
      account={{ userId: 'u1', username: 'alice', csrfToken: 'csrf-123' }}
      competencies={[]}
    >
      {({ start, error }) => (
        <>
          <Alert error={error} at="start-e1" />
          <button disabled={!start} onClick={() => start?.('e1')}>
            Start Kata
          </button>
        </>
      )}
    </SessionPanel>,
  );
  const start = screen.getByRole('button', { name: 'Start Kata' });
  await waitFor(() => expect(start).toBeEnabled());
  start.focus();
  fireEvent.click(start);

  const card = within(screen.getByRole('region', { name: 'Practice session' }));
  expect(await card.findByRole('timer')).toBeVisible();
  // The only alert on the page, next to the heading that gets the focus.
  expect(screen.getByRole('alert')).toBe(card.getByRole('alert'));
  expect(card.getByRole('alert')).toHaveTextContent(
    'A session is already running.',
  );
  await waitFor(() =>
    expect(
      card.getByRole('heading', { name: 'Practice session' }),
    ).toHaveFocus(),
  );

  // It goes away with the next action, like every other alert.
  fireEvent.click(card.getByRole('button', { name: 'Finish' }));
  expect(screen.queryByRole('alert')).toBeNull();
});

it('says to copy the reflection before the reload that signs in again', async () => {
  vi.stubGlobal(
    'fetch',
    vi
      .fn<typeof fetch>()
      .mockImplementation(async (_, init) =>
        init?.method === 'POST'
          ? Response.json({ error: 'unauthenticated' }, { status: 401 })
          : Response.json([running]),
      ),
  );
  render(
    <SessionPanel
      account={{ userId: 'u1', username: 'alice', csrfToken: 'csrf-123' }}
      competencies={[]}
    >
      {() => null}
    </SessionPanel>,
  );
  fireEvent.click(await screen.findByRole('button', { name: 'Finish' }));
  const reflection = screen.getByRole('textbox', { name: /Reflection/ });
  fireEvent.change(reflection, { target: { value: 'Long thoughts' } });
  fireEvent.click(screen.getByRole('button', { name: 'Save session' }));

  expect(await screen.findByRole('alert')).toHaveTextContent(
    'Copy your reflection before you reload.',
  );
  expect(reflection).toHaveValue('Long thoughts');
});
