import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { SessionPanel } from './SessionPanel';

// CH-40 requirements 3, 18 and 20: what stays visible and focused once a control is gone.

const account = { userId: 'u1', username: 'alice', csrfToken: 'csrf-123' };

const session = (status: string) => ({
  id: 's1',
  status,
  mode: 'PRACTICE',
  startedAt: 1_800_000_000,
  endedAt: status === 'STARTED' ? null : 1_800_000_060,
  elapsedSeconds: 60,
  durationMinutes: status === 'COMPLETED' ? 1 : null,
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
});

/** Lists `before`, and `after` once a write was answered with `status`. */
async function loaded(before: object[], after: object[], status: number) {
  let sessions = before;
  vi.stubGlobal(
    'fetch',
    vi.fn<typeof fetch>().mockImplementation(async (_input, init) => {
      if (init?.method !== 'POST') return Response.json(sessions);
      sessions = after;
      return Response.json({}, { status });
    }),
  );
  render(
    <SessionPanel account={account} competencies={[]}>
      {({ start }) => (
        <button type="button" disabled={!start} onClick={() => start?.('e1')}>
          Start Kata
        </button>
      )}
    </SessionPanel>,
  );
  await screen.findByRole('button', {
    name: before.length ? 'Finish' : 'Start free practice',
  });
}

function press(name: string) {
  const button = screen.getByRole('button', { name });
  button.focus();
  fireEvent.click(button);
}

const heading = () => screen.getByRole('heading', { name: 'Practice session' });

it('moves focus to the session when an exercise was started', async () => {
  await loaded([], [session('STARTED')], 201);
  press('Start Kata');
  await waitFor(() => expect(heading()).toHaveFocus());
  expect(screen.getByRole('button', { name: 'Start Kata' })).toBeDisabled();
});

it('shows a session started elsewhere and says why the start failed', async () => {
  await loaded([], [session('STARTED')], 409);
  press('Start free practice');
  await waitFor(() => expect(heading()).toHaveFocus());
  expect(screen.getByRole('timer')).toBeVisible();
  expect(screen.getAllByRole('alert')).toHaveLength(1);
  expect(screen.getByRole('alert')).toHaveTextContent(
    'A session is already running.',
  );
});

it('shows neither an empty history nor its text while the first one runs', async () => {
  await loaded([session('STARTED')], [], 500);
  expect(screen.getByRole('timer')).toBeVisible();
  expect(screen.queryByText('No sessions yet.')).toBeNull();
  expect(screen.queryByText(/^History/)).toBeNull();
});

it('allows no start while the finish form still holds typed text', async () => {
  await loaded([session('STARTED')], [session('COMPLETED')], 409);
  press('Finish');
  press('Save session');
  await waitFor(() =>
    expect(screen.getByRole('button', { name: 'Back' })).toBeEnabled(),
  );
  expect(screen.getByRole('button', { name: 'Start Kata' })).toBeDisabled();
  press('Back');
  expect(screen.getByRole('button', { name: 'Start Kata' })).toBeEnabled();
});
