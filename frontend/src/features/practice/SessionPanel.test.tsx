import {
  act,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { Competency } from '../../shared/api/curriculum';
import { SessionPanel } from './SessionPanel';

// CH-40 requirements 1, 3, 7 to 11 and 15 to 20.

const account = { userId: 'u1', username: 'alice', csrfToken: 'csrf-123' };

type Wire = {
  id: string;
  status: string;
  mode: string;
  startedAt: number;
  endedAt: number | null;
  elapsedSeconds: number;
  durationMinutes: number | null;
  outcome: string | null;
  reflection: string;
  competencyIds: string[];
  exerciseId: string | null;
  title: string | null;
  instructions: string;
  materials: string;
  successCriteria: string;
  plannedMinutes: number | null;
  difficulty: string | null;
  evidenceCount: number;
};

const free = (id: string, extra: Partial<Wire> = {}): Wire => ({
  id,
  status: 'STARTED',
  mode: 'PRACTICE',
  startedAt: 1_800_000_000,
  endedAt: null,
  elapsedSeconds: 0,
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
  ...extra,
});
const kata = (id: string, extra: Partial<Wire> = {}): Wire =>
  free(id, {
    exerciseId: 'e1',
    title: 'Kata',
    instructions: 'Write the test first',
    materials: 'A laptop',
    successCriteria: 'All green',
    plannedMinutes: 25,
    difficulty: 'MEDIUM',
    ...extra,
  });
const ended = {
  status: 'COMPLETED',
  endedAt: 1_800_001_500,
  elapsedSeconds: 1500,
  durationMinutes: 25,
} satisfies Partial<Wire>;

const competency = (
  id: string,
  name: string,
  status: Competency['status'] = 'ACTIVE',
): Competency => ({
  id,
  name,
  description: '',
  type: 'KNOWLEDGE',
  status,
  revision: 1,
});
const competencies = [
  competency('c1', 'Testing'),
  competency('c2', 'Lifetimes', 'PAUSED'),
  competency('c3', 'Retired', 'ARCHIVED'),
];

type Body = Record<string, unknown>;
type Sent = { url: string; csrf: string | null; body: Body | null };

/** A small in-memory server. `fail` answers the next writes with that status (0: offline). */
function server(sessions: Wire[] = []) {
  const state = {
    sessions,
    writes: [] as Sent[],
    reads: 0,
    fail: null as number | null,
  };
  const mock = vi.fn<typeof fetch>().mockImplementation(async (input, init) => {
    const url = String(input).split('?')[0] ?? '';
    if ((init?.method ?? 'GET') === 'GET') {
      if (url !== '/api/v1/sessions')
        throw new Error(`unexpected request: ${url}`);
      state.reads += 1;
      return Response.json(state.sessions);
    }
    const headers = new Headers(init?.headers);
    // As the real server does.
    if (init?.body && headers.get('Content-Type') !== 'application/json')
      return Response.json({ error: 'unsupported' }, { status: 415 });
    const body: Body | null = init?.body ? JSON.parse(String(init.body)) : null;
    state.writes.push({ url, csrf: headers.get('X-CSRF-Token'), body });
    if (state.fail === 0) throw new TypeError('offline');
    if (state.fail !== null)
      return Response.json({ error: 'refused' }, { status: state.fail });
    if (url === '/api/v1/sessions') {
      const id = `new-${state.writes.length}`;
      const started = body?.['exerciseId'] ? kata(id) : free(id, { ...body });
      state.sessions = [started, ...state.sessions];
      return Response.json({ id }, { status: 201 });
    }
    const [, id, action] =
      /^\/api\/v1\/sessions\/([^/]+)\/(complete|abandon)$/.exec(url) ?? [];
    if (!id) throw new Error(`unexpected request: ${url}`);
    const result =
      action === 'complete'
        ? { ...ended, ...body }
        : { status: 'ABANDONED', endedAt: ended.endedAt };
    state.sessions = state.sessions.map((item) =>
      item.id === id ? { ...item, ...result } : item,
    );
    return new Response(null, { status: 204 });
  });
  vi.stubGlobal('fetch', mock);
  return state;
}

/** The panel with a stand-in for the exercises below it. */
const panel = () => (
  <SessionPanel account={account} competencies={competencies}>
    {(session) => (
      <div data-testid="exercises">
        <button
          type="button"
          disabled={!session.start}
          onClick={() => session.start?.('e1')}
        >
          Probe
        </button>
        <output>{session.error && JSON.stringify(session.error)}</output>
      </div>
    )}
  </SessionPanel>
);

async function loaded(sessions: Wire[] = []) {
  const state = server(sessions);
  render(panel());
  await waitFor(() =>
    expect(screen.queryByText('Loading your sessions…')).toBeNull(),
  );
  return state;
}

const button = (name: string) => screen.getByRole('button', { name });
const queryButton = (name: string) => screen.queryByRole('button', { name });
const heading = () =>
  screen.getByRole('heading', { level: 2, name: 'Practice session' });
const duration = () => screen.getByLabelText('Duration (minutes)');
const result = () => screen.getByLabelText('Result');
const reflection = () => screen.getByLabelText('Reflection');
const enter = (field: HTMLElement, value: string) =>
  fireEvent.change(field, { target: { value } });

/** Picks an option by its visible text. */
function choose(select: HTMLElement, name: string) {
  const option = within(select).getByRole<HTMLOptionElement>('option', {
    name,
  });
  enter(select, option.value);
}

/** As with a mouse or the keyboard: the button has the focus when it is used. */
function press(name: string) {
  button(name).focus();
  fireEvent.click(button(name));
}

function summaryOf(element: HTMLElement): HTMLElement {
  const found = element.closest('summary');
  if (!found) throw new Error(`no summary around ${element.outerHTML}`);
  return found;
}

function openHistory(count: number) {
  fireEvent.click(summaryOf(screen.getByText(`History (${count})`)));
  return screen.getAllByRole('listitem');
}

afterEach(() => {
  vi.useRealTimers();
});

// Requirement 20
describe('loading, empty and error states', () => {
  it('announces loading without a status role and keeps the exercises', () => {
    vi.stubGlobal(
      'fetch',
      vi.fn<typeof fetch>().mockReturnValue(new Promise(() => {})),
    );
    render(panel());
    expect(
      screen.getByRole('region', { name: 'Practice session' }),
    ).toBeVisible();
    expect(screen.getByText('Loading your sessions…')).toBeVisible();
    expect(screen.queryByRole('status', { name: /session/i })).toBeNull();
    expect(button('Probe')).toBeDisabled();
  });

  it.each<[string, () => Response]>([
    ['a server error', () => Response.json({}, { status: 500 })],
    [
      'an unknown status',
      () => Response.json([{ ...free('s1'), status: 'NOPE' }]),
    ],
    [
      'an unknown result',
      () => Response.json([{ ...kata('s1', ended), outcome: 'NOPE' }]),
    ],
    [
      'an elapsed time that is no number',
      () => Response.json([{ ...free('s1'), elapsedSeconds: '5' }]),
    ],
    ['a body that is no list', () => Response.json({ id: 'x' })],
    [
      'a network failure',
      () => {
        throw new TypeError('offline');
      },
    ],
  ])('offers a retry after %s', async (_label, respond) => {
    vi.stubGlobal(
      'fetch',
      vi.fn<typeof fetch>().mockImplementation(async () => respond()),
    );
    render(panel());
    expect(await screen.findByRole('alert')).toHaveTextContent(
      'Could not load your sessions.',
    );
    // The exercises stay, but nothing can be started.
    expect(button('Probe')).toBeDisabled();
    server();
    press('Retry loading sessions');
    expect(
      await screen.findByRole('button', { name: 'Start free practice' }),
    ).toBeVisible();
    expect(screen.queryByRole('alert')).toBeNull();
    await waitFor(() => expect(button('Probe')).toBeEnabled());
  });

  it('says when there are no sessions yet', async () => {
    await loaded();
    expect(screen.getByText('No sessions yet.')).toBeInTheDocument();
    expect(button('Start free practice')).toBeEnabled();
    expect(queryButton('Finish')).toBeNull();
    expect(screen.queryByRole('timer')).toBeNull();
  });
});

// Requirements 1, 3 and 15
describe('starting', () => {
  it('starts free practice with the defaults', async () => {
    const state = await loaded();
    expect(screen.getByLabelText('Mode')).toHaveDisplayValue('Practice');
    press('Start free practice');
    expect(await screen.findByRole('button', { name: 'Finish' })).toBeVisible();
    expect(
      screen.getByRole('heading', { level: 3, name: 'Free practice' }),
    ).toBeVisible();
    expect(screen.getByRole('timer')).toBeVisible();
    expect(queryButton('Start free practice')).toBeNull();
    expect(
      screen.getByText(
        'Finish or abandon this session before you start another.',
      ),
    ).toBeVisible();
    await waitFor(() => expect(heading()).toHaveFocus());

    expect(state.writes).toHaveLength(1);
    const [sent] = state.writes;
    expect(sent?.url).toBe('/api/v1/sessions');
    expect(sent?.csrf).toBe('csrf-123');
    expect(sent?.body?.['mode']).toBe('PRACTICE');
    expect(sent?.body?.['competencyIds'] ?? []).toEqual([]);
    expect(sent?.body).not.toHaveProperty('exerciseId');
  });

  it('sends the chosen mode and competencies', async () => {
    const state = await loaded();
    choose(screen.getByLabelText('Mode'), 'Learn');
    // An archived competency is not offered.
    expect(screen.queryByRole('checkbox', { name: /Retired/ })).toBeNull();
    fireEvent.click(screen.getByRole('checkbox', { name: 'Testing' }));
    fireEvent.click(
      screen.getByRole('checkbox', { name: 'Lifetimes (paused)' }),
    );
    press('Start free practice');
    expect(await screen.findByRole('button', { name: 'Finish' })).toBeVisible();
    expect(state.writes[0]?.body).toEqual({
      mode: 'LEARN',
      competencyIds: ['c1', 'c2'],
    });
    expect(screen.getByText('Testing, Lifetimes (paused)')).toBeVisible();
  });

  it('sends only the exercise and offers no second start', async () => {
    const state = await loaded();
    fireEvent.click(button('Probe'));
    expect(
      await screen.findByRole('heading', { level: 3, name: 'Kata' }),
    ).toBeVisible();
    expect(state.writes).toEqual([
      {
        url: '/api/v1/sessions',
        csrf: 'csrf-123',
        body: { exerciseId: 'e1' },
      },
    ]);
    await waitFor(() => expect(button('Finish')).toBeEnabled());
    expect(button('Probe')).toBeDisabled();
  });

  it.each<[number, string]>([
    [0, 'Could not reach the server.'],
    [401, 'You are signed out. Reload the page to sign in.'],
    [
      404,
      'This exercise or a competency is no longer available. Reload the page.',
    ],
    [409, 'A session is already running.'],
    [500, 'Something went wrong. Try again.'],
  ])('explains a start that fails with %i', async (status, message) => {
    const state = await loaded();
    state.fail = status;
    choose(screen.getByLabelText('Mode'), 'Review');
    fireEvent.click(screen.getByRole('checkbox', { name: 'Testing' }));
    press('Start free practice');
    expect(await screen.findByRole('alert')).toHaveTextContent(message);
    await waitFor(() => expect(button('Start free practice')).toBeEnabled());
    expect(screen.getByLabelText('Mode')).toHaveDisplayValue('Review');
    expect(screen.getByRole('checkbox', { name: 'Testing' })).toBeChecked();

    // A failed start of an exercise is shown there, not here.
    await waitFor(() => expect(button('Probe')).toBeEnabled());
    fireEvent.click(button('Probe'));
    await waitFor(() =>
      expect(screen.getByTestId('exercises')).toHaveTextContent(
        JSON.stringify({ at: 'start-e1', message }),
      ),
    );
    expect(screen.queryByRole('alert')).toBeNull();
  });
});

// Requirement 16
describe('the running session', () => {
  it('is resumed with its exercise text', async () => {
    await loaded([
      kata('s1', { mode: 'APPLY', competencyIds: ['c1', 'c3', 'c9'] }),
    ]);
    expect(
      screen.getByRole('heading', { level: 3, name: 'Kata' }),
    ).toBeVisible();
    expect(screen.getByText(/^Apply · started \S/)).toBeVisible();
    for (const text of [
      'Instructions',
      'Write the test first',
      'Materials',
      'A laptop',
      'Success criteria',
      'All green',
      'Competencies',
      'Testing, Retired (archived), 1 not loaded, reload the page',
    ])
      expect(screen.getByText(text)).toBeVisible();
    expect(button('Finish')).toBeEnabled();
    expect(button('Abandon')).toBeEnabled();
    expect(button('Probe')).toBeDisabled();
  });

  it('counts from the elapsed time the server sent, without requests', async () => {
    vi.useFakeTimers();
    // The start time would give another value: the device clock may be wrong.
    const state = server([free('s1', { startedAt: 1, elapsedSeconds: 59 })]);
    render(panel());
    await act(() => vi.advanceTimersByTimeAsync(0));
    const timer = screen.getByRole('timer');
    expect(timer).toHaveTextContent(/^0:59$/);
    await act(() => vi.advanceTimersByTimeAsync(1000));
    expect(timer).toHaveTextContent(/^1:00$/);
    await act(() => vi.advanceTimersByTimeAsync(185_000));
    expect(timer).toHaveTextContent(/^4:05$/);
    await act(() => vi.advanceTimersByTimeAsync(3_600_000));
    expect(timer).toHaveTextContent(/^1:04:05$/);
    expect(state.reads).toBe(1);
    expect(state.writes).toEqual([]);
  });
});

// Requirements 7, 8, 9, 17 and 18
describe('finishing', () => {
  it('needs only the duration, which the timer fills in', async () => {
    const state = await loaded([kata('s1', { elapsedSeconds: 1500 })]);
    press('Finish');
    expect(screen.getByRole('form', { name: 'Finish session' })).toBeVisible();
    await waitFor(() => expect(duration()).toHaveFocus());
    expect(duration()).toHaveValue(25);
    expect(duration()).toBeRequired();
    expect(duration()).toHaveAttribute('min', '1');
    expect(duration()).toHaveAttribute('max', '1440');
    expect(result()).toHaveDisplayValue('Not set');
    expect(
      within(result())
        .getAllByRole('option')
        .map((option) => option.textContent),
    ).toEqual(['Not set', 'Struggled', 'Mostly worked', 'Confident']);
    expect(reflection()).toHaveValue('');
    // It cannot discard typed text.
    expect(queryButton('Abandon')).toBeNull();

    press('Save session');
    expect(await screen.findByText('Session saved.')).toBeVisible();
    expect(state.writes).toHaveLength(1);
    const [sent] = state.writes;
    expect(sent?.url).toBe('/api/v1/sessions/s1/complete');
    expect(sent?.csrf).toBe('csrf-123');
    expect(sent?.body).toMatchObject({ durationMinutes: 25, outcome: null });
    expect(sent?.body?.['reflection'] ?? '').toBe('');
    await waitFor(() => expect(heading()).toHaveFocus());
    expect(screen.getByText('History (1)')).toBeVisible();
    expect(button('Start free practice')).toBeEnabled();
    expect(button('Probe')).toBeEnabled();
  });

  it('sends what the user typed', async () => {
    const state = await loaded([kata('s1', { elapsedSeconds: 1500 })]);
    press('Finish');
    enter(duration(), '40');
    choose(result(), 'Mostly worked');
    enter(reflection(), 'Lifetimes are hard');
    press('Save session');
    expect(await screen.findByText('Session saved.')).toBeVisible();
    expect(state.writes[0]?.body).toEqual({
      durationMinutes: 40,
      outcome: 'MOSTLY_WORKED',
      reflection: 'Lifetimes are hard',
    });
  });

  const tooLong =
    'This session ran for more than a day. Enter the minutes you practised.';
  it.each<[number, number | null]>([
    [5, 1],
    [80, 1],
    [100, 2],
    [86_400, 1440],
    [90_000, null],
  ])('after %i seconds fills in %s', async (elapsedSeconds, want) => {
    await loaded([free('s1', { elapsedSeconds })]);
    press('Finish');
    expect(duration()).toHaveValue(want);
    if (want === null) expect(screen.getByText(tooLong)).toBeVisible();
    else expect(screen.queryByText(tooLong)).toBeNull();
  });

  it.each<[number, string]>([
    [0, 'Could not reach the server.'],
    [400, 'Check the duration and the text length.'],
    [401, 'You are signed out. Reload the page to sign in.'],
    [404, 'This session no longer exists.'],
    [
      409,
      'This session already ended elsewhere. Copy your reflection before you go back.',
    ],
    [500, 'Something went wrong. Try again.'],
  ])(
    'keeps the typed input when saving fails with %i',
    async (status, message) => {
      const state = await loaded([kata('s1', { elapsedSeconds: 1500 })]);
      press('Finish');
      enter(duration(), '40');
      choose(result(), 'Confident');
      enter(reflection(), 'Long thoughts');
      state.fail = status;
      // What the reload after the failure finds.
      if (status === 404) state.sessions = [];
      if (status === 409) state.sessions = [kata('s1', ended)];
      press('Save session');
      expect(await screen.findByRole('alert')).toHaveTextContent(message);
      await waitFor(() => expect(button('Save session')).toBeEnabled());
      expect(duration()).toHaveValue(40);
      expect(result()).toHaveDisplayValue('Confident');
      expect(reflection()).toHaveValue('Long thoughts');
      expect(screen.queryByText('Session saved.')).toBeNull();

      state.fail = null;
      press('Save session');
      await waitFor(() => expect(state.writes).toHaveLength(2));
      expect(state.writes[1]).toEqual(state.writes[0]);
    },
  );

  it('goes back to the running session without writing', async () => {
    const state = await loaded([kata('s1')]);
    press('Finish');
    press('Back');
    await waitFor(() => expect(button('Finish')).toHaveFocus());
    expect(button('Abandon')).toBeVisible();
    expect(queryButton('Save session')).toBeNull();
    expect(state.writes).toEqual([]);
  });

  it('goes back to the start when the session ended elsewhere', async () => {
    const state = await loaded([kata('s1')]);
    press('Finish');
    state.fail = 409;
    state.sessions = [kata('s1', ended)];
    press('Save session');
    await screen.findByRole('alert');
    await waitFor(() => expect(button('Back')).toBeEnabled());
    press('Back');
    expect(button('Start free practice')).toBeVisible();
    expect(screen.queryByRole('alert')).toBeNull();
    await waitFor(() => expect(heading()).toHaveFocus());
  });
});

// Requirement 11
describe('abandoning', () => {
  it('ends the session and allows another start', async () => {
    const state = await loaded([kata('s1')]);
    press('Abandon');
    const message = await screen.findByText('Session abandoned.');
    expect(message).toBeVisible();
    expect(message.closest('[aria-live="polite"]')).not.toBeNull();
    expect(state.writes).toEqual([
      { url: '/api/v1/sessions/s1/abandon', csrf: 'csrf-123', body: null },
    ]);
    await waitFor(() => expect(heading()).toHaveFocus());
    expect(screen.getByText('History (1)')).toBeVisible();

    press('Start free practice');
    expect(await screen.findByRole('button', { name: 'Finish' })).toBeVisible();
    expect(screen.queryByText('Session abandoned.')).toBeNull();
  });

  it('explains a failure and keeps the session', async () => {
    const state = await loaded([kata('s1')]);
    state.fail = 500;
    press('Abandon');
    expect(await screen.findByRole('alert')).toHaveTextContent(
      'Something went wrong. Try again.',
    );
    await waitFor(() => expect(button('Abandon')).toBeEnabled());
  });

  it('tells when the session already ended elsewhere', async () => {
    const state = await loaded([kata('s1')]);
    state.fail = 409;
    state.sessions = [kata('s1', ended)];
    press('Abandon');
    await waitFor(() => expect(button('Start free practice')).toBeEnabled());
    // Still told, although the running session is gone.
    expect(screen.getByRole('alert')).toHaveTextContent(
      'This session already ended elsewhere.',
    );
  });
});

// Requirement 19
describe('history', () => {
  it('lists ended sessions with their result, in the given order', async () => {
    await loaded([
      kata('s4', { title: 'Running one' }),
      kata('s3', { ...ended, outcome: 'MOSTLY_WORKED', title: 'Third' }),
      free('s2', { ...ended, mode: 'LEARN', durationMinutes: 5 }),
      kata('s1', { status: 'ABANDONED', endedAt: 1_800_000_060 }),
    ]);
    // Closed at first.
    expect(screen.getByText('Third')).not.toBeVisible();
    const items = openHistory(3);
    expect(items).toHaveLength(3);
    const want = [
      ['Third', /\d.* · Practice · 25 min · Mostly worked$/],
      ['Free practice', /\d.* · Learn · 5 min$/],
      ['Kata', /\d.* · Practice · Abandoned$/],
    ] as const;
    for (const [index, [title, detail]] of want.entries()) {
      const entry = within(items[index] ?? document.body);
      const name = entry.getByRole('heading', { level: 3, name: title });
      expect(name).toBeVisible();
      expect(summaryOf(name)).toHaveTextContent(detail);
    }
  });

  it('opens an entry with the reflection and the exercise as it was', async () => {
    await loaded([
      kata('s1', {
        ...ended,
        outcome: 'CONFIDENT',
        reflection: 'Went well',
        competencyIds: ['c1'],
      }),
    ]);
    const [item] = openHistory(1);
    if (!item) throw new Error('no history entry');
    const entry = within(item);
    const texts = [
      'Reflection',
      'Went well',
      'Instructions',
      'Write the test first',
      'Materials',
      'A laptop',
      'Success criteria',
      'All green',
      'Competencies',
      'Testing',
    ];
    for (const text of texts) expect(entry.getByText(text)).not.toBeVisible();
    fireEvent.click(summaryOf(entry.getByRole('heading', { name: 'Kata' })));
    for (const text of texts) expect(entry.getByText(text)).toBeVisible();
  });

  it('leaves out what an entry does not have', async () => {
    await loaded([free('s1', ended)]);
    const [item] = openHistory(1);
    if (!item) throw new Error('no history entry');
    const entry = within(item);
    fireEvent.click(
      summaryOf(entry.getByRole('heading', { name: 'Free practice' })),
    );
    expect(entry.getByText('No linked competencies.')).toBeVisible();
    for (const text of [
      'Reflection',
      'Instructions',
      'Materials',
      'Success criteria',
    ])
      expect(entry.queryByText(text)).toBeNull();
  });
});
