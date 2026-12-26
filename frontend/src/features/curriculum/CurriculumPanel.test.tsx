import {
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import type { Account } from '../../shared/api/auth';
import { CurriculumPanel } from './CurriculumPanel';

// Requirements 14, 15 and 16 (and 10: writes send the CSRF token).

const account = {
  userId: 'u1',
  username: 'alice',
  csrfToken: 'csrf-123',
} satisfies Account;

type Skill = {
  id: string;
  name: string;
  description: string;
  targetDescription: string;
  priority: string;
  status: string;
  revision: number;
  createdAt: number;
  updatedAt: number;
  competencyIds: string[];
};
type Competency = {
  id: string;
  name: string;
  description: string;
  type: string;
  status: string;
  revision: number;
  createdAt: number;
  updatedAt: number;
};

const skill = (
  id: string,
  name: string,
  extra: Partial<Skill> = {},
): Skill => ({
  id,
  name,
  description: '',
  targetDescription: '',
  priority: 'NORMAL',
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
  extra: Partial<Competency> = {},
): Competency => ({
  id,
  name,
  description: '',
  type: 'KNOWLEDGE',
  status: 'ACTIVE',
  revision: 1,
  createdAt: 1,
  updatedAt: 1,
  ...extra,
});

type Sent = { key: string; csrf: string | null; body: unknown };

/** A small in-memory server. `fail` answers the next writes with that status (0: offline). */
function server(skills: Skill[] = [], competencies: Competency[] = []) {
  const state = {
    skills,
    competencies,
    writes: [] as Sent[],
    reads: [] as string[],
    fail: null as number | null,
  };
  const mock = vi.fn<typeof fetch>().mockImplementation(async (input, init) => {
    const url = String(input);
    const method = init?.method ?? 'GET';
    if (method === 'GET') {
      state.reads.push(url);
      if (url === '/api/v1/skills?status=ALL')
        return Response.json(state.skills);
      if (url === '/api/v1/competencies?status=ALL')
        return Response.json(state.competencies);
      throw new Error(`unexpected request: ${url}`);
    }
    const body: Record<string, unknown> = init?.body
      ? JSON.parse(String(init.body))
      : {};
    state.writes.push({
      key: `${method} ${url}`,
      csrf: new Headers(init?.headers).get('X-CSRF-Token'),
      body,
    });
    if (state.fail === 0) throw new TypeError('offline');
    if (state.fail !== null)
      return Response.json({ error: 'refused' }, { status: state.fail });
    const [, , , collection, id, , member] = url.split('/');
    const owner = state.skills.find((item) => item.id === id);
    if (member !== undefined && owner) {
      owner.competencyIds = owner.competencyIds.filter((c) => c !== member);
    } else if (url.endsWith('/competencies') && owner) {
      owner.competencyIds.push(String(body.competencyId));
    } else if (method === 'POST') {
      const created = `new-${state.writes.length}`;
      if (collection === 'skills')
        state.skills.push(skill(created, '', body as Partial<Skill>));
      else
        state.competencies.push(
          competency(created, '', body as Partial<Competency>),
        );
      return Response.json({ id: created }, { status: 201 });
    } else {
      const list: (Skill | Competency)[] =
        collection === 'skills' ? state.skills : state.competencies;
      const item = list.find((entry) => entry.id === id);
      if (item) Object.assign(item, body, { revision: item.revision + 1 });
    }
    return new Response(null, { status: 204 });
  });
  vi.stubGlobal('fetch', mock);
  return state;
}

const button = (name: string) => screen.getByRole('button', { name });
const findButton = (name: string) => screen.findByRole('button', { name });
const queryButton = (name: string) => screen.queryByRole('button', { name });

function closest(element: HTMLElement, selector: string): HTMLElement {
  const found = element.closest<HTMLElement>(selector);
  if (!found) throw new Error(`no ${selector} around ${element.outerHTML}`);
  return found;
}

/** The form that owns a submit button; labels repeat across forms. */
const form = (submit: string) => within(closest(button(submit), 'form'));
const field = (submit: string, label: string) =>
  form(submit).getByLabelText(label);
const type = (submit: string, label: string, value: string) =>
  fireEvent.change(field(submit, label), { target: { value } });

/** Picks an option by its visible text. */
function choose(select: HTMLElement, text: RegExp) {
  const option = within(select).getByRole('option', { name: text });
  fireEvent.change(select, {
    target: { value: option.getAttribute('value') ?? option.textContent },
  });
}
const show = (view: RegExp) => choose(screen.getByLabelText('Show'), view);

const skillItem = (name: string) =>
  closest(screen.getByRole('heading', { level: 3, name }), 'li');
const competencyItem = (name: string) => closest(button(`Edit ${name}`), 'li');

async function loaded(skills: Skill[] = [], competencies: Competency[] = []) {
  const state = server(skills, competencies);
  render(<CurriculumPanel account={account} />);
  await findButton('Add skill');
  await waitFor(() =>
    expect(screen.queryByText('Loading your skills…')).toBeNull(),
  );
  return state;
}

describe('loading, empty and error states', () => {
  it('announces loading without a status role', () => {
    vi.stubGlobal(
      'fetch',
      vi.fn<typeof fetch>().mockReturnValue(new Promise(() => {})),
    );
    render(<CurriculumPanel account={account} />);
    expect(screen.getByText('Loading your skills…')).toBeVisible();
    expect(screen.queryByRole('status')).toBeNull();
  });

  it.each<[string, () => Response]>([
    ['a server error', () => Response.json({}, { status: 500 })],
    ['an unexpected body', () => Response.json([{ id: 1 }])],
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
    render(<CurriculumPanel account={account} />);
    expect(await screen.findByRole('alert')).toHaveTextContent(
      'Could not load your skills.',
    );
    server([skill('s1', 'Rust')]);
    fireEvent.click(button('Retry loading'));
    expect(await findButton('Edit Rust')).toBeVisible();
    expect(screen.queryByRole('alert')).toBeNull();
  });

  it('returns focus to Retry when the first load fails again', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn<typeof fetch>().mockImplementation(async () => {
        throw new TypeError('offline');
      }),
    );
    render(<CurriculumPanel account={account} />);
    const first = await findButton('Retry loading');
    first.focus();
    fireEvent.click(first);
    await waitFor(() => expect(button('Retry loading')).toHaveFocus());
    expect(button('Retry loading')).not.toBe(first);
  });

  it('keeps focus on Retry, not the heading, when a reload fails again', async () => {
    await loaded([skill('s1', 'Rust')]);
    vi.stubGlobal(
      'fetch',
      vi.fn<typeof fetch>().mockImplementation(async (_input, init) => {
        if (init?.method && init.method !== 'GET')
          return new Response(null, { status: 204 });
        throw new TypeError('offline');
      }),
    );
    type('Add skill', 'Name', 'Go');
    fireEvent.click(button('Add skill'));
    const first = await findButton('Retry loading');
    await waitFor(() => expect(first).toBeEnabled());
    first.focus();
    fireEvent.click(first);
    await waitFor(() => expect(button('Retry loading')).toHaveFocus());
    expect(screen.getByRole('button', { name: 'Edit Rust' })).toBeVisible();
  });

  it('names the chosen view when it is empty', async () => {
    const state = await loaded();
    expect(state.reads).toEqual(
      expect.arrayContaining([
        '/api/v1/skills?status=ALL',
        '/api/v1/competencies?status=ALL',
      ]),
    );
    expect(screen.getByRole('heading', { name: 'Skills' })).toBeVisible();
    expect(screen.getByRole('heading', { name: 'Competencies' })).toBeVisible();
    for (const view of ['active', 'paused', 'archived']) {
      show(new RegExp(`^${view}$`, 'i'));
      expect(screen.getByText(`No ${view} skills yet.`)).toBeVisible();
      expect(screen.getByText(`No ${view} competencies yet.`)).toBeVisible();
    }
  });
});

describe('lists', () => {
  it('shows skills with their competencies and each membership', async () => {
    await loaded(
      [
        skill('s1', 'Rust', {
          description: 'systems language',
          targetDescription: 'ship a service',
          priority: 'HIGH',
          competencyIds: ['c1', 'c2'],
        }),
        skill('s2', 'Go', { competencyIds: ['c1'] }),
      ],
      [
        competency('c1', 'Testing', { type: 'PRACTICAL' }),
        competency('c2', 'Lifetimes', { status: 'PAUSED' }),
        competency('c3', 'Writing'),
      ],
    );
    const rust = skillItem('Rust');
    for (const text of [
      /high/i,
      /systems language/,
      /ship a service/,
      /Testing/,
      /practical/i,
      /Lifetimes/,
      /\(paused\)/,
    ])
      expect(rust).toHaveTextContent(text);
    expect(competencyItem('Testing')).toHaveTextContent(/practical/i);
    expect(competencyItem('Testing')).toHaveTextContent(/In:.*Rust/);
    expect(competencyItem('Testing')).toHaveTextContent(/In:.*Go/);
    expect(competencyItem('Writing')).toHaveTextContent('Unassigned');
    // The paused competency is only listed in the Paused view.
    expect(queryButton('Edit Lifetimes')).toBeNull();
    show(/^paused$/i);
    expect(button('Edit Lifetimes')).toBeVisible();
    expect(queryButton('Edit Rust')).toBeNull();
    expect(queryButton('Edit Testing')).toBeNull();
  });
});

describe('creating', () => {
  it('adds a skill and a competency with the CSRF token', async () => {
    const state = await loaded();
    type('Add skill', 'Name', 'Rust');
    type('Add skill', 'Description', 'systems');
    type('Add skill', 'Target', 'ship it');
    choose(field('Add skill', 'Priority'), /^high$/i);
    fireEvent.click(button('Add skill'));
    expect(await findButton('Edit Rust')).toBeVisible();

    type('Add competency', 'Name', 'Ownership');
    choose(field('Add competency', 'Type'), /^practical$/i);
    fireEvent.click(button('Add competency'));
    expect(await findButton('Edit Ownership')).toBeVisible();
    expect(competencyItem('Ownership')).toHaveTextContent('Unassigned');

    expect(state.writes).toEqual([
      {
        key: 'POST /api/v1/skills',
        csrf: 'csrf-123',
        body: expect.objectContaining({
          name: 'Rust',
          description: 'systems',
          targetDescription: 'ship it',
          priority: 'HIGH',
        }),
      },
      {
        key: 'POST /api/v1/competencies',
        csrf: 'csrf-123',
        body: expect.objectContaining({
          name: 'Ownership',
          type: 'PRACTICAL',
        }),
      },
    ]);
  });

  it('disables the submit button while the write is pending', async () => {
    await loaded();
    vi.stubGlobal(
      'fetch',
      vi.fn<typeof fetch>().mockReturnValue(new Promise(() => {})),
    );
    type('Add skill', 'Name', 'Rust');
    fireEvent.click(button('Add skill'));
    await waitFor(() => expect(button('Add skill')).toBeDisabled());
  });

  it.each<[number, string]>([
    [0, 'Could not reach the server.'],
    [400, 'Check the name and text lengths.'],
    [401, 'Your session ended. Reload the page to sign in.'],
    [500, 'Something went wrong. Try again.'],
  ])(
    'keeps what was typed after status %s and says why',
    async (status, message) => {
      const state = await loaded();
      state.fail = status;
      type('Add skill', 'Name', 'Rust');
      type('Add skill', 'Target', 'ship it');
      fireEvent.click(button('Add skill'));
      expect(await screen.findByRole('alert')).toHaveTextContent(message);
      expect(field('Add skill', 'Name')).toHaveValue('Rust');
      expect(field('Add skill', 'Target')).toHaveValue('ship it');
      await waitFor(() => expect(button('Add skill')).toBeEnabled());
    },
  );
});

describe('editing', () => {
  it('sends every field with the revision and moves an archived skill out of Active', async () => {
    const state = await loaded([
      skill('s1', 'Rust', {
        description: 'systems',
        targetDescription: 'ship it',
        priority: 'LOW',
        revision: 4,
      }),
    ]);
    fireEvent.click(button('Edit Rust'));
    expect(field('Save', 'Name')).toHaveValue('Rust');
    expect(field('Save', 'Description')).toHaveValue('systems');
    expect(field('Save', 'Target')).toHaveValue('ship it');
    type('Save', 'Name', 'Rust 2');
    choose(field('Save', 'Status'), /^archived$/i);
    fireEvent.click(button('Save'));

    await waitFor(() =>
      expect(screen.getByText('No active skills yet.')).toBeVisible(),
    );
    expect(state.writes).toEqual([
      {
        key: 'PUT /api/v1/skills/s1',
        csrf: 'csrf-123',
        body: {
          name: 'Rust 2',
          description: 'systems',
          targetDescription: 'ship it',
          priority: 'LOW',
          status: 'ARCHIVED',
          revision: 4,
        },
      },
    ]);
    show(/^archived$/i);
    expect(button('Edit Rust 2')).toBeVisible();

    // Reactivating brings it back.
    fireEvent.click(button('Edit Rust 2'));
    choose(field('Save', 'Status'), /^active$/i);
    fireEvent.click(button('Save'));
    await waitFor(() => expect(queryButton('Edit Rust 2')).toBeNull());
    show(/^active$/i);
    expect(button('Edit Rust 2')).toBeVisible();
  });

  it('edits and pauses a competency, which its skill then marks', async () => {
    const state = await loaded(
      [skill('s1', 'Rust', { competencyIds: ['c1'] })],
      [competency('c1', 'Testing', { revision: 2 })],
    );
    fireEvent.click(button('Edit Testing'));
    choose(field('Save', 'Type'), /^mixed$/i);
    choose(field('Save', 'Status'), /^paused$/i);
    fireEvent.click(button('Save'));
    await waitFor(() =>
      expect(skillItem('Rust')).toHaveTextContent('(paused)'),
    );
    expect(queryButton('Edit Testing')).toBeNull();
    expect(state.writes).toEqual([
      {
        key: 'PUT /api/v1/competencies/c1',
        csrf: 'csrf-123',
        body: {
          name: 'Testing',
          description: '',
          type: 'MIXED',
          status: 'PAUSED',
          revision: 2,
        },
      },
    ]);
  });

  it('cancels without writing', async () => {
    const state = await loaded([skill('s1', 'Rust')]);
    fireEvent.click(button('Edit Rust'));
    type('Save', 'Name', 'Changed');
    fireEvent.click(button('Cancel'));
    expect(queryButton('Save')).toBeNull();
    expect(button('Edit Rust')).toBeVisible();
    expect(state.writes).toEqual([]);
  });

  it('keeps the input and the opened revision after a conflict', async () => {
    const state = await loaded([skill('s1', 'Rust')]);
    fireEvent.click(button('Edit Rust'));
    type('Save', 'Name', 'Mine');
    state.fail = 409;
    state.skills = [skill('s1', 'Theirs', { revision: 2 })];
    const reads = state.reads.length;
    fireEvent.click(button('Save'));
    expect(await screen.findByRole('alert')).toHaveTextContent(
      'Changed elsewhere. Cancel and edit again.',
    );
    await waitFor(() => expect(state.reads.length).toBeGreaterThan(reads));
    await waitFor(() => expect(button('Save')).toBeEnabled());
    expect(field('Save', 'Name')).toHaveValue('Mine');
    fireEvent.click(button('Save'));
    await waitFor(() => expect(state.writes).toHaveLength(2));
    expect(state.writes[1]?.body).toMatchObject({ revision: 1 });
  });
});

describe('memberships', () => {
  const data = () =>
    loaded(
      [skill('s1', 'Rust', { competencyIds: ['c1'] })],
      [
        competency('c1', 'Testing'),
        competency('c2', 'Lifetimes'),
        competency('c3', 'Retired', { status: 'ARCHIVED' }),
      ],
    );
  const picker = () => screen.getByLabelText('Competency for Rust');

  it('links only competencies that are neither linked nor archived', async () => {
    const state = await data();
    const options = within(picker()).getAllByRole('option');
    const texts = options.map((option) => option.textContent).join('|');
    expect(texts).toContain('Lifetimes');
    expect(texts).not.toContain('Testing');
    expect(texts).not.toContain('Retired');

    choose(picker(), /Lifetimes/);
    fireEvent.click(button('Link to Rust'));
    expect(await findButton('Remove Lifetimes from Rust')).toBeVisible();
    expect(competencyItem('Lifetimes')).toHaveTextContent(/In:.*Rust/);
    expect(state.writes).toEqual([
      {
        key: 'POST /api/v1/skills/s1/competencies',
        csrf: 'csrf-123',
        body: { competencyId: 'c2' },
      },
    ]);
  });

  it('says when the link already exists and reloads', async () => {
    const state = await data();
    state.fail = 409;
    const reads = state.reads.length;
    choose(picker(), /Lifetimes/);
    fireEvent.click(button('Link to Rust'));
    expect(await screen.findByRole('alert')).toHaveTextContent(
      'Already linked.',
    );
    await waitFor(() => expect(state.reads.length).toBeGreaterThan(reads));
  });

  it('removes a membership and keeps both items', async () => {
    const state = await data();
    fireEvent.click(button('Remove Testing from Rust'));
    await waitFor(() =>
      expect(queryButton('Remove Testing from Rust')).toBeNull(),
    );
    expect(competencyItem('Testing')).toHaveTextContent('Unassigned');
    expect(button('Edit Rust')).toBeVisible();
    expect(state.writes).toEqual([
      {
        key: 'DELETE /api/v1/skills/s1/competencies/c1',
        csrf: 'csrf-123',
        body: {},
      },
    ]);
  });
});

describe('keyboard and labels', () => {
  it('moves focus into the edit form and back again', async () => {
    await loaded([skill('s1', 'Rust')]);
    button('Edit Rust').focus();
    fireEvent.click(button('Edit Rust'));
    await waitFor(() => expect(field('Save', 'Name')).toHaveFocus());
    fireEvent.click(button('Cancel'));
    await waitFor(() => expect(button('Edit Rust')).toHaveFocus());
  });

  it('focuses the section heading when the saved item leaves the view', async () => {
    await loaded([], [competency('c1', 'Testing')]);
    fireEvent.click(button('Edit Testing'));
    choose(field('Save', 'Status'), /^archived$/i);
    fireEvent.click(button('Save'));
    await waitFor(() =>
      expect(
        screen.getByRole('heading', { name: 'Competencies' }),
      ).toHaveFocus(),
    );
  });

  it('keeps label ids unique with both edit forms open', async () => {
    await loaded([skill('s1', 'Rust')], [competency('c1', 'Testing')]);
    fireEvent.click(button('Edit Rust'));
    fireEvent.click(button('Edit Testing'));
    const ids = [...document.querySelectorAll('[id]')].map((node) => node.id);
    expect(new Set(ids).size).toBe(ids.length);
  });
});
