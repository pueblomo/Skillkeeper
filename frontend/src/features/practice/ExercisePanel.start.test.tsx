import {
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from '@testing-library/react';
import { type ComponentProps } from 'react';
import { expect, it, vi } from 'vitest';
import { ExercisePanel } from './ExercisePanel';

// CH-40 requirements 1, 3 and 20: the Start button of an exercise.

const account = { userId: 'u1', username: 'alice', csrfToken: 'csrf-123' };

const exercise = (id: string, title: string, status: string) => ({
  id,
  title,
  instructions: '',
  mode: 'PRACTICE',
  durationMinutes: 25,
  difficulty: 'MEDIUM',
  materials: '',
  successCriteria: '',
  status,
  revision: 1,
  competencyIds: [],
});

type Session = ComponentProps<typeof ExercisePanel>['session'];

/** Reads answer at once, writes never do. */
async function loaded(session?: Session) {
  vi.stubGlobal(
    'fetch',
    vi
      .fn<typeof fetch>()
      .mockImplementation(async (_input, init) =>
        init?.method === 'POST'
          ? new Promise<Response>(() => {})
          : Response.json([
              exercise('e1', 'Kata', 'ACTIVE'),
              exercise('e2', 'Reading', 'ACTIVE'),
              exercise('e3', 'Old', 'ARCHIVED'),
            ]),
      ),
  );
  render(
    <ExercisePanel
      account={account}
      competencies={[]}
      {...(session && { session })}
    />,
  );
  await screen.findByRole('button', { name: 'Edit Kata' });
}

const starts = () => screen.queryAllByRole('button', { name: /^Start / });
const item = (title: string) => {
  const found = screen
    .getByRole('button', { name: `Edit ${title}` })
    .closest('li');
  if (!found) throw new Error(`no list item for ${title}`);
  return found;
};

it('starts the exercise whose button is pressed', async () => {
  const start = vi.fn<(id: string) => void>();
  await loaded({ start, error: null });
  expect(starts()).toHaveLength(2);
  const reading = within(item('Reading')).getByRole('button', {
    name: 'Start Reading',
  });
  // Usable without opening the details.
  expect(reading).toBeVisible();
  expect(reading.closest('details')).toBeNull();
  fireEvent.click(reading);
  expect(start.mock.calls).toEqual([['e2']]);
});

it('offers no start for an archived exercise', async () => {
  await loaded({ start: vi.fn<(id: string) => void>(), error: null });
  expect(starts()).toHaveLength(2);
  fireEvent.change(
    within(
      screen.getByRole('group', { name: 'Filter exercises' }),
    ).getByLabelText('Status'),
    { target: { value: 'ARCHIVED' } },
  );
  expect(screen.getByRole('button', { name: 'Edit Old' })).toBeVisible();
  expect(starts()).toEqual([]);
});

it('disables every start while none is possible', async () => {
  await loaded({ error: null });
  expect(starts()).toHaveLength(2);
  for (const button of starts()) expect(button).toBeDisabled();
});

it('disables every start while an exercise is being saved', async () => {
  await loaded({ start: vi.fn<(id: string) => void>(), error: null });
  expect(starts()).toHaveLength(2);
  for (const button of starts()) expect(button).toBeEnabled();
  const add = screen.getByRole('button', { name: 'Add exercise' });
  const form = add.closest('form');
  if (!form) throw new Error('no exercise form');
  fireEvent.submit(form);
  await waitFor(() => expect(add).toBeDisabled());
  for (const button of starts()) expect(button).toBeDisabled();
});

it('shows a failed start at its exercise', async () => {
  await loaded({
    start: vi.fn<(id: string) => void>(),
    error: { at: 'start-e2', message: 'A session is already running.' },
  });
  expect(screen.getAllByRole('alert')).toHaveLength(1);
  expect(within(item('Reading')).getByRole('alert')).toHaveTextContent(
    'A session is already running.',
  );
});
