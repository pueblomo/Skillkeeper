import {
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { App } from './App';

// CH-34 requirements 1-4, 14-18 and 20-23 through the whole page, against a stubbed server.

const note = (id: string, title: string, fields: object = {}) => ({
  id,
  kind: 'NOTE',
  title,
  source: '',
  body: `Body of ${title}`,
  status: 'INBOX',
  revision: 1,
  createdAt: 1_800_000_000,
  updatedAt: 1_800_000_000,
  tags: [],
  competencyIds: [],
  fileCount: 0,
  ...fields,
});

const competency = (id: string, name: string, status = 'ACTIVE') => ({
  id,
  name,
  description: '',
  type: 'KNOWLEDGE',
  status,
  revision: 1,
});

type Sent = {
  method: string;
  url: string;
  csrf: string | null;
  body: unknown;
};

function stubServer(items: object[] = [], signedIn = true) {
  const state = {
    items,
    competencies: [competency('c1', 'Testing'), competency('c2', 'Ownership')],
    writes: [] as Sent[],
    reads: [] as string[],
    /** The status of every refused write. */
    fail: null as number | null,
    failLoad: false,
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
      const method = init?.method ?? 'GET';
      if (method !== 'GET') {
        const json = typeof init?.body === 'string';
        const body: unknown = json ? JSON.parse(String(init?.body)) : null;
        const csrf = new Headers(init?.headers).get('X-CSRF-Token');
        state.writes.push({ method, url, csrf, body });
        if (state.fail !== null)
          return Response.json({ error: 'refused' }, { status: state.fail });
        if (method === 'PUT') return new Response(null, { status: 204 });
        if (url === '/api/v1/knowledge')
          state.items = [note('new', 'Captured', Object(body)), ...state.items];
        return Response.json({ id: 'new' }, { status: 201 });
      }
      state.reads.push(url);
      if (url === '/api/v1/knowledge')
        return state.failLoad
          ? Response.json({ error: 'internal' }, { status: 500 })
          : Response.json(state.items);
      if (url.endsWith('/files'))
        return Response.json({
          maxBytes: 1024,
          extensions: ['txt'],
          items: [
            {
              id: 'f1',
              name: 'old.txt',
              mediaType: 'text/plain; charset=utf-8',
              byteSize: 9,
              createdAt: 1_800_000_000,
            },
          ],
        });
      if (url === '/api/v1/competencies')
        return Response.json(state.competencies);
      if (url === '/api/v1/graph')
        return Response.json({ revision: 0, edges: [] });
      return Response.json([]);
    }),
  );
  return state;
}

/** The Knowledge section, once its list has loaded. */
async function knowledge() {
  const region = await screen.findByRole('region', { name: 'Knowledge' });
  await waitFor(() =>
    expect(
      within(region).queryByText('Loading your material…'),
    ).not.toBeInTheDocument(),
  );
  return within(region);
}

type Scope = Awaited<ReturnType<typeof knowledge>>;

function captureForm() {
  const form = document.getElementById('quick-capture');
  expect(form).toBeInstanceOf(HTMLElement);
  return within(form ?? document.body);
}

const type = (scope: Scope, label: string, value: string) =>
  fireEvent.change(scope.getByLabelText(label), { target: { value } });

/** Chooses the option of a select by its visible name. */
function choose(scope: Scope, label: string, option: string) {
  const select = scope.getByLabelText(label);
  const found = within(select).getByRole('option', { name: option });
  fireEvent.change(select, {
    target: { value: found.getAttribute('value') },
  });
}

const titled = (scope: Scope, name: string) =>
  scope.queryByRole('heading', { level: 3, name });

/** Opens an item and returns its disclosure. */
function open(scope: Scope, name: string) {
  const heading = scope.getByRole('heading', { level: 3, name });
  fireEvent.click(heading);
  const details = heading.closest('details');
  expect(details).toBeInstanceOf(HTMLDetailsElement);
  return details ?? document.body;
}

function editForm(scope: Scope) {
  const heading = scope.getByRole('heading', { name: 'Edit item' });
  const form = heading.closest('form');
  expect(form).toBeInstanceOf(HTMLFormElement);
  return within(form ?? document.body);
}

// Requirements 20 and 21
it('sits above the practice session with a link to the capture form', async () => {
  stubServer();
  const { unmount } = render(<App />);
  const panel = await knowledge();
  await screen.findByRole('region', { name: 'Practice session' });
  const headings = screen
    .getAllByRole('heading', { level: 2 })
    .map((heading) => heading.textContent);
  expect(headings.slice(-3)).toEqual([
    'Knowledge',
    'Practice session',
    'Exercises',
  ]);
  expect(screen.getByRole('link', { name: 'Quick capture' })).toHaveAttribute(
    'href',
    '#quick-capture',
  );
  expect(document.getElementById('quick-capture')).toHaveAttribute(
    'tabindex',
    '-1',
  );
  expect(
    panel.getByText('Nothing captured yet. Use Quick capture above.'),
  ).toBeVisible();
  unmount();

  stubServer([], false);
  render(<App />);
  expect(await screen.findByRole('button', { name: 'Sign in' })).toBeVisible();
  expect(screen.queryByRole('heading', { name: 'Knowledge' })).toBeNull();
  expect(screen.queryByRole('link', { name: 'Quick capture' })).toBeNull();
});

// Requirements 1, 2 and 7
it('captures a link with the typed fields only', async () => {
  const state = stubServer();
  render(<App />);
  const panel = await knowledge();
  const form = captureForm();
  expect(form.getByLabelText('Kind')).toHaveValue('LINK');
  expect(form.getByLabelText('Title')).not.toBeRequired();
  expect(form.getByLabelText('URL')).toHaveAttribute('type', 'text');
  expect(form.queryByLabelText('Status')).toBeNull();
  expect(form.queryByRole('checkbox')).toBeNull();

  type(form, 'Title', 'A post');
  type(form, 'URL', 'https://example.com/post');
  type(form, 'Note', 'Read it');
  fireEvent.click(form.getByRole('button', { name: 'Capture' }));

  expect(
    await panel.findByRole('heading', { level: 3, name: 'A post' }),
  ).toBeInTheDocument();
  expect(state.writes).toEqual([
    {
      method: 'POST',
      url: '/api/v1/knowledge',
      csrf: 'csrf-123',
      body: {
        kind: 'LINK',
        title: 'A post',
        source: 'https://example.com/post',
        body: 'Read it',
      },
    },
  ]);
  await waitFor(() => expect(form.getByLabelText('Title')).toHaveValue(''));
  expect(form.getByLabelText('URL')).toHaveValue('');
});

// Requirements 1, 7 and 8
it('offers the fields of each kind and does not send a hidden URL', async () => {
  const state = stubServer();
  render(<App />);
  await knowledge();
  const form = captureForm();
  type(form, 'URL', 'https://example.com/hidden');

  choose(form, 'Kind', 'Book');
  expect(form.getByLabelText('Title')).toBeRequired();
  expect(form.getByLabelText('Book reference')).toBeInTheDocument();
  expect(form.queryByLabelText('URL')).toBeNull();

  choose(form, 'Kind', 'Question');
  expect(form.getByLabelText('Question')).toBeInTheDocument();
  expect(form.queryByLabelText('Book reference')).toBeNull();

  choose(form, 'Kind', 'Note');
  expect(form.getByLabelText('Title')).toBeRequired();
  type(form, 'Title', 'Idea');
  type(form, 'Note', 'Try it');
  fireEvent.click(form.getByRole('button', { name: 'Capture' }));
  await waitFor(() => expect(state.writes).toHaveLength(1));
  expect(state.writes[0]?.body).toMatchObject({
    kind: 'NOTE',
    title: 'Idea',
    body: 'Try it',
  });
  expect(JSON.stringify(state.writes[0]?.body)).not.toContain('hidden');
});

it('keeps the typed text when capture fails', async () => {
  const state = stubServer();
  render(<App />);
  await knowledge();
  const form = captureForm();
  type(form, 'URL', 'ftp://example.com');
  type(form, 'Note', 'Keep me');

  for (const [status, message] of [
    [400, 'Check the title, URL, text length and tags.'],
    [
      401,
      'Your session ended. Copy your text, then reload the page to sign in.',
    ],
  ] as const) {
    state.fail = status;
    const button = form.getByRole('button', { name: 'Capture' });
    await waitFor(() => expect(button).toBeEnabled());
    fireEvent.click(button);
    expect(await screen.findByText(message)).toHaveAttribute('role', 'alert');
    expect(form.getByLabelText('URL')).toHaveValue('ftp://example.com');
    expect(form.getByLabelText('Note')).toHaveValue('Keep me');
  }
});

// Requirements 3, 4, 9 and 10
it('edits status, tags and competencies from the revision it opened', async () => {
  const state = stubServer([
    note('k1', 'Draft', {
      kind: 'LINK',
      source: 'https://example.com/a',
      revision: 7,
      tags: ['old'],
      competencyIds: ['c1', 'elsewhere'],
    }),
  ]);
  render(<App />);
  const panel = await knowledge();
  fireEvent.click(panel.getByRole('button', { name: 'Edit Draft' }));
  const form = editForm(panel);
  expect(form.getByLabelText('Title')).toHaveFocus();
  expect(form.getByLabelText('Tags (comma separated)')).toHaveValue('old');
  expect(form.getByRole('checkbox', { name: 'Testing' })).toBeChecked();

  type(form, 'Title', 'Sorted');
  type(form, 'URL', 'https://example.com/b');
  type(form, 'Note', 'Done');
  choose(form, 'Status', 'In progress');
  type(form, 'Tags (comma separated)', ' rust , testing,rust, ');
  fireEvent.click(form.getByRole('checkbox', { name: 'Ownership' }));
  fireEvent.click(form.getByRole('button', { name: 'Save' }));

  await waitFor(() =>
    expect(
      panel.queryByRole('heading', { name: 'Edit item' }),
    ).not.toBeInTheDocument(),
  );
  expect(state.writes).toEqual([
    {
      method: 'PUT',
      url: '/api/v1/knowledge/k1',
      csrf: 'csrf-123',
      body: {
        title: 'Sorted',
        source: 'https://example.com/b',
        body: 'Done',
        status: 'IN_PROGRESS',
        tags: ['rust', 'testing'],
        competencyIds: expect.arrayContaining(['c1', 'c2', 'elsewhere']),
        revision: 7,
      },
    },
  ]);
  expect(state.writes[0]?.body).toHaveProperty('competencyIds.length', 3);
});

// Requirement 4
it('keeps the edit of a note open after a conflict', async () => {
  const state = stubServer([note('k1', 'Draft')]);
  state.fail = 409;
  render(<App />);
  const panel = await knowledge();
  fireEvent.click(panel.getByRole('button', { name: 'Edit Draft' }));
  type(editForm(panel), 'Title', 'Draft');
  const save = panel.getByRole('button', { name: 'Save' });
  fireEvent.click(save);
  expect(
    await panel.findByText('Changed elsewhere. Cancel and edit again.'),
  ).toHaveAttribute('role', 'alert');
  expect(panel.getByRole('heading', { name: 'Edit item' })).toBeVisible();
  expect(state.writes[0]?.body).toMatchObject({ source: '', revision: 1 });

  await waitFor(() => expect(save).toBeEnabled());
  fireEvent.click(panel.getByRole('button', { name: 'Cancel' }));
  expect(panel.queryByRole('heading', { name: 'Edit item' })).toBeNull();
});

// Requirement 22
it('filters by status, tag and competency', async () => {
  stubServer([
    note('k1', 'Alpha', { tags: ['rust'], competencyIds: ['c1'] }),
    note('k2', 'Beta'),
    note('k3', 'Gamma', { status: 'SAVED', competencyIds: ['c2'] }),
  ]);
  render(<App />);
  const panel = await knowledge();
  const filters = within(panel.getByRole('group', { name: 'Filter material' }));
  const shown = () =>
    ['Alpha', 'Beta', 'Gamma'].filter((name) => titled(panel, name));

  expect(shown()).toEqual(['Alpha', 'Beta']);
  choose(filters, 'Status', 'Saved');
  expect(shown()).toEqual(['Gamma']);
  choose(filters, 'Status', 'All');
  expect(shown()).toEqual(['Alpha', 'Beta', 'Gamma']);
  choose(filters, 'Tag', 'rust');
  expect(shown()).toEqual(['Alpha']);
  choose(filters, 'Tag', 'Any');
  choose(filters, 'Competency', 'Ownership');
  expect(shown()).toEqual(['Gamma']);
  choose(filters, 'Status', 'Archived');
  expect(shown()).toEqual([]);
  expect(panel.getByText('No material matches these filters.')).toBeVisible();

  // The item being edited stays listed.
  choose(filters, 'Status', 'All');
  choose(filters, 'Competency', 'Any');
  fireEvent.click(panel.getByRole('button', { name: 'Edit Beta' }));
  choose(filters, 'Status', 'Saved');
  expect(panel.getByRole('heading', { name: 'Edit item' })).toBeVisible();
});

// Requirements 15, 16 and 17
it('shows hostile text as text and loads nothing', async () => {
  const body = [
    '<script>alert(1)</script>',
    '',
    '<img src=x onerror=alert(2)>',
    '',
    '<iframe src="https://evil.example/frame"></iframe>',
    '',
    '![x](https://evil.example/a.png)',
    '',
    '[y](javascript:alert(3))',
    '',
    '[z](data:text/html,hi)',
  ].join('\n');
  stubServer([note('k1', 'Hostile', { body })]);
  render(<App />);
  const panel = await knowledge();
  const item = open(panel, 'Hostile');

  for (const raw of [
    '<script>alert(1)</script>',
    '<img src=x onerror=alert(2)>',
    '<iframe src="https://evil.example/frame"></iframe>',
    '[y](javascript:alert(3))',
    '[z](data:text/html,hi)',
  ])
    expect(item).toHaveTextContent(raw);
  expect(
    document.querySelectorAll(
      'main img, main iframe, main script, main link, main video, main audio, main object, main embed',
    ),
  ).toHaveLength(0);
  const links = [...item.querySelectorAll('a')];
  expect(links.map((link) => link.getAttribute('href'))).toEqual([
    'https://evil.example/a.png',
  ]);
  expect(links[0]).toHaveTextContent('x');
  expect(links[0]).toHaveAttribute('target', '_blank');
  expect(links[0]).toHaveAttribute('rel', 'noopener noreferrer');
  expect(item).toHaveTextContent('!x');
});

// Requirements 17, 18 and 19
it('renders the Markdown subset', async () => {
  const body = [
    '# Big heading',
    '',
    'first line',
    'second line',
    '',
    '- dash one',
    '- dash two',
    '',
    '* star one',
    '',
    '1. step one',
    '2. step two',
    '',
    '```',
    'let **x** = <b>1</b>;',
    '```',
    '',
    'Use `cargo test` with **strong words** and *soft words*.',
    '',
    '[the docs](https://example.com/docs) or http://example.org/bare',
    '',
    'Keep 2*3*4 and a**b**c as typed.',
    '',
    '| not | a table |',
  ].join('\n');
  stubServer([note('k1', 'Formatted', { body })]);
  render(<App />);
  const panel = await knowledge();
  const item = open(panel, 'Formatted');
  const view = within(item);

  expect(view.getByRole('heading', { name: 'Big heading' }).tagName).toMatch(
    /^H[4-6]$/,
  );
  const paragraph = view.getByText(/first line/);
  expect(paragraph.tagName).toBe('P');
  expect(paragraph).toHaveTextContent('second line');
  for (const [text, list] of [
    ['dash one', 'UL'],
    ['dash two', 'UL'],
    ['star one', 'UL'],
    ['step one', 'OL'],
    ['step two', 'OL'],
  ] as const) {
    const entry = view.getByText(text);
    expect(entry.tagName).toBe('LI');
    expect(entry.parentElement?.tagName).toBe(list);
  }
  expect(item.querySelector('pre')).toHaveTextContent('let **x** = <b>1</b>;');
  expect(view.getByText('cargo test').tagName).toBe('CODE');
  expect(view.getByText('strong words').tagName).toBe('STRONG');
  expect(view.getByText('soft words').tagName).toBe('EM');
  expect(view.getByRole('link', { name: 'the docs' })).toHaveAttribute(
    'href',
    'https://example.com/docs',
  );
  const bare = view.getByRole('link', { name: 'http://example.org/bare' });
  expect(bare).toHaveAttribute('href', 'http://example.org/bare');
  expect(bare).toHaveAttribute('target', '_blank');
  expect(bare).toHaveAttribute('rel', 'noopener noreferrer');
  expect(item).toHaveTextContent('Keep 2*3*4 and a**b**c as typed.');
  expect(item).toHaveTextContent('| not | a table |');
  expect(item.querySelectorAll('strong, em')).toHaveLength(2);
  expect(item.querySelector('b')).toBeNull();
});

// Requirement 17
it('links only http sources', async () => {
  stubServer([
    note('k1', 'Good', { kind: 'LINK', source: 'HTTPS://example.com/ok' }),
    note('k2', 'Bad', { kind: 'LINK', source: 'javascript:alert(1)' }),
    note('k3', 'Shelf', { kind: 'BOOK', source: 'https://example.com/book' }),
  ]);
  render(<App />);
  const panel = await knowledge();

  const good = within(open(panel, 'Good')).getByRole('link');
  expect(good).toHaveAttribute('href', 'HTTPS://example.com/ok');
  expect(good).toHaveAttribute('target', '_blank');
  expect(good).toHaveAttribute('rel', 'noopener noreferrer');
  const bad = open(panel, 'Bad');
  expect(bad).toHaveTextContent('javascript:alert(1)');
  expect(bad.querySelector('a')).toBeNull();
  const book = open(panel, 'Shelf');
  expect(book).toHaveTextContent('https://example.com/book');
  expect(book.querySelector('a')).toBeNull();
});

// Requirement 14
it('lists and uploads the files of an item', async () => {
  const state = stubServer([note('k1', 'Draft', { fileCount: 1 })]);
  render(<App />);
  const panel = await knowledge();
  fireEvent.click(panel.getByText('Files (1)'));
  expect(await panel.findByRole('link', { name: 'old.txt' })).toHaveAttribute(
    'href',
    '/api/v1/attachments/f1',
  );
  expect(state.reads).toContain('/api/v1/knowledge/k1/files');

  state.fail = 404;
  fireEvent.change(panel.getByLabelText('Add a file'), {
    target: { files: [new File(['hi'], 'a.txt')] },
  });
  const upload = panel.getByRole('button', { name: 'Upload' });
  const form = upload.closest('form');
  expect(form).toBeInstanceOf(HTMLFormElement);
  fireEvent.submit(form ?? document.body);
  expect(await panel.findByText('This item no longer exists.')).toHaveAttribute(
    'role',
    'alert',
  );
  expect(state.writes[0]).toMatchObject({
    method: 'POST',
    url: '/api/v1/knowledge/k1/files/a.txt',
    csrf: 'csrf-123',
  });
});

it('retries a failed load', async () => {
  const state = stubServer([note('k1', 'Draft')]);
  state.failLoad = true;
  render(<App />);
  const panel = await knowledge();
  expect(
    await panel.findByText('Could not load your material.'),
  ).toHaveAttribute('role', 'alert');
  state.failLoad = false;
  fireEvent.click(
    panel.getByRole('button', { name: 'Retry loading material' }),
  );
  expect(
    await panel.findByRole('heading', { level: 3, name: 'Draft' }),
  ).toBeInTheDocument();
});

/** The list entry of a competency. */
async function competencyEntry(name: string) {
  const toggle = await screen.findByRole('button', {
    name: `Mastery of ${name}`,
  });
  const entry = toggle.closest('li');
  expect(entry).toBeInstanceOf(HTMLLIElement);
  return entry ?? document.body;
}

/** Clicks the "Material" summary, which opens or closes it. */
function toggleMaterial(entry: HTMLElement) {
  fireEvent.click(within(entry).getByText('Material'));
}

// Requirement 23
it('lists the material of a competency when opened', async () => {
  const state = stubServer();
  render(<App />);
  await knowledge();
  const entry = await competencyEntry('Testing');
  const view = within(entry);
  expect(view.getByText('Material').closest('details')).not.toHaveAttribute(
    'open',
  );

  // Added after the page loaded: it shows because opening loads.
  state.items = [
    note('k1', 'Old link', {
      kind: 'LINK',
      source: 'https://example.com/old',
      status: 'ARCHIVED',
      competencyIds: ['c1'],
    }),
    note('k2', 'Elsewhere', { competencyIds: ['c2'] }),
  ];
  toggleMaterial(entry);
  expect(await view.findByText('Old link')).toBeInTheDocument();
  expect(view.getByText('Link · Archived')).toBeInTheDocument();
  expect(view.getByText('Body of Old link')).toBeInTheDocument();
  expect(
    view.getByRole('link', { name: 'https://example.com/old' }),
  ).toHaveAttribute('target', '_blank');
  expect(view.queryByText('Elsewhere')).toBeNull();

  toggleMaterial(entry);
  await waitFor(() =>
    expect(view.queryByText('Old link')).not.toBeInTheDocument(),
  );
  state.items = [];
  toggleMaterial(entry);
  expect(await view.findByText('No linked material.')).toBeInTheDocument();
});

// Requirement 23: an archived competency keeps its material.
it('lists the material of an archived competency and retries', async () => {
  const state = stubServer([note('k1', 'Kept', { competencyIds: ['c3'] })]);
  state.competencies = [competency('c3', 'Retired', 'ARCHIVED')];
  render(<App />);
  await knowledge();
  fireEvent.change(await screen.findByLabelText('Show'), {
    target: { value: 'ARCHIVED' },
  });
  const entry = await competencyEntry('Retired');
  const view = within(entry);
  state.failLoad = true;
  toggleMaterial(entry);
  const retry = await view.findByRole('button', {
    name: 'Retry loading material',
  });
  expect(view.getByRole('alert')).toBeVisible();
  state.failLoad = false;
  await waitFor(() => expect(retry).toBeEnabled());
  fireEvent.click(retry);
  expect(await view.findByText('Kept')).toBeInTheDocument();
});
