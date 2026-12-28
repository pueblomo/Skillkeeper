import {
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { SessionPanel } from './SessionPanel';

// CH-39 requirements 18 to 20.

const account = { userId: 'u1', username: 'alice', csrfToken: 'csrf-123' };

const session = (id: string, extra: object = {}) => ({
  id,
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
  ...extra,
});
const ended = (id: string, extra: object = {}) =>
  session(id, {
    status: 'COMPLETED',
    endedAt: 1_800_001_500,
    durationMinutes: 25,
    ...extra,
  });

type Item = {
  id: string;
  name: string;
  mediaType: string;
  byteSize: number;
  createdAt: number;
};
const item = (id: string, name: string, byteSize = 348_160): Item => ({
  id,
  name,
  mediaType: 'image/png',
  byteSize,
  createdAt: 1_800_000_100,
});

const MAX_BYTES = 25 * 1024 * 1024;
type Sent = {
  method: string;
  url: string;
  csrf: string | null;
  body: BodyInit | null;
};

/**
 * A small in-memory server. `fail` answers evidence writes with that status (0: offline), `load`
 * answers evidence reads. `gate` holds evidence requests back until it resolves.
 */
function server(
  sessions: { id: string; status: string }[],
  files: Record<string, Item[]> = {},
) {
  const state = {
    sessions,
    files,
    writes: [] as Sent[],
    evidenceReads: [] as string[],
    fail: null as number | null,
    load: null as (() => Response) | null,
    gate: null as Promise<void> | null,
  };
  const mock = vi.fn<typeof fetch>().mockImplementation(async (input, init) => {
    const url = String(input).split('?')[0] ?? '';
    const method = init?.method ?? 'GET';
    if (url === '/api/v1/sessions' && method === 'GET')
      return Response.json(state.sessions);
    const [, id = '', last] =
      /^\/api\/v1\/sessions\/([^/]+)\/evidence(?:\/([^/]+))?$/.exec(url) ?? [];
    if (method === 'GET') {
      if (!id || last) throw new Error(`unexpected request: ${url}`);
      state.evidenceReads.push(id);
      await state.gate;
      return (
        state.load?.() ??
        Response.json({
          maxBytes: MAX_BYTES,
          extensions: ['png', 'pdf', 'txt'],
          items: state.files[id] ?? [],
        })
      );
    }
    const csrf = new Headers(init?.headers).get('X-CSRF-Token');
    state.writes.push({ method, url, csrf, body: init?.body ?? null });
    if (/\/complete$/.test(url)) {
      state.sessions = state.sessions.map((entry) => ended(entry.id));
      return new Response(null, { status: 204 });
    }
    if (!id || !last) throw new Error(`unexpected request: ${url}`);
    await state.gate;
    if (state.fail === 0) throw new TypeError('offline');
    if (state.fail !== null)
      return Response.json({ error: 'refused' }, { status: state.fail });
    const before = state.files[id] ?? [];
    if (method === 'DELETE') {
      state.files[id] = before.filter((entry) => entry.id !== last);
      return new Response(null, { status: 204 });
    }
    const added = `new-${state.writes.length}`;
    state.files[id] = [...before, item(added, decodeURIComponent(last))];
    return Response.json({ id: added }, { status: 201 });
  });
  vi.stubGlobal('fetch', mock);
  return state;
}

async function loaded(...given: Parameters<typeof server>) {
  const state = server(...given);
  render(
    <SessionPanel account={account} competencies={[]}>
      {() => null}
    </SessionPanel>,
  );
  await waitFor(() =>
    expect(screen.queryByText('Loading your sessions…')).toBeNull(),
  );
  return state;
}

function closest<T extends Element>(
  element: Element,
  type: new () => T,
  selector: string,
): T {
  const found = element.closest(selector);
  if (!(found instanceof type)) throw new Error(`no ${selector} around it`);
  return found;
}

/** The evidence section showing `count` files. */
const section = (count: number) =>
  closest(
    screen.getByText(`Evidence (${count})`),
    HTMLDetailsElement,
    'details',
  );
function toggle(details: HTMLElement) {
  const summary = details.querySelector('summary');
  if (!summary) throw new Error('no summary');
  fireEvent.click(summary);
}

/** Opens the section and waits for its files. */
async function opened(count: number) {
  const details = section(count);
  toggle(details);
  await within(details).findByLabelText('Add a file');
  return within(details);
}

const button = (name: string) => screen.getByRole('button', { name });
const input = () => screen.getByLabelText<HTMLInputElement>('Add a file');

/**
 * jsdom cannot fill a file input, so its `files` property is replaced until the form is reset.
 * The component has to read `input.files`: `new FormData(form)` stays empty here.
 */
function choose(file: File) {
  const field = input();
  Object.defineProperty(field, 'files', { configurable: true, value: [file] });
  field.form?.addEventListener(
    'reset',
    () => Reflect.deleteProperty(field, 'files'),
    { once: true },
  );
  fireEvent.change(field);
}

/** Submits the form as the button does. jsdom would refuse a click: the field is required. */
function upload() {
  const pressed = button('Upload');
  pressed.focus();
  fireEvent.submit(closest(pressed, HTMLFormElement, 'form'));
}

function press(name: string) {
  button(name).focus();
  fireEvent.click(button(name));
}

const photo = (name = 'photo.png') => new File(['bytes'], name);

beforeEach(() => {
  vi.spyOn(window, 'confirm').mockReturnValue(true);
});
afterEach(() => {
  vi.restoreAllMocks();
});

describe('loading evidence', () => {
  it('shows only the count until it is opened, then the files', async () => {
    const state = await loaded([session('s1', { evidenceCount: 2 })], {
      s1: [
        item('a1', 'photo.png', 348_160),
        item('a2', 'take one.pdf', 2_516_582),
      ],
    });
    expect(section(2).open).toBe(false);
    expect(state.evidenceReads).toEqual([]);

    const evidence = await opened(2);
    expect(state.evidenceReads).toEqual(['s1']);
    const [first, second] = evidence.getAllByRole('listitem');
    expect(first).toHaveTextContent('340 KB');
    expect(second).toHaveTextContent('2.4 MB');
    const link = evidence.getByRole('link', { name: 'photo.png' });
    expect(link).toHaveAttribute('href', '/api/v1/attachments/a1');
    expect(link).toHaveAttribute('download');
    expect(
      evidence.getByRole('button', { name: 'Remove take one.pdf' }),
    ).toBeEnabled();
    expect(evidence.queryByText('No files yet.')).toBeNull();
  });

  it('says that it loads, that it is empty, and what it accepts', async () => {
    const state = await loaded([session('s1')]);
    let release = () => {};
    state.gate = new Promise((resolve) => {
      release = resolve;
    });
    toggle(section(0));
    expect(await screen.findByText('Loading your files…')).toBeVisible();
    release();
    expect(await screen.findByText('No files yet.')).toBeVisible();
    expect(screen.queryByText('Loading your files…')).toBeNull();

    expect(input()).toBeRequired();
    expect(input()).toHaveAttribute('type', 'file');
    expect(input()).toHaveAccessibleDescription('PNG, PDF, TXT up to 25 MB.');
    const accept = input()
      .accept.split(',')
      .map((part) => part.trim());
    expect(accept).toEqual(['.png', '.pdf', '.txt']);
  });

  it('corrects the count once the files are loaded', async () => {
    await loaded([session('s1', { evidenceCount: 1 })], {
      s1: [item('a1', 'a.png'), item('a2', 'b.png')],
    });
    toggle(section(1));
    expect(await screen.findByText('Evidence (2)')).toBeVisible();
  });

  it.each<[string, () => Response]>([
    ['a server error', () => Response.json({}, { status: 500 })],
    [
      'a size that is no number',
      () =>
        Response.json({
          maxBytes: MAX_BYTES,
          extensions: ['png'],
          items: [{ ...item('a1', 'a.png'), byteSize: '5' }],
        }),
    ],
    [
      'a missing limit',
      () => Response.json({ extensions: ['png'], items: [] }),
    ],
    [
      'a network failure',
      () => {
        throw new TypeError('offline');
      },
    ],
  ])('offers a retry after %s, in its own section', async (_label, load) => {
    const state = await loaded([session('s1', { evidenceCount: 1 })], {
      s1: [item('a1', 'a.png')],
    });
    state.load = load;
    const details = section(1);
    toggle(details);
    expect(await screen.findByRole('alert')).toHaveTextContent(
      'Could not load your files.',
    );
    expect(details).toContainElement(screen.getByRole('alert'));
    expect(button('Finish')).toBeEnabled();

    state.load = null;
    press('Retry loading files');
    expect(
      await within(details).findByRole('link', { name: 'a.png' }),
    ).toBeVisible();
    expect(screen.queryByRole('alert')).toBeNull();
  });

  it('does not keep a session from being finished when it fails', async () => {
    const state = await loaded([session('s1', { evidenceCount: 1 })]);
    state.load = () => Response.json({}, { status: 500 });
    toggle(section(1));
    await screen.findByRole('alert');
    press('Finish');
    press('Save session');
    expect(await screen.findByText('Session saved.')).toBeVisible();
  });
});

describe('uploading', () => {
  it('sends the raw file, then updates the list and resets the form', async () => {
    const state = await loaded([session('s1', { evidenceCount: 1 })], {
      s1: [item('a1', 'old.png')],
    });
    const evidence = await opened(1);
    let release = () => {};
    state.gate = new Promise((resolve) => {
      release = resolve;
    });
    const file = photo('Übung 1#2.png');
    choose(file);
    upload();
    const uploading = await evidence.findByText('Uploading Übung 1#2.png…');
    expect(uploading.closest('[aria-live="polite"]')).not.toBeNull();
    expect(button('Upload')).toBeDisabled();
    // The session does not wait for it.
    expect(button('Finish')).toBeEnabled();
    release();

    const added = await evidence.findByText('Übung 1#2.png added.');
    expect(added.closest('[aria-live="polite"]')).not.toBeNull();
    expect(evidence.queryByText('Uploading Übung 1#2.png…')).toBeNull();
    expect(evidence.getByRole('link', { name: 'Übung 1#2.png' })).toBeVisible();
    expect(screen.getByText('Evidence (2)')).toBeVisible();
    expect(input().files).toHaveLength(0);

    expect(state.writes).toHaveLength(1);
    const [sent] = state.writes;
    expect(sent?.method).toBe('POST');
    expect(sent?.url).toBe(
      '/api/v1/sessions/s1/evidence/%C3%9Cbung%201%232.png',
    );
    expect(sent?.csrf).toBe('csrf-123');
    expect(sent?.body).toBe(file);
    // Requirement 20: the keyboard user stays where they were.
    await waitFor(() => expect(button('Upload')).toBeEnabled());
    expect(button('Upload')).toHaveFocus();
  });

  it('keeps the chosen file and the section when it is closed and opened', async () => {
    const state = await loaded([session('s1')]);
    await opened(0);
    const file = photo();
    choose(file);
    const details = section(0);
    toggle(details);
    await waitFor(() => expect(details.open).toBe(false));
    toggle(details);
    await waitFor(() => expect(details.open).toBe(true));
    expect(input().files?.[0]).toBe(file);
    expect(state.evidenceReads).toEqual(['s1']);
  });

  it('sends a file of exactly the limit but no larger one', async () => {
    const state = await loaded([session('s1')]);
    const evidence = await opened(0);
    const large = photo('large.png');
    Object.defineProperty(large, 'size', { value: MAX_BYTES + 1 });
    choose(large);
    upload();
    expect(await evidence.findByRole('alert')).toHaveTextContent(
      'This file is too large.',
    );
    expect(state.writes).toEqual([]);
    expect(input().files?.[0]).toBe(large);

    const exact = photo('exact.png');
    Object.defineProperty(exact, 'size', { value: MAX_BYTES });
    await waitFor(() => expect(button('Upload')).toBeEnabled());
    choose(exact);
    upload();
    expect(await evidence.findByText('exact.png added.')).toBeVisible();
    expect(screen.queryByRole('alert')).toBeNull();
  });

  // Requirement 19
  it.each<[number, string]>([
    [0, 'Could not reach the server.'],
    [
      400,
      'This file is empty or its name is not allowed. Use up to 120 characters without slashes.',
    ],
    [401, 'You are signed out. Reload the page to sign in.'],
    [404, 'This session no longer exists.'],
    [408, 'The upload stopped. Try again.'],
    [413, 'This file is too large.'],
    [
      415,
      'This file type is not supported, or the content does not match the name.',
    ],
    [500, 'Something went wrong. Try again.'],
  ])(
    'explains a failure with %i and leaves the session alone',
    async (status, message) => {
      const state = await loaded([session('s1')]);
      await opened(0);
      press('Finish');
      const reflection = screen.getByLabelText('Reflection');
      fireEvent.change(reflection, { target: { value: 'Long thoughts' } });
      const details = section(0);
      state.fail = status;
      const file = photo();
      choose(file);
      upload();

      const alert = await screen.findByRole('alert');
      expect(alert).toHaveTextContent(message);
      expect(details).toContainElement(alert);
      expect(input().files?.[0]).toBe(file);
      expect(screen.queryByText('photo.png added.')).toBeNull();
      expect(screen.queryByText('Uploading photo.png…')).toBeNull();
      expect(reflection).toHaveValue('Long thoughts');

      press('Save session');
      expect(await screen.findByText('Session saved.')).toBeVisible();
      expect(state.writes.at(-1)?.url).toBe('/api/v1/sessions/s1/complete');
      expect(String(state.writes.at(-1)?.body)).toContain('Long thoughts');
    },
  );

  it('works while the finish form is open and keeps what is typed there', async () => {
    await loaded([session('s1')]);
    press('Finish');
    const reflection = screen.getByLabelText('Reflection');
    fireEvent.change(reflection, { target: { value: 'Long thoughts' } });
    const evidence = await opened(0);
    // A form inside a form would submit the wrong one.
    expect(input().closest('form')).not.toContainElement(reflection);
    expect(
      screen.getByRole('form', { name: 'Finish session' }),
    ).not.toContainElement(input());
    choose(photo());
    upload();
    expect(await evidence.findByText('photo.png added.')).toBeVisible();
    expect(screen.getByLabelText('Reflection')).toBe(reflection);
    expect(reflection).toHaveValue('Long thoughts');
  });
});

describe('removing', () => {
  const files = () => ({ s1: [item('a1', 'a.png'), item('a2', 'b.png')] });

  it('asks first and sends nothing when cancelled', async () => {
    const state = await loaded([session('s1', { evidenceCount: 2 })], files());
    const evidence = await opened(2);
    vi.mocked(window.confirm).mockReturnValue(false);
    press('Remove a.png');
    expect(window.confirm).toHaveBeenCalledExactlyOnceWith(
      'Remove a.png? The file is deleted from Skillkeeper.',
    );
    expect(state.writes).toEqual([]);
    expect(evidence.getByRole('link', { name: 'a.png' })).toBeVisible();
  });

  it('removes the file and moves the focus to the file input', async () => {
    const state = await loaded([session('s1', { evidenceCount: 2 })], files());
    const evidence = await opened(2);
    press('Remove a.png');
    const removed = await evidence.findByText('a.png removed.');
    expect(removed.closest('[aria-live="polite"]')).not.toBeNull();
    expect(evidence.queryByRole('link', { name: 'a.png' })).toBeNull();
    expect(evidence.getByRole('link', { name: 'b.png' })).toBeVisible();
    expect(screen.getByText('Evidence (1)')).toBeVisible();
    expect(state.writes).toEqual([
      {
        method: 'DELETE',
        url: '/api/v1/sessions/s1/evidence/a1',
        csrf: 'csrf-123',
        body: null,
      },
    ]);
    await waitFor(() => expect(input()).toHaveFocus());
  });

  it('says when the file is already gone and updates the list', async () => {
    const state = await loaded([session('s1', { evidenceCount: 2 })], files());
    const evidence = await opened(2);
    state.fail = 404;
    state.files = { s1: [item('a2', 'b.png')] };
    press('Remove a.png');
    expect(await evidence.findByRole('alert')).toHaveTextContent(
      'This file is already removed.',
    );
    await waitFor(() =>
      expect(evidence.queryByRole('link', { name: 'a.png' })).toBeNull(),
    );
    expect(evidence.getByRole('link', { name: 'b.png' })).toBeVisible();
  });

  it('keeps the file in the list when it fails', async () => {
    const state = await loaded([session('s1', { evidenceCount: 2 })], files());
    const evidence = await opened(2);
    state.fail = 500;
    press('Remove a.png');
    expect(await evidence.findByRole('alert')).toHaveTextContent(
      'Something went wrong. Try again.',
    );
    expect(evidence.getByRole('link', { name: 'a.png' })).toBeVisible();
    expect(button('Finish')).toBeEnabled();
  });
});

// Requirement 18
describe('the history', () => {
  it('has the evidence of each session, loaded one by one', async () => {
    const state = await loaded(
      [
        session('s1', { evidenceCount: 3 }),
        ended('s2', { title: 'Kata', evidenceCount: 1 }),
        ended('s3', { status: 'ABANDONED', durationMinutes: null }),
      ],
      { s2: [item('a1', 'old.png')] },
    );
    fireEvent.click(screen.getByText('History (2)'));
    fireEvent.click(screen.getByText('Kata'));
    expect(section(3)).toBeInTheDocument();
    expect(section(0)).toBeInTheDocument();
    expect(state.evidenceReads).toEqual([]);

    const evidence = await opened(1);
    expect(state.evidenceReads).toEqual(['s2']);
    expect(evidence.getByRole('link', { name: 'old.png' })).toHaveAttribute(
      'href',
      '/api/v1/attachments/a1',
    );
    choose(photo());
    upload();
    expect(await evidence.findByText('photo.png added.')).toBeVisible();
    expect(state.writes[0]?.url).toBe('/api/v1/sessions/s2/evidence/photo.png');
    expect(section(2)).toContainElement(input());
    expect(section(3)).not.toContainElement(input());

    press('Remove old.png');
    expect(await evidence.findByText('old.png removed.')).toBeVisible();
    expect(section(1)).toContainElement(input());
  });
});
