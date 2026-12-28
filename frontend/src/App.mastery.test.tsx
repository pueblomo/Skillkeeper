import {
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { App } from './App';

// CH-38 requirements 7, 8, 12, 14 and 19-24 through the whole page.

type Criterion = { dimension: string; level: number; description: string };
type Entry = {
  id: string;
  revision: number;
  dimension: string;
  level: number;
  rubricVersion: number;
  notes: string;
  evidence: string;
  createdAt: number;
  criteria: { level: number; description: string; met: boolean }[];
};
type Sent = { method: string; url: string; csrf: string | null; body: unknown };

const RUBRIC = '/api/v1/competencies/c1/rubric';
const ASSESSMENTS = '/api/v1/competencies/c1/assessments';

const criterion = (
  dimension: string,
  level: number,
  description: string,
): Criterion => ({ dimension, level, description });

/** Positions 0 and 2 are Understanding. */
const mixed = [
  criterion('UNDERSTANDING', 2, 'Explain borrowing'),
  criterion('APPLICATION', 1, 'Write a function'),
  criterion('UNDERSTANDING', 3, 'Compare lifetimes'),
];

const entry = (
  revision: number,
  dimension: string,
  level: number,
  more: Partial<Entry> = {},
): Entry => ({
  id: `a${revision}`,
  revision,
  dimension,
  level,
  rubricVersion: 1,
  notes: '',
  evidence: '',
  createdAt: 1_800_000_000 + revision,
  criteria: [],
  ...more,
});

/** Answers like the real server, with one competency "Ownership". `history` is newest first. */
function stubServer(
  start: { type?: string; criteria?: Criterion[]; history?: Entry[] } = {},
) {
  const state = {
    rubric: {
      version: start.criteria ? 1 : 0,
      criteria: start.criteria ?? [],
    },
    history: start.history ?? [],
    reads: [] as string[],
    writes: [] as Sent[],
    /** Status of the next writes, or 0 when the server cannot be reached. */
    fail: null as number | null,
    failReads: false,
  };
  const competency = {
    id: 'c1',
    name: 'Ownership',
    description: '',
    type: start.type ?? 'MIXED',
    status: 'ACTIVE',
    revision: 1,
  };
  const latest = (dimension: string) =>
    state.history.find((item) => item.dimension === dimension)?.level ?? null;
  const conflict = () => Response.json({ error: 'conflict' }, { status: 409 });

  function saveRubric(sent: string) {
    const body: { version: number; criteria: Criterion[] } = JSON.parse(sent);
    if (body.version !== state.rubric.version) return conflict();
    state.rubric = { version: body.version + 1, criteria: body.criteria };
    return new Response(null, { status: 204 });
  }

  function assess(sent: string) {
    const body: {
      dimension: string;
      level: number;
      rubricVersion: number;
      revision: number;
      metCriteria?: number[];
      notes?: string;
      evidence?: string;
    } = JSON.parse(sent);
    if (
      body.rubricVersion !== state.rubric.version ||
      body.revision !== state.history.length
    )
      return conflict();
    const added = entry(body.revision + 1, body.dimension, body.level, {
      rubricVersion: body.rubricVersion,
      notes: body.notes ?? '',
      evidence: body.evidence ?? '',
      criteria: state.rubric.criteria.flatMap((item, position) =>
        item.dimension === body.dimension
          ? [
              {
                level: item.level,
                description: item.description,
                met: body.metCriteria?.includes(position) ?? false,
              },
            ]
          : [],
      ),
    });
    state.history = [added, ...state.history];
    return Response.json({ id: added.id }, { status: 201 });
  }

  vi.stubGlobal(
    'fetch',
    vi.fn<typeof fetch>().mockImplementation(async (input, init) => {
      const url = String(input).split('?')[0] ?? '';
      const method = init?.method ?? 'GET';
      if (method !== 'GET') {
        const sent = String(init?.body);
        const body: unknown = JSON.parse(sent);
        const csrf = new Headers(init?.headers).get('X-CSRF-Token');
        state.writes.push({ method, url, csrf, body });
        if (state.fail === 0) throw new TypeError('offline');
        if (state.fail !== null)
          return Response.json({ error: 'refused' }, { status: state.fail });
        return url === RUBRIC ? saveRubric(sent) : assess(sent);
      }
      state.reads.push(url);
      switch (url) {
        case '/health':
          return Response.json({ status: 'ok' });
        case '/api/v1/auth/setup':
          return Response.json({ required: false });
        case '/api/v1/auth/session':
          return Response.json({
            userId: 'u1',
            username: 'alice',
            csrfToken: 'csrf-123',
          });
        case '/api/v1/graph':
          return Response.json({ revision: 0, edges: [] });
        case '/api/v1/competencies':
          return Response.json([competency]);
        case RUBRIC:
        case ASSESSMENTS:
          if (state.failReads)
            return Response.json({ error: 'internal' }, { status: 500 });
          return Response.json(
            url === RUBRIC
              ? state.rubric
              : {
                  revision: state.history.length,
                  understandingLevel: latest('UNDERSTANDING'),
                  applicationLevel: latest('APPLICATION'),
                  assessments: state.history,
                },
          );
        default:
          return Response.json([]);
      }
    }),
  );
  return state;
}

const toggle = () =>
  screen.getByRole('button', { name: 'Mastery of Ownership' });

/** The list item of the competency, which holds its mastery part. */
function item(): HTMLElement {
  const found = toggle().closest('li');
  if (!found) throw new Error('the mastery part is not in a list item');
  return found;
}

const part = () => within(item());
const field = (label: string) => part().getByLabelText(label);
const history = (count: number) =>
  part().getByText(`History (${count})`).closest('details');

/** Presses a button. Browsers move focus away from what gets hidden, jsdom does not. */
function press(name: string) {
  const target = part().getByRole('button', { name });
  if (document.activeElement instanceof HTMLElement)
    document.activeElement.blur();
  fireEvent.click(target);
}

const type = (label: string, value: string) =>
  fireEvent.change(field(label), { target: { value } });

/** Selects the option whose text matches. */
function choose(label: string, option: RegExp) {
  const found = within(field(label)).getByRole<HTMLOptionElement>('option', {
    name: option,
  });
  fireEvent.change(field(label), { target: { value: found.value } });
}

const optionsOf = (label: string) =>
  within(field(label))
    .getAllByRole('option')
    .map((option) => option.textContent);

/** Renders the page and opens the mastery part. */
async function open() {
  render(<App />);
  fireEvent.click(
    await screen.findByRole('button', { name: 'Mastery of Ownership' }),
  );
  await part().findByRole('button', { name: 'Assess Ownership' });
}

/** Waits until the rubric editor closed, so its fields cannot match a text. */
const rubricSaved = () =>
  waitFor(() =>
    expect(part().queryByRole('button', { name: 'Save rubric' })).toBeNull(),
  );

/** Fills in step 1 for Understanding, level 3, with the first criterion ticked. */
function fillIn() {
  press('Assess Ownership');
  choose('Dimension', /^Understanding$/);
  choose('Level', /Practitioner/);
  fireEvent.click(field('Level 2: Explain borrowing'));
  type('Notes', 'Felt sure');
  type('Evidence', 'My talk');
}

function expectFilledIn() {
  expect(
    within(field('Level')).getByRole('option', { selected: true }),
  ).toHaveTextContent('3 – Practitioner: Apply independently');
  expect(field('Level 2: Explain borrowing')).toBeChecked();
  expect(field('Level 3: Compare lifetimes')).not.toBeChecked();
  expect(field('Notes')).toHaveValue('Felt sure');
  expect(field('Evidence')).toHaveValue('My talk');
}

// Requirement 19
it('starts closed and loads the mastery only when opened', async () => {
  const state = stubServer({ criteria: mixed });
  render(<App />);
  await screen.findByRole('button', { name: 'Mastery of Ownership' });
  expect(toggle()).toHaveAttribute('aria-expanded', 'false');
  expect(state.reads).toContain('/api/v1/competencies');
  expect(state.reads).not.toContain(RUBRIC);
  expect(state.reads).not.toContain(ASSESSMENTS);

  fireEvent.click(toggle());
  expect(toggle()).toHaveAttribute('aria-expanded', 'true');
  expect(await part().findByText('Explain borrowing')).toBeVisible();
  expect(state.reads).toContain(RUBRIC);
  expect(state.reads).toContain(ASSESSMENTS);
  for (const text of ['Write a function', 'Compare lifetimes'])
    expect(part().getByText(text)).toBeVisible();
  expect(item()).toHaveTextContent('Level 1 (Novice)');
  expect(item()).toHaveTextContent('Level 2 (Apprentice)');
  expect(item()).toHaveTextContent('Level 3 (Practitioner)');
  expect(part().getByText('No assessments yet.')).toBeInTheDocument();

  fireEvent.click(toggle());
  expect(toggle()).toHaveAttribute('aria-expanded', 'false');
  expect(part().getByText('Explain borrowing')).not.toBeVisible();
});

// Requirement 7
it('shows "not assessed" apart from level 0', async () => {
  stubServer({ history: [entry(1, 'APPLICATION', 0)] });
  await open();
  expect(item()).toHaveTextContent('Understanding: not assessed');
  expect(item()).toHaveTextContent('Application: level 0 (Undiscovered)');
  expect(
    part().getByText(
      'No criteria yet. Add your own, or use the general level descriptions.',
    ),
  ).toBeVisible();
});

// Requirement 19
it('offers another try when the mastery cannot be loaded', async () => {
  const state = stubServer({ criteria: mixed });
  state.failReads = true;
  render(<App />);
  fireEvent.click(
    await screen.findByRole('button', { name: 'Mastery of Ownership' }),
  );
  expect(await part().findByRole('alert')).toHaveTextContent(
    'Could not load the mastery.',
  );
  state.failReads = false;
  press('Retry loading mastery');
  expect(await part().findByText('Explain borrowing')).toBeVisible();
  expect(part().queryByRole('alert')).toBeNull();
});

// Requirement 5
it.each([
  ['KNOWLEDGE', ['Understanding']],
  ['PRACTICAL', ['Application']],
  ['MIXED', ['Understanding', 'Application']],
])('offers only the dimensions of a %s competency', async (kind, allowed) => {
  stubServer({ type: kind });
  await open();
  for (const dimension of ['Understanding', 'Application']) {
    const line = `${dimension}: not assessed`;
    if (allowed.includes(dimension)) expect(item()).toHaveTextContent(line);
    else expect(item()).not.toHaveTextContent(line);
  }
  press('Assess Ownership');
  expect(optionsOf('Dimension')).toEqual(allowed);
});

// Requirement 12
it('still shows a level and criteria that no longer fit the type', async () => {
  stubServer({
    type: 'KNOWLEDGE',
    criteria: mixed,
    history: [entry(1, 'APPLICATION', 3)],
  });
  await open();
  expect(item()).toHaveTextContent('Application: level 3 (Practitioner)');
  expect(part().getByText('Write a function')).toBeVisible();
  press('Assess Ownership');
  expect(optionsOf('Dimension')).toEqual(['Understanding']);
});

// Requirements 2, 19
it('adds, changes and removes criteria in one save', async () => {
  const state = stubServer({ criteria: mixed });
  await open();
  press('Edit rubric of Ownership');
  type('Criterion 1', 'Explain moves');
  choose('Level for criterion 1', /\b4\b/);
  press('Remove criterion 2');
  expect(field('Criterion 2')).toHaveValue('Compare lifetimes');
  press('Add criterion');
  choose('Dimension for criterion 3', /^Application$/);
  choose('Level for criterion 3', /\b5\b/);
  type('Criterion 3', 'Design an API');
  expect(state.writes).toEqual([]);
  press('Save rubric');

  await rubricSaved();
  expect(part().getByText('Design an API')).toBeVisible();
  expect(part().getByText('Explain moves')).toBeVisible();
  expect(part().queryByText('Write a function')).toBeNull();
  expect(state.writes).toEqual([
    {
      method: 'PUT',
      url: RUBRIC,
      csrf: 'csrf-123',
      body: {
        version: 1,
        criteria: [
          criterion('UNDERSTANDING', 4, 'Explain moves'),
          criterion('UNDERSTANDING', 3, 'Compare lifetimes'),
          criterion('APPLICATION', 5, 'Design an API'),
        ],
      },
    },
  ]);
});

// Requirement 3
it('stops adding criteria at 40', async () => {
  stubServer({
    criteria: Array.from({ length: 39 }, (_, index) =>
      criterion('UNDERSTANDING', 1, `Criterion text ${index}`),
    ),
  });
  await open();
  press('Edit rubric of Ownership');
  const add = part().getByRole('button', { name: 'Add criterion' });
  expect(add).toBeEnabled();
  press('Add criterion');
  expect(field('Criterion 40')).toBeVisible();
  expect(add).toBeDisabled();
});

// Requirements 4, 22
it('keeps the typed rubric when it changed elsewhere', async () => {
  const state = stubServer({ criteria: mixed });
  await open();
  press('Edit rubric of Ownership');
  type('Criterion 1', 'Typed text');
  state.rubric = {
    version: 2,
    criteria: [criterion('UNDERSTANDING', 1, 'From elsewhere')],
  };
  press('Save rubric');
  expect(await part().findByRole('alert')).toHaveTextContent(
    'Changed elsewhere. Cancel and edit again.',
  );
  expect(field('Criterion 1')).toHaveValue('Typed text');
  expect(state.rubric.version).toBe(2);

  await waitFor(() =>
    expect(part().getByRole('button', { name: 'Cancel' })).toBeEnabled(),
  );
  press('Cancel');
  press('Edit rubric of Ownership');
  expect(field('Criterion 1')).toHaveValue('From elsewhere');
  type('Criterion 1', 'Second try');
  press('Save rubric');
  await rubricSaved();
  expect(part().getByText('Second try')).toBeVisible();
  expect(state.writes[1]?.body).toEqual({
    version: 2,
    criteria: [criterion('UNDERSTANDING', 1, 'Second try')],
  });
});

// Requirements 8, 9, 20, 21, 23
it('assesses in two steps and sends nothing before Confirm', async () => {
  const state = stubServer({ criteria: mixed });
  await open();
  press('Assess Ownership');
  expect(item()).toHaveTextContent(
    'This is a self-assessment. Practice never changes your level.',
  );
  expect(
    within(field('Level')).getByRole('option', { selected: true }),
  ).toHaveTextContent('Choose a level');
  expect(optionsOf('Level')[1]).toBe(
    '0 – Undiscovered: Known to be not yet learned',
  );
  expect(optionsOf('Level')).toHaveLength(7);
  press('Cancel');

  fillIn();
  // Only the criteria of the chosen dimension.
  expect(part().queryByLabelText('Level 1: Write a function')).toBeNull();
  press('Review');
  expect(
    part().getByRole('heading', { name: 'Confirm assessment' }),
  ).toBeVisible();
  expect(item()).toHaveTextContent(
    'Understanding: not assessed → level 3 (Practitioner)',
  );
  expect(item()).toHaveTextContent('1 of 2 criteria checked');
  expect(part().getByText('Felt sure', { ignore: 'textarea' })).toBeVisible();
  expect(part().getByText('My talk', { ignore: 'textarea' })).toBeVisible();
  expect(field('Notes')).not.toBeVisible();

  press('Back');
  expect(field('Notes')).toBeVisible();
  expectFilledIn();
  expect(state.writes).toEqual([]);

  press('Review');
  press('Confirm assessment');
  expect(await part().findByText('Assessment saved.')).toBeVisible();
  expect(state.writes).toEqual([
    {
      method: 'POST',
      url: ASSESSMENTS,
      csrf: 'csrf-123',
      body: {
        dimension: 'UNDERSTANDING',
        level: 3,
        rubricVersion: 1,
        revision: 0,
        confirmed: true,
        metCriteria: [0],
        notes: 'Felt sure',
        evidence: 'My talk',
      },
    },
  ]);
  expect(item()).toHaveTextContent('Understanding: level 3 (Practitioner)');
  expect(item()).toHaveTextContent('Application: not assessed');
  expect(part().queryByLabelText('Notes')).toBeNull();
  for (const text of [
    'self-assessment',
    'Felt sure',
    'My talk',
    'Explain borrowing',
    'Compare lifetimes',
  ])
    expect(history(1)).toHaveTextContent(text);
});

// Requirements 8, 10
it('goes downwards and sends the criterion positions of the rubric', async () => {
  const state = stubServer({
    criteria: mixed,
    history: [entry(1, 'APPLICATION', 4, { notes: 'First time' })],
  });
  await open();
  press('Assess Ownership');
  choose('Dimension', /^Application$/);
  choose('Level', /Apprentice/);
  fireEvent.click(field('Level 1: Write a function'));
  press('Review');
  expect(item()).toHaveTextContent(
    'Application: level 4 (Advanced) → level 2 (Apprentice)',
  );
  expect(item()).toHaveTextContent('1 of 1 criteria checked');
  press('Confirm assessment');
  expect(await part().findByText('Assessment saved.')).toBeVisible();
  expect(state.writes[0]?.body).toMatchObject({
    dimension: 'APPLICATION',
    level: 2,
    revision: 1,
    metCriteria: [1],
  });
  expect(item()).toHaveTextContent('Application: level 2 (Apprentice)');
  expect(history(2)).toHaveTextContent('First time');
});

// Requirement 21
it('does not review without a level', async () => {
  const state = stubServer({ criteria: mixed });
  await open();
  press('Assess Ownership');
  type('Notes', 'No level yet');
  press('Review');
  expect(
    part().queryByRole('heading', { name: 'Confirm assessment' }),
  ).toBeNull();
  expect(field('Notes')).toBeVisible();
  expect(field('Notes')).toHaveValue('No level yet');
  expect(state.writes).toEqual([]);
});

// Requirements 14, 22
it('returns to step 1 when the rubric changed before Confirm', async () => {
  const state = stubServer({ criteria: mixed });
  await open();
  fillIn();
  press('Review');
  state.rubric = {
    version: 2,
    criteria: [criterion('UNDERSTANDING', 2, 'New meaning')],
  };
  press('Confirm assessment');
  expect(await part().findByRole('alert')).toHaveTextContent(
    'The criteria or the history changed elsewhere and were reloaded. Check the history before you confirm again.',
  );
  await waitFor(() => expect(field('Notes')).toBeVisible());
  expect(
    part().queryByRole('heading', { name: 'Confirm assessment' }),
  ).toBeNull();
  expect(field('Notes')).toHaveValue('Felt sure');
  expect(field('Evidence')).toHaveValue('My talk');
  // The old tick must not land on the new text.
  expect(field('Level 2: New meaning')).not.toBeChecked();
  expect(state.history).toEqual([]);

  await waitFor(() =>
    expect(part().getByRole('button', { name: 'Review' })).toBeEnabled(),
  );
  press('Review');
  expect(item()).toHaveTextContent('0 of 1 criteria checked');
  press('Confirm assessment');
  expect(await part().findByText('Assessment saved.')).toBeVisible();
  expect(state.writes[1]?.body).toMatchObject({
    level: 3,
    rubricVersion: 2,
    revision: 0,
    metCriteria: [],
    notes: 'Felt sure',
  });
});

// Requirement 22
it.each([
  [0, 'Could not reach the server.'],
  [401, 'Your session ended. Copy your text, then reload the page to sign in.'],
])('keeps typed text when a write fails with %i', async (status, message) => {
  const state = stubServer({ criteria: mixed });
  await open();
  state.fail = status;
  press('Edit rubric of Ownership');
  type('Criterion 1', 'Typed text');
  press('Save rubric');
  expect(await part().findByRole('alert')).toHaveTextContent(message);
  expect(field('Criterion 1')).toHaveValue('Typed text');
  await waitFor(() =>
    expect(part().getByRole('button', { name: 'Cancel' })).toBeEnabled(),
  );
  press('Cancel');

  fillIn();
  expect(part().queryByRole('alert')).toBeNull();
  press('Review');
  press('Confirm assessment');
  expect(await part().findByRole('alert')).toHaveTextContent(message);
  await waitFor(() =>
    expect(part().getByRole('button', { name: 'Back' })).toBeEnabled(),
  );
  press('Back');
  expectFilledIn();
  expect(state.history).toEqual([]);
});

// Requirement 22
it('keeps typed text when hidden, next to an edit and under another filter', async () => {
  stubServer({ criteria: mixed });
  await open();
  fillIn();

  fireEvent.click(toggle());
  expect(field('Notes')).not.toBeVisible();
  fireEvent.click(toggle());
  expect(field('Notes')).toBeVisible();
  expectFilledIn();

  press('Edit Ownership');
  expect(field('Name')).toHaveValue('Ownership');
  expectFilledIn();

  for (const label of ['Archived', 'Active']) {
    const show = screen.getByLabelText('Show');
    fireEvent.change(show, { target: { value: label.toUpperCase() } });
    expect(show).toHaveDisplayValue(label);
    expectFilledIn();
  }
});

// Requirement 22: without the competency's own form, only the draft keeps it listed.
it('keeps a typed criterion under another filter', async () => {
  stubServer({ criteria: mixed });
  await open();
  press('Edit rubric of Ownership');
  type('Criterion 1', 'Typed text');
  const show = screen.getByLabelText('Show');
  for (const value of ['PAUSED', 'ACTIVE']) {
    fireEvent.change(show, { target: { value } });
    expect(field('Criterion 1')).toBeVisible();
    expect(field('Criterion 1')).toHaveValue('Typed text');
  }
});

// Requirement 23
it('shows evidence as text, never as a link', async () => {
  const evidence = 'javascript:alert(1)';
  stubServer({ history: [entry(1, 'UNDERSTANDING', 2, { evidence })] });
  await open();
  expect(history(1)).toHaveTextContent(evidence);
  expect(history(1)).toHaveTextContent('self-assessment');
  expect(item().querySelector('a')).toBeNull();
});

// Requirement 24
it('moves focus with the forms', async () => {
  stubServer({ criteria: mixed });
  await open();
  press('Edit rubric of Ownership');
  await waitFor(() => expect(field('Dimension for criterion 1')).toHaveFocus());
  // Only one form at a time.
  expect(part().queryByRole('button', { name: 'Assess Ownership' })).toBeNull();
  press('Cancel');
  await waitFor(() =>
    expect(
      part().getByRole('button', { name: 'Edit rubric of Ownership' }),
    ).toHaveFocus(),
  );

  press('Assess Ownership');
  await waitFor(() => expect(field('Dimension')).toHaveFocus());
  choose('Level', /Novice/);
  press('Review');
  await waitFor(() =>
    expect(
      part().getByRole('heading', { name: 'Confirm assessment' }),
    ).toHaveFocus(),
  );
  press('Back');
  await waitFor(() =>
    expect(part().getByRole('button', { name: 'Review' })).toHaveFocus(),
  );
  press('Review');
  press('Confirm assessment');
  await waitFor(() =>
    expect(
      part().getByRole('button', { name: 'Assess Ownership' }),
    ).toHaveFocus(),
  );
});
