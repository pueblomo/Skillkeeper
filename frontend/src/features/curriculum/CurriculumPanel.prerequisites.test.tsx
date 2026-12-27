import {
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { Competency, Skill } from '../../shared/api/curriculum';
import { CurriculumPanel } from './CurriculumPanel';

// CH-42, requirements 14, 15, 17 and 18 (and 12: writes send the CSRF token).

const account = { userId: 'u1', username: 'alice', csrfToken: 'csrf-123' };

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
const rust: Skill = {
  id: 's1',
  name: 'Rust',
  description: '',
  targetDescription: '',
  priority: 'NORMAL',
  status: 'ACTIVE',
  revision: 1,
  competencyIds: [],
};

type Edge = {
  competencyId: string;
  prerequisiteId: string;
  requiredDimension: 'UNDERSTANDING' | 'APPLICATION' | null;
  recommendedLevel: number | null;
};
const edge = (
  competencyId: string,
  prerequisiteId: string,
  requiredDimension: Edge['requiredDimension'] = null,
  recommendedLevel: number | null = null,
): Edge => ({
  competencyId,
  prerequisiteId,
  requiredDimension,
  recommendedLevel,
});

type Sent = { key: string; csrf: string | null; body: unknown };

/** A small in-memory server. `refuse` answers every write with that status and code. */
function server(competencies: Competency[], edges: Edge[], revision: number) {
  const state = {
    competencies,
    graph: { revision, edges },
    writes: [] as Sent[],
    refuse: null as { status: number; error: string } | null,
  };
  vi.stubGlobal(
    'fetch',
    vi.fn<typeof fetch>().mockImplementation(async (input, init) => {
      const url = String(input);
      const method = init?.method ?? 'GET';
      if (method === 'GET') {
        if (url === '/api/v1/skills?status=ALL') return Response.json([rust]);
        if (url === '/api/v1/competencies?status=ALL')
          return Response.json(state.competencies);
        if (url === '/api/v1/graph') return Response.json(state.graph);
        throw new Error(`unexpected request: ${url}`);
      }
      const body: Record<string, unknown> = init?.body
        ? JSON.parse(String(init.body))
        : {};
      state.writes.push({
        key: `${method} ${url}`,
        csrf: new Headers(init?.headers).get('X-CSRF-Token'),
        // Unset and null mean the same to the API.
        body: Object.fromEntries(
          Object.entries(body).filter(([, value]) => value !== null),
        ),
      });
      if (state.refuse)
        return Response.json(
          { error: state.refuse.error },
          { status: state.refuse.status },
        );
      const [path = '', query] = url.split('?');
      const [, , , , id = '', , prerequisite] = path.split('/');
      const based = method === 'POST' ? body['graphRevision'] : query;
      const { revision: current, edges: old } = state.graph;
      if (based !== (method === 'POST' ? current : `revision=${current}`))
        return Response.json({ error: 'conflict' }, { status: 409 });
      state.graph = {
        revision: current + 1,
        edges:
          method === 'POST'
            ? [
                ...old,
                {
                  ...edge(id, String(body['prerequisiteId'])),
                  ...body,
                },
              ]
            : old.filter(
                (item) =>
                  item.competencyId !== id ||
                  item.prerequisiteId !== prerequisite,
              ),
      };
      return new Response(null, { status: 204 });
    }),
  );
  return state;
}

const button = (name: string) => screen.getByRole('button', { name });
const queryButton = (name: string) => screen.queryByRole('button', { name });
const heading = (name: string) =>
  screen.getByRole('heading', { level: 3, name });

function closest(element: HTMLElement, selector: string): HTMLElement {
  const found = element.closest<HTMLElement>(selector);
  if (!found) throw new Error(`no ${selector} around ${element.outerHTML}`);
  return found;
}
const item = (name: string) => closest(button(`Edit ${name}`), 'li');
const row = (first: string, name: string) =>
  closest(button(`Remove ${first} as prerequisite of ${name}`), 'li');

const first = (name: string) =>
  screen.getByLabelText(`Learn first for ${name}`);
const level = (name: string) =>
  screen.getByLabelText(`Recommended level for ${name}`);
const options = (select: HTMLElement) =>
  within(select)
    .getAllByRole('option')
    .map((option) => option.textContent);

/** Picks an option by its visible text. */
function choose(select: HTMLElement, name: string) {
  const option = within(select).getByRole<HTMLOptionElement>('option', {
    name,
  });
  fireEvent.change(select, { target: { value: option.value } });
}

/** Presses like a keyboard or mouse user: the button has the focus. */
function press(name: string) {
  button(name).focus();
  fireEvent.click(button(name));
}

async function loaded(
  competencies: Competency[],
  edges: Edge[] = [],
  revision = edges.length,
) {
  const state = server(competencies, edges, revision);
  render(<CurriculumPanel account={account} />);
  await screen.findByRole('button', { name: 'Add skill' });
  return state;
}

const three = () => [
  competency('c1', 'Testing'),
  competency('c2', 'Async'),
  competency('c3', 'Traits'),
];

beforeEach(() => {
  // React Flow uses both; jsdom has neither.
  vi.stubGlobal(
    'ResizeObserver',
    class {
      observe() {}
      unobserve() {}
      disconnect() {}
    },
  );
  Object.defineProperty(SVGElement.prototype, 'getBBox', {
    configurable: true,
    value: () => ({ x: 0, y: 0, width: 0, height: 0 }),
  });
});

describe('what to learn first', () => {
  it('lists prerequisites with dimension, level and status, and what each leads to', async () => {
    await loaded(
      [
        competency('c1', 'Async'),
        competency('c2', 'Traits'),
        competency('c3', 'Testing'),
        competency('c4', 'Lifetimes', 'PAUSED'),
        competency('c5', 'Retired', 'ARCHIVED'),
      ],
      [
        edge('c1', 'c3'),
        edge('c1', 'c2', 'UNDERSTANDING'),
        edge('c1', 'c4', 'APPLICATION', 3),
        edge('c1', 'c5'),
        edge('c2', 'c3'),
      ],
    );
    expect(item('Async')).toHaveTextContent('Learn first:');
    expect(item('Async')).not.toHaveTextContent('Leads to:');
    expect(row('Testing', 'Async')).toHaveTextContent(/^Testing\s*Remove$/);
    expect(row('Traits', 'Async')).toHaveTextContent(
      /^Traits · Understanding\s*Remove$/,
    );
    expect(row('Lifetimes', 'Async')).toHaveTextContent(
      /^Lifetimes · Application, level 3 \(paused\)\s*Remove$/,
    );
    expect(row('Retired', 'Async')).toHaveTextContent(
      /^Retired \(archived\)\s*Remove$/,
    );
    expect(item('Testing')).toHaveTextContent('Leads to: Async, Traits');
    expect(item('Testing')).not.toHaveTextContent('Learn first:');
  });

  it('skips an edge whose competency is not in the list', async () => {
    await loaded(three(), [edge('c1', 'gone'), edge('gone', 'c1')]);
    expect(item('Testing')).not.toHaveTextContent('Learn first:');
    expect(item('Testing')).not.toHaveTextContent('Leads to:');
  });

  it.each<[string, unknown]>([
    ['no graph', []],
    ['no revision', { edges: [] }],
    [
      'an unknown dimension',
      {
        revision: 1,
        edges: [{ ...edge('c1', 'c2'), requiredDimension: 'RETENTION' }],
      },
    ],
    [
      'a level that is no number',
      {
        revision: 1,
        edges: [
          { ...edge('c1', 'c2', 'APPLICATION'), recommendedLevel: 'high' },
        ],
      },
    ],
  ])('counts %s in the answer as a failed load', async (_label, graph) => {
    const state = server(three(), [], 0);
    Object.assign(state, { graph });
    render(<CurriculumPanel account={account} />);
    expect(await screen.findByRole('alert')).toHaveTextContent(
      'Could not load your skills.',
    );
  });

  it('locks nothing', async () => {
    server(three(), [edge('c1', 'c2'), edge('c2', 'c3')], 2);
    render(
      <CurriculumPanel account={account}>
        {(all) => <p>Child sees {all.map(({ name }) => name).join(' ')}</p>}
      </CurriculumPanel>,
    );
    const child = await screen.findByText('Child sees Testing Async Traits');
    for (const control of screen.getAllByRole('button'))
      expect(control).toBeEnabled();
    const advice = screen.getByText(
      'Prerequisites are recommendations. You can practise anything at any time.',
    );
    expect(advice).toBeVisible();
    // The card comes after the competencies, the child stays last.
    const card = screen.getByRole('heading', { name: 'Prerequisite graph' });
    const following = Node.DOCUMENT_POSITION_FOLLOWING;
    expect(
      heading('Traits').compareDocumentPosition(card) & following,
    ).toBeTruthy();
    expect(card.compareDocumentPosition(child) & following).toBeTruthy();
  });
});

describe('adding a prerequisite', () => {
  it('offers other competencies that are neither listed nor archived', async () => {
    await loaded(
      [
        ...three(),
        competency('c4', 'Lifetimes', 'PAUSED'),
        competency('c5', 'Retired', 'ARCHIVED'),
      ],
      [edge('c1', 'c2')],
    );
    expect(first('Testing')).toBeRequired();
    expect(options(first('Testing'))).toEqual([
      'Choose a competency',
      'Traits',
      expect.stringMatching(/^Lifetimes/),
    ]);
    // The other direction is offered; the server explains the loop.
    expect(options(first('Async'))).toContain('Testing');
  });

  it('shows no form when nothing is left to offer', async () => {
    await loaded(
      [competency('c1', 'Testing'), competency('c2', 'Async')],
      [edge('c1', 'c2')],
    );
    expect(queryButton('Add prerequisite to Testing')).toBeNull();
    expect(screen.queryByLabelText('Learn first for Testing')).toBeNull();
    expect(button('Add prerequisite to Async')).toBeVisible();
  });

  it('offers a level only together with a dimension', async () => {
    await loaded(three());
    const names = [
      'level 1 (Novice)',
      'level 2 (Apprentice)',
      'level 3 (Practitioner)',
      'level 4 (Advanced)',
      'level 5 (Master)',
    ];
    expect(options(level('Testing'))).toEqual([
      'No specific level',
      'Understanding, any level',
      ...names.map((name) => `Understanding, ${name}`),
      'Application, any level',
      ...names.map((name) => `Application, ${name}`),
    ]);
    expect(level('Testing')).toHaveDisplayValue('No specific level');
  });

  it.each<[string, object, string]>([
    ['No specific level', {}, 'Async'],
    [
      'Understanding, any level',
      { requiredDimension: 'UNDERSTANDING' },
      'Async · Understanding',
    ],
    [
      'Application, level 4 (Advanced)',
      { requiredDimension: 'APPLICATION', recommendedLevel: 4 },
      'Async · Application, level 4',
    ],
  ])(
    'sends "%s" with the loaded revision',
    async (choice, recommendation, text) => {
      const state = await loaded(three(), [], 7);
      choose(first('Testing'), 'Async');
      choose(level('Testing'), choice);
      press('Add prerequisite to Testing');
      await screen.findByRole('button', {
        name: 'Remove Async as prerequisite of Testing',
      });
      expect(row('Async', 'Testing')).toHaveTextContent(text);
      expect(item('Async')).toHaveTextContent('Leads to: Testing');
      expect(state.writes).toEqual([
        {
          key: 'POST /api/v1/competencies/c1/prerequisites',
          csrf: 'csrf-123',
          body: { prerequisiteId: 'c2', graphRevision: 7, ...recommendation },
        },
      ]);
      // Ready for the next one.
      await waitFor(() =>
        expect(first('Testing')).toHaveDisplayValue('Choose a competency'),
      );
      expect(level('Testing')).toHaveDisplayValue('No specific level');
      expect(screen.queryByRole('alert')).toBeNull();
    },
  );

  it.each<[number, string, string]>([
    [409, 'cycle', 'That would create a loop. Nothing was added.'],
    [409, 'duplicate', 'Already a prerequisite.'],
    [
      409,
      'conflict',
      'The graph changed elsewhere and was reloaded. Try again.',
    ],
    [401, 'unauthenticated', 'Your session ended. Reload the page to sign in.'],
    [500, 'internal', 'Something went wrong. Try again.'],
  ])('explains a refusal: %i %s', async (status, error, message) => {
    const state = await loaded(three());
    state.refuse = { status, error };
    choose(first('Testing'), 'Async');
    press('Add prerequisite to Testing');
    const alert = await screen.findByRole('alert');
    expect(alert).toHaveTextContent(message);
    expect(item('Testing')).toContainElement(alert);
  });

  it('reloads after a conflict, keeps the choice and succeeds on the next press', async () => {
    const state = await loaded(three());
    state.graph = { revision: 5, edges: [edge('c3', 'c2')] };
    choose(first('Testing'), 'Async');
    choose(level('Testing'), 'Understanding, level 2 (Apprentice)');
    press('Add prerequisite to Testing');
    expect(await screen.findByRole('alert')).toHaveTextContent(
      'The graph changed elsewhere and was reloaded. Try again.',
    );
    await waitFor(() =>
      expect(button('Add prerequisite to Testing')).toBeEnabled(),
    );
    expect(row('Async', 'Traits')).toBeVisible();
    expect(first('Testing')).toHaveDisplayValue('Async');
    expect(level('Testing')).toHaveDisplayValue(
      'Understanding, level 2 (Apprentice)',
    );

    press('Add prerequisite to Testing');
    await screen.findByRole('button', {
      name: 'Remove Async as prerequisite of Testing',
    });
    expect(screen.queryByRole('alert')).toBeNull();
    expect(state.writes.map(({ body }) => body)).toEqual(
      [0, 5].map((graphRevision) => ({
        prerequisiteId: 'c2',
        graphRevision,
        requiredDimension: 'UNDERSTANDING',
        recommendedLevel: 2,
      })),
    );
  });

  it('still explains a duplicate when the reload leaves nothing to offer', async () => {
    const state = await loaded([
      competency('c1', 'Testing'),
      competency('c2', 'Async'),
    ]);
    state.graph = { revision: 1, edges: [edge('c1', 'c2')] };
    state.refuse = { status: 409, error: 'duplicate' };
    choose(first('Testing'), 'Async');
    press('Add prerequisite to Testing');
    await waitFor(() =>
      expect(queryButton('Add prerequisite to Testing')).toBeNull(),
    );
    expect(screen.getByRole('alert')).toHaveTextContent(
      'Already a prerequisite.',
    );
    expect(row('Async', 'Testing')).toBeVisible();
  });

  it('leaves the message of the link form as it is', async () => {
    const state = await loaded(three());
    state.refuse = { status: 409, error: 'duplicate' };
    choose(screen.getByLabelText('Competency for Rust'), 'Testing');
    press('Link to Rust');
    expect(await screen.findByRole('alert')).toHaveTextContent(
      'Already linked.',
    );
  });
});

describe('removing a prerequisite', () => {
  it('sends the loaded revision and keeps both competencies', async () => {
    const state = await loaded(three(), [edge('c1', 'c2')], 4);
    press('Remove Async as prerequisite of Testing');
    await waitFor(() =>
      expect(queryButton('Remove Async as prerequisite of Testing')).toBeNull(),
    );
    expect(state.writes).toEqual([
      {
        key: 'DELETE /api/v1/competencies/c1/prerequisites/c2?revision=4',
        csrf: 'csrf-123',
        body: {},
      },
    ]);
    expect(item('Testing')).not.toHaveTextContent('Learn first:');
    expect(item('Async')).not.toHaveTextContent('Leads to:');
    expect(options(first('Testing'))).toContain('Async');
  });

  it('counts an edge that is already gone as removed', async () => {
    const state = await loaded(three(), [edge('c1', 'c2')]);
    state.graph = { revision: 2, edges: [] };
    state.refuse = { status: 404, error: 'not_found' };
    press('Remove Async as prerequisite of Testing');
    await waitFor(() =>
      expect(queryButton('Remove Async as prerequisite of Testing')).toBeNull(),
    );
    await waitFor(() => expect(button('Edit Testing')).toBeEnabled());
    expect(screen.queryByRole('alert')).toBeNull();
  });

  it('works on the second press after a conflict', async () => {
    const state = await loaded(three(), [edge('c1', 'c2')]);
    state.graph = { ...state.graph, revision: 8 };
    const name = 'Remove Async as prerequisite of Testing';
    press(name);
    const alert = await screen.findByRole('alert');
    expect(alert).toHaveTextContent(
      'The graph changed elsewhere and was reloaded. Try again.',
    );
    expect(item('Testing')).toContainElement(alert);
    await waitFor(() => expect(button(name)).toBeEnabled());
    press(name);
    await waitFor(() => expect(queryButton(name)).toBeNull());
    expect(state.writes.map(({ key }) => key.split('?')[1])).toEqual([
      'revision=1',
      'revision=8',
    ]);
  });
});

describe('keyboard focus', () => {
  it('goes to the competency after Remove', async () => {
    await loaded(three(), [edge('c1', 'c2')]);
    press('Remove Async as prerequisite of Testing');
    await waitFor(() => expect(heading('Testing')).toHaveFocus());
  });

  it('goes to the competency when the last choice was added', async () => {
    await loaded([competency('c1', 'Testing'), competency('c2', 'Async')]);
    choose(first('Testing'), 'Async');
    press('Add prerequisite to Testing');
    await waitFor(() => expect(heading('Testing')).toHaveFocus());
  });

  it('stays on Add while there is more to choose', async () => {
    await loaded(three());
    choose(first('Testing'), 'Async');
    press('Add prerequisite to Testing');
    await screen.findByRole('button', {
      name: 'Remove Async as prerequisite of Testing',
    });
    await waitFor(() =>
      expect(button('Add prerequisite to Testing')).toBeEnabled(),
    );
    expect(button('Add prerequisite to Testing')).toHaveFocus();
  });

  it('keeps ids unique', async () => {
    await loaded(three(), [edge('c1', 'c2')]);
    const ids = [...document.querySelectorAll('[id]')].map((node) => node.id);
    expect(new Set(ids).size).toBe(ids.length);
  });
});

describe('graph card', () => {
  const card = () =>
    within(screen.getByRole('region', { name: 'Prerequisite graph' }));

  it('has no button without edges', async () => {
    await loaded(three());
    expect(card().getByText('No prerequisites yet.')).toBeVisible();
    expect(card().queryByRole('button')).toBeNull();
  });

  // Requirement 16
  it('shows and hides the graph on request', async () => {
    await loaded(three(), [edge('c1', 'c2')]);
    expect(card().queryByText('No prerequisites yet.')).toBeNull();
    expect(card().queryByText('Async')).toBeNull();
    const show = card().getByRole('button', { name: 'Show graph' });
    expect(show).toHaveAttribute('aria-expanded', 'false');
    fireEvent.click(show);
    expect(await card().findByText('Async')).toBeInTheDocument();
    expect(card().getByText('Testing')).toBeInTheDocument();
    expect(card().queryByText('Traits')).toBeNull();
    const hide = card().getByRole('button', { name: 'Hide graph' });
    expect(hide).toHaveAttribute('aria-expanded', 'true');
    fireEvent.click(hide);
    expect(card().queryByText('Async')).toBeNull();
    expect(card().getByRole('button', { name: 'Show graph' })).toBeVisible();
  });
});
