import {
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import type { Competency } from '../../shared/api/curriculum';
import { ExercisePanel } from './ExercisePanel';

// Requirements 14 to 19 (and 13: writes send the CSRF token).

const account = { userId: 'u1', username: 'alice', csrfToken: 'csrf-123' };

type Exercise = {
  id: string;
  title: string;
  instructions: string;
  mode: string;
  durationMinutes: number;
  difficulty: string;
  materials: string;
  successCriteria: string;
  status: string;
  revision: number;
  createdAt: number;
  updatedAt: number;
  competencyIds: string[];
};

const exercise = (
  id: string,
  title: string,
  extra: Partial<Exercise> = {},
): Exercise => ({
  id,
  title,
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
  ...extra,
});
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
const testing = competency('c1', 'Testing');
const lifetimes = competency('c2', 'Lifetimes', 'PAUSED');
const retired = competency('c3', 'Retired', 'ARCHIVED');
const all = [testing, lifetimes, retired];

type Sent = {
  key: string;
  csrf: string | null;
  body: Record<string, unknown>;
};

/** A small in-memory server. `fail` answers the next writes with that status (0: offline). */
function server(exercises: Exercise[] = []) {
  const state = {
    exercises,
    writes: [] as Sent[],
    reads: 0,
    fail: null as number | null,
    failReads: false,
  };
  const mock = vi.fn<typeof fetch>().mockImplementation(async (input, init) => {
    const url = String(input);
    const method = init?.method ?? 'GET';
    if (method === 'GET') {
      if (url !== '/api/v1/exercises?status=ALL')
        throw new Error(`unexpected request: ${url}`);
      state.reads += 1;
      return state.failReads
        ? Response.json({}, { status: 500 })
        : Response.json(state.exercises);
    }
    const headers = new Headers(init?.headers);
    // As the real server does.
    if (headers.get('Content-Type') !== 'application/json')
      return Response.json({ error: 'unsupported' }, { status: 415 });
    const body: Record<string, unknown> = JSON.parse(String(init?.body));
    // The order of the links means nothing.
    if (Array.isArray(body.competencyIds)) body.competencyIds.sort();
    state.writes.push({
      key: `${method} ${url}`,
      csrf: headers.get('X-CSRF-Token'),
      body,
    });
    if (state.fail === 0) throw new TypeError('offline');
    if (state.fail !== null)
      return Response.json({ error: 'refused' }, { status: state.fail });
    if (method === 'POST') {
      const id = `new-${state.writes.length}`;
      state.exercises = [...state.exercises, { ...exercise(id, ''), ...body }];
      return Response.json({ id }, { status: 201 });
    }
    state.exercises = state.exercises.map((item) =>
      url.endsWith(`/${item.id}`)
        ? { ...item, ...body, revision: item.revision + 1 }
        : item,
    );
    return new Response(null, { status: 204 });
  });
  vi.stubGlobal('fetch', mock);
  return state;
}

const button = (name: string) => screen.getByRole('button', { name });
const queryButton = (name: string) => screen.queryByRole('button', { name });

function closest(element: HTMLElement, selector: string): HTMLElement {
  const found = element.closest<HTMLElement>(selector);
  if (!found) throw new Error(`no ${selector} around ${element.outerHTML}`);
  return found;
}

/** The form that owns a submit button; labels repeat across forms and filters. */
const form = (submit: string) => within(closest(button(submit), 'form'));
const field = (submit: string, label: string) =>
  form(submit).getByLabelText(label);
const type = (submit: string, label: string, value: string) =>
  fireEvent.change(field(submit, label), { target: { value } });
const box = (submit: string, name: RegExp) =>
  form(submit).getByRole('checkbox', { name });

/** Picks an option by its visible text. */
function choose(select: HTMLElement, text: RegExp) {
  const option = within(select).getByRole('option', { name: text });
  fireEvent.change(select, {
    target: { value: option.getAttribute('value') ?? option.textContent },
  });
}

const filter = (label: string) =>
  within(
    screen.getByRole('group', { name: 'Filter exercises' }),
  ).getByLabelText(label);
const timeFilter = 'Time available (minutes)';
const setTime = (value: string) =>
  fireEvent.change(filter(timeFilter), { target: { value } });

const item = (title: string) => closest(button(`Edit ${title}`), 'li');
const titles = () =>
  screen
    .queryAllByRole('button', { name: /^Edit / })
    .map((edit) => edit.getAttribute('aria-label') ?? edit.textContent)
    .map((name) => name.replace('Edit ', ''))
    .sort();

async function loaded(
  exercises: Exercise[] = [],
  competencies: Competency[] = all,
) {
  const state = server(exercises);
  const view = render(
    <ExercisePanel account={account} competencies={competencies} />,
  );
  await screen.findByRole('button', { name: 'Add exercise' });
  return Object.assign(state, {
    offer: (next: Competency[]) =>
      view.rerender(<ExercisePanel account={account} competencies={next} />),
  });
}

// Requirement 16
describe('loading, empty and error states', () => {
  it('announces loading without a status role', () => {
    vi.stubGlobal(
      'fetch',
      vi.fn<typeof fetch>().mockReturnValue(new Promise(() => {})),
    );
    render(<ExercisePanel account={account} competencies={[]} />);
    expect(screen.getByText('Loading your exercises…')).toBeVisible();
    expect(screen.queryByRole('status')).toBeNull();
  });

  it.each<[string, () => Response]>([
    ['a server error', () => Response.json({}, { status: 500 })],
    [
      'an unexpected body',
      () => Response.json([{ ...exercise('e1', 'Kata'), mode: 'NOPE' }]),
    ],
    [
      'a duration that is no number',
      () => Response.json([{ ...exercise('e1', 'Kata'), durationMinutes: '' }]),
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
    render(<ExercisePanel account={account} competencies={[]} />);
    expect(await screen.findByRole('alert')).toHaveTextContent(
      'Could not load your exercises.',
    );
    server([exercise('e1', 'Kata')]);
    fireEvent.click(button('Retry loading exercises'));
    expect(
      await screen.findByRole('button', { name: 'Edit Kata' }),
    ).toBeVisible();
    expect(screen.queryByRole('alert')).toBeNull();
  });

  it('tells an empty library from filters without a match', async () => {
    const state = await loaded();
    const empty = 'No exercises yet. Add your first one below.';
    expect(
      screen.getByRole('heading', { level: 2, name: 'Exercises' }),
    ).toBeVisible();
    expect(screen.getByText(empty)).toBeVisible();

    type('Add exercise', 'Title', 'Kata');
    type('Add exercise', 'Duration (minutes)', '25');
    fireEvent.click(button('Add exercise'));
    await waitFor(() => expect(titles()).toEqual(['Kata']));
    expect(screen.queryByText(empty)).toBeNull();
    setTime('10');
    expect(
      screen.getByText('No active exercises match these filters.'),
    ).toBeVisible();
    choose(filter('Status'), /^archived$/i);
    expect(
      screen.getByText('No archived exercises match these filters.'),
    ).toBeVisible();
    expect(state.writes).toHaveLength(1);
  });

  it('keeps the list when a later reload fails', async () => {
    const state = await loaded([exercise('e1', 'Kata')]);
    state.failReads = true;
    type('Add exercise', 'Title', 'Other');
    type('Add exercise', 'Duration (minutes)', '5');
    fireEvent.click(button('Add exercise'));
    expect(await screen.findByRole('alert')).toHaveTextContent(
      'Could not load your exercises.',
    );
    expect(titles()).toEqual(['Kata']);
    state.failReads = false;
    await waitFor(() =>
      expect(button('Retry loading exercises')).toBeEnabled(),
    );
    fireEvent.click(button('Retry loading exercises'));
    await waitFor(() => expect(titles()).toEqual(['Kata', 'Other']));
  });
});

// Requirement 14
describe('detail', () => {
  it('opens to show every filled part and the linked competencies', async () => {
    await loaded([
      exercise('e1', 'Kata', {
        instructions: 'Write the test first',
        materials: 'A laptop',
        successCriteria: 'All green',
        mode: 'APPLY',
        durationMinutes: 40,
        difficulty: 'HARD',
        competencyIds: ['c1', 'c2'],
      }),
    ]);
    const kata = within(item('Kata'));
    const summary = closest(
      kata.getByRole('heading', { level: 3, name: 'Kata' }),
      'summary',
    );
    expect(summary).toHaveTextContent('Apply · 40 min · Hard');
    const parts = [
      /^Instructions/,
      /Write the test first/,
      /^Materials/,
      /A laptop/,
      /^Success criteria/,
      /All green/,
      /^Competencies/,
      /Testing/,
      /Lifetimes/,
    ];
    for (const part of parts) expect(kata.getByText(part)).not.toBeVisible();
    fireEvent.click(summary);
    for (const part of parts) expect(kata.getByText(part)).toBeVisible();
    expect(kata.queryByText(/Retired/)).toBeNull();
    expect(screen.queryByRole('button', { name: /delete/i })).toBeNull();
  });

  it('leaves out empty parts and says when nothing is linked', async () => {
    await loaded([exercise('e1', 'Kata')]);
    const kata = within(item('Kata'));
    fireEvent.click(
      closest(kata.getByRole('heading', { name: 'Kata' }), 'summary'),
    );
    expect(kata.getByText('No linked competencies.')).toBeVisible();
    for (const part of [/^Instructions/, /^Materials/, /^Success criteria/])
      expect(kata.queryByText(part)).toBeNull();
  });
});

// Requirement 15
describe('filters', () => {
  const library = () =>
    loaded([
      exercise('e1', 'Short', {
        durationMinutes: 10,
        mode: 'LEARN',
        difficulty: 'EASY',
        competencyIds: ['c1'],
      }),
      exercise('e2', 'Middle', {
        durationMinutes: 25,
        competencyIds: ['c1', 'c2'],
      }),
      exercise('e3', 'Long', {
        durationMinutes: 90,
        mode: 'LEARN',
        difficulty: 'HARD',
        competencyIds: ['c3'],
      }),
      exercise('e4', 'Old', { durationMinutes: 10, status: 'ARCHIVED' }),
    ]);

  it('starts with every active exercise', async () => {
    await library();
    expect(titles()).toEqual(['Long', 'Middle', 'Short']);
    expect(filter('Status')).toHaveDisplayValue('Active');
    expect(filter(timeFilter)).toHaveValue(null);
    for (const label of ['Mode', 'Difficulty', 'Competency'])
      expect(filter(label)).toHaveDisplayValue('Any');
  });

  it('filters by the time available, up to and including it', async () => {
    await library();
    setTime('25');
    expect(titles()).toEqual(['Middle', 'Short']);
    setTime('24');
    expect(titles()).toEqual(['Short']);
    setTime('');
    expect(titles()).toEqual(['Long', 'Middle', 'Short']);
  });

  it.each<[string, RegExp, string[]]>([
    ['Mode', /^learn$/i, ['Long', 'Short']],
    ['Difficulty', /^medium$/i, ['Middle']],
    ['Competency', /^Testing$/, ['Middle', 'Short']],
    ['Competency', /^Lifetimes \(paused\)$/, ['Middle']],
    ['Competency', /^Retired \(archived\)$/, ['Long']],
    ['Status', /^archived$/i, ['Old']],
  ])('filters by %s %s', async (label, option, want) => {
    await library();
    choose(filter(label), option);
    expect(titles()).toEqual(want);
  });

  it('combines filters', async () => {
    await library();
    choose(filter('Mode'), /^learn$/i);
    setTime('30');
    expect(titles()).toEqual(['Short']);
    choose(filter('Competency'), /^Lifetimes/);
    expect(titles()).toEqual([]);
    choose(filter('Competency'), /^any$/i);
    choose(filter('Mode'), /^any$/i);
    choose(filter('Status'), /^archived$/i);
    expect(titles()).toEqual(['Old']);
  });
});

describe('creating', () => {
  it('sends every field with the CSRF token and shows the result', async () => {
    const state = await loaded([exercise('e1', 'Kata')]);
    setTime('30');
    choose(filter('Mode'), /^practice$/i);
    choose(filter('Status'), /^archived$/i);
    type('Add exercise', 'Title', 'Read a crate');
    type('Add exercise', 'Instructions', 'Pick one');
    choose(field('Add exercise', 'Mode'), /^learn$/i);
    type('Add exercise', 'Duration (minutes)', '45');
    choose(field('Add exercise', 'Difficulty'), /^hard$/i);
    type('Add exercise', 'Materials', 'docs.rs');
    type('Add exercise', 'Success criteria', 'Explain it');
    fireEvent.click(box('Add exercise', /Testing/));
    fireEvent.click(box('Add exercise', /Lifetimes/));
    fireEvent.click(button('Add exercise'));

    // The filters are reset, so the new exercise is visible.
    await waitFor(() => expect(titles()).toEqual(['Kata', 'Read a crate']));
    expect(filter(timeFilter)).toHaveValue(null);
    expect(filter('Mode')).toHaveDisplayValue('Any');
    expect(filter('Status')).toHaveDisplayValue('Active');
    expect(field('Add exercise', 'Title')).toHaveValue('');
    expect(box('Add exercise', /Testing/)).not.toBeChecked();
    expect(state.writes).toEqual([
      {
        key: 'POST /api/v1/exercises',
        csrf: 'csrf-123',
        body: {
          title: 'Read a crate',
          instructions: 'Pick one',
          mode: 'LEARN',
          durationMinutes: 45,
          difficulty: 'HARD',
          materials: 'docs.rs',
          successCriteria: 'Explain it',
          competencyIds: ['c1', 'c2'],
        },
      },
    ]);
  });

  it('starts at Practice and Medium, without links', async () => {
    const state = await loaded();
    type('Add exercise', 'Title', 'Kata');
    type('Add exercise', 'Duration (minutes)', '5');
    fireEvent.click(button('Add exercise'));
    await waitFor(() => expect(titles()).toEqual(['Kata']));
    expect(state.writes[0]?.body).toMatchObject({
      mode: 'PRACTICE',
      difficulty: 'MEDIUM',
      durationMinutes: 5,
      competencyIds: [],
    });
  });

  it('requires a title and a whole duration within a day', async () => {
    await loaded();
    expect(field('Add exercise', 'Title')).toBeRequired();
    const duration = field('Add exercise', 'Duration (minutes)');
    expect(duration).toBeRequired();
    for (const [value, valid] of [
      ['0', false],
      ['1', true],
      ['1.5', false],
      ['1440', true],
      ['1441', false],
    ] as const) {
      fireEvent.change(duration, { target: { value } });
      if (valid) expect(duration).toBeValid();
      else expect(duration).toBeInvalid();
    }
  });

  it('disables the submit button while the write is pending', async () => {
    await loaded();
    vi.stubGlobal(
      'fetch',
      vi.fn<typeof fetch>().mockReturnValue(new Promise(() => {})),
    );
    type('Add exercise', 'Title', 'Kata');
    type('Add exercise', 'Duration (minutes)', '5');
    fireEvent.click(button('Add exercise'));
    await waitFor(() => expect(button('Add exercise')).toBeDisabled());
  });

  it.each<[number, string]>([
    [0, 'Could not reach the server.'],
    [400, 'Check the title, duration and text lengths.'],
    [401, 'Your session ended. Reload the page to sign in.'],
    [404, 'This exercise or a linked competency no longer exists.'],
    [500, 'Something went wrong. Try again.'],
  ])(
    'keeps what was typed after status %s and says why',
    async (status, message) => {
      const state = await loaded();
      state.fail = status;
      type('Add exercise', 'Title', 'Kata');
      type('Add exercise', 'Instructions', 'Long text');
      type('Add exercise', 'Duration (minutes)', '25');
      fireEvent.click(box('Add exercise', /Testing/));
      fireEvent.click(button('Add exercise'));
      expect(await screen.findByRole('alert')).toHaveTextContent(message);
      await waitFor(() => expect(button('Add exercise')).toBeEnabled());
      expect(field('Add exercise', 'Title')).toHaveValue('Kata');
      expect(field('Add exercise', 'Instructions')).toHaveValue('Long text');
      expect(field('Add exercise', 'Duration (minutes)')).toHaveValue(25);
      expect(box('Add exercise', /Testing/)).toBeChecked();
    },
  );
});

describe('editing', () => {
  const filled = exercise('e1', 'Kata', {
    instructions: 'Steps',
    mode: 'REVIEW',
    durationMinutes: 15,
    difficulty: 'EASY',
    materials: 'Paper',
    successCriteria: 'Done',
    revision: 4,
    competencyIds: ['c1'],
  });

  it('is prefilled, archives with the opened revision and reactivates', async () => {
    const state = await loaded([filled]);
    fireEvent.click(button('Edit Kata'));
    for (const [label, value] of [
      ['Title', 'Kata'],
      ['Instructions', 'Steps'],
      ['Duration (minutes)', 15],
      ['Materials', 'Paper'],
      ['Success criteria', 'Done'],
    ] as const)
      expect(field('Save', label)).toHaveValue(value);
    expect(field('Save', 'Mode')).toHaveDisplayValue('Review');
    expect(field('Save', 'Difficulty')).toHaveDisplayValue('Easy');
    expect(field('Save', 'Status')).toHaveDisplayValue('Active');
    expect(box('Save', /Testing/)).toBeChecked();
    expect(box('Save', /Lifetimes/)).not.toBeChecked();

    type('Save', 'Title', 'Kata 2');
    choose(field('Save', 'Status'), /^archived$/i);
    fireEvent.click(button('Save'));
    await waitFor(() => expect(queryButton('Save')).toBeNull());
    expect(titles()).toEqual([]);
    expect(state.writes).toEqual([
      {
        key: 'PUT /api/v1/exercises/e1',
        csrf: 'csrf-123',
        body: {
          title: 'Kata 2',
          instructions: 'Steps',
          mode: 'REVIEW',
          durationMinutes: 15,
          difficulty: 'EASY',
          materials: 'Paper',
          successCriteria: 'Done',
          status: 'ARCHIVED',
          revision: 4,
          competencyIds: ['c1'],
        },
      },
    ]);

    choose(filter('Status'), /^archived$/i);
    fireEvent.click(button('Edit Kata 2'));
    choose(field('Save', 'Status'), /^active$/i);
    fireEvent.click(button('Save'));
    await waitFor(() => expect(queryButton('Save')).toBeNull());
    expect(titles()).toEqual([]);
    choose(filter('Status'), /^active$/i);
    expect(titles()).toEqual(['Kata 2']);
    expect(state.writes[1]?.body).toMatchObject({
      status: 'ACTIVE',
      revision: 5,
      competencyIds: ['c1'],
    });
  });

  // Requirement 17
  it('keeps archived and unknown links unless they are unticked', async () => {
    const state = await loaded([
      exercise('e1', 'Kata', { competencyIds: ['c1', 'c3', 'c9'] }),
    ]);
    // An archived competency is offered only where it is already linked.
    expect(form('Add exercise').queryByLabelText(/Retired/)).toBeNull();
    fireEvent.click(button('Edit Kata'));
    expect(box('Save', /Retired/)).toBeChecked();
    fireEvent.click(box('Save', /Lifetimes/));
    fireEvent.click(box('Save', /Testing/));
    fireEvent.click(button('Save'));
    await waitFor(() => expect(queryButton('Save')).toBeNull());
    expect(state.writes[0]?.body.competencyIds).toEqual(['c2', 'c3', 'c9']);

    fireEvent.click(button('Edit Kata'));
    fireEvent.click(box('Save', /Retired/));
    fireEvent.click(button('Save'));
    await waitFor(() => expect(queryButton('Save')).toBeNull());
    expect(state.writes[1]?.body.competencyIds).toEqual(['c2', 'c9']);
  });

  it('cancels without writing', async () => {
    const state = await loaded([filled]);
    fireEvent.click(button('Edit Kata'));
    type('Save', 'Title', 'Changed');
    fireEvent.click(button('Cancel'));
    expect(queryButton('Save')).toBeNull();
    expect(titles()).toEqual(['Kata']);
    expect(state.writes).toEqual([]);
  });

  it('keeps the input and the opened revision after a conflict', async () => {
    const state = await loaded([filled]);
    fireEvent.click(button('Edit Kata'));
    type('Save', 'Title', 'Mine');
    fireEvent.click(box('Save', /Lifetimes/));
    state.fail = 409;
    state.exercises = [exercise('e1', 'Theirs', { revision: 5 })];
    const reads = state.reads;
    fireEvent.click(button('Save'));
    expect(await screen.findByRole('alert')).toHaveTextContent(
      'Changed elsewhere. Cancel and edit again.',
    );
    await waitFor(() => expect(state.reads).toBeGreaterThan(reads));
    await waitFor(() => expect(button('Save')).toBeEnabled());
    expect(field('Save', 'Title')).toHaveValue('Mine');
    expect(box('Save', /Lifetimes/)).toBeChecked();
    fireEvent.click(button('Save'));
    await waitFor(() => expect(state.writes).toHaveLength(2));
    expect(state.writes[1]?.body).toMatchObject({
      revision: 4,
      competencyIds: ['c1', 'c2'],
    });
  });

  it('stays open with its input when the filters no longer match', async () => {
    await loaded([filled]);
    fireEvent.click(button('Edit Kata'));
    type('Save', 'Title', 'Typed');
    setTime('1');
    expect(field('Save', 'Title')).toHaveValue('Typed');
  });
});

// Requirement 18
it('offers changed competencies without a reload and keeps the input', async () => {
  const state = await loaded([], []);
  const none = 'No competencies yet. Add one above to link it.';
  expect(screen.getByText(none)).toBeVisible();
  type('Add exercise', 'Title', 'Kata');
  state.offer([testing]);
  expect(box('Add exercise', /Testing/)).toBeVisible();
  expect(screen.queryByText(none)).toBeNull();
  choose(filter('Competency'), /^Testing$/);
  expect(field('Add exercise', 'Title')).toHaveValue('Kata');
  expect(state.reads).toBe(1);
});

// Requirement 19
describe('keyboard and labels', () => {
  it('moves focus into the edit form and back again', async () => {
    await loaded([exercise('e1', 'Kata')]);
    button('Edit Kata').focus();
    fireEvent.click(button('Edit Kata'));
    await waitFor(() => expect(field('Save', 'Title')).toHaveFocus());
    fireEvent.click(button('Cancel'));
    await waitFor(() => expect(button('Edit Kata')).toHaveFocus());
  });

  it('focuses the heading when the saved exercise leaves the list', async () => {
    await loaded([exercise('e1', 'Kata')]);
    fireEvent.click(button('Edit Kata'));
    choose(field('Save', 'Status'), /^archived$/i);
    fireEvent.click(button('Save'));
    await waitFor(() =>
      expect(screen.getByRole('heading', { name: 'Exercises' })).toHaveFocus(),
    );
  });

  it('names the checkbox group and keeps ids unique with both forms open', async () => {
    await loaded([exercise('e1', 'Kata')]);
    fireEvent.click(button('Edit Kata'));
    for (const submit of ['Add exercise', 'Save'])
      expect(
        form(submit).getByRole('group', { name: 'Competencies' }),
      ).toBeVisible();
    const ids = [...document.querySelectorAll('[id]')].map((node) => node.id);
    expect(new Set(ids).size).toBe(ids.length);
  });
});
