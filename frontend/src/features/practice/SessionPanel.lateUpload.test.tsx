import {
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { SessionPanel } from './SessionPanel';

// CH-39 requirements 18 and 19: the session ends while an upload is still running.

const account = { userId: 'u1', username: 'alice', csrfToken: 'csrf-123' };
const running = {
  id: 's1',
  status: 'STARTED',
  mode: 'PRACTICE',
  startedAt: 1_800_000_000,
  endedAt: null as number | null,
  elapsedSeconds: 60,
  durationMinutes: null as number | null,
  outcome: null,
  reflection: '',
  competencyIds: [],
  exerciseId: null,
  title: 'Kata',
  instructions: '',
  materials: '',
  successCriteria: '',
  plannedMinutes: null,
  difficulty: null,
};

/** One session and its files. Each upload waits for its turn in `answers`: a status. */
function server() {
  const files: object[] = [];
  const answers: ((status: number) => void)[] = [];
  let session = running;
  /** Holds the next answer to the list of sessions, or of files, back until it resolves. */
  const held: { list: Promise<void> | null; files: Promise<void> | null } = {
    list: null,
    files: null,
  };
  vi.stubGlobal(
    'fetch',
    vi.fn<typeof fetch>().mockImplementation(async (input, init) => {
      const url = String(input).split('?')[0] ?? '';
      if (url === '/api/v1/sessions') {
        const body = [{ ...session, evidenceCount: files.length }];
        const wait = held.list;
        held.list = null;
        await wait;
        return Response.json(body);
      }
      if (/\/(complete|abandon)$/.test(url)) {
        session = {
          ...running,
          status: url.endsWith('complete') ? 'COMPLETED' : 'ABANDONED',
          endedAt: 1_800_001_500,
          durationMinutes: 25,
        };
        return new Response(null, { status: 204 });
      }
      if (init?.method !== 'POST') {
        const items = [...files];
        const wait = held.files;
        held.files = null;
        await wait;
        return Response.json({
          maxBytes: 1024 * 1024,
          extensions: ['png'],
          items,
        });
      }
      const status = await new Promise<number>((resolve) => {
        answers.push(resolve);
      });
      if (status !== 201)
        return Response.json({ error: 'refused' }, { status });
      files.push({
        id: `a${files.length}`,
        name: decodeURIComponent(url.split('/').at(-1) ?? ''),
        mediaType: 'image/png',
        byteSize: 5,
        createdAt: 1_800_000_100,
      });
      return Response.json({ id: 'a' }, { status: 201 });
    }),
  );
  return { answers, held };
}

const click = (name: string) =>
  fireEvent.click(screen.getByRole('button', { name }));

/** Opens the only evidence section and sends `photo.png`. */
async function upload(answers: unknown[]) {
  fireEvent.click(screen.getByText('Evidence (0)'));
  const field = await screen.findByLabelText<HTMLInputElement>('Add a file');
  Object.defineProperty(field, 'files', {
    configurable: true,
    value: [new File(['bytes'], 'photo.png')],
  });
  const before = answers.length;
  if (!field.form) throw new Error('no form');
  fireEvent.submit(field.form);
  await waitFor(() => expect(answers).toHaveLength(before + 1));
}

async function uploading() {
  const state = server();
  render(
    <SessionPanel account={account} competencies={[]}>
      {() => null}
    </SessionPanel>,
  );
  await screen.findByText('Evidence (0)');
  await upload(state.answers);
  return state;
}

async function abandon() {
  click('Abandon');
  await screen.findByText('Session abandoned.');
  await screen.findByText('History (1)');
}

async function save() {
  click('Finish');
  click('Save session');
  await screen.findByText('Session saved.');
  await screen.findByText('History (1)');
}

const lost =
  'photo.png was not added to the ended session Kata. The upload stopped. Try again.';

describe('an upload that ends after its session', () => {
  it('corrects the count in the history when it succeeds', async () => {
    const { answers } = await uploading();
    await save();
    expect(screen.getByText('Evidence (0)')).toBeInTheDocument();
    answers[0]?.(201);
    expect(await screen.findByText('Evidence (1)')).toBeInTheDocument();
    expect(screen.queryByRole('alert')).toBeNull();
  });

  it('adds the file to a history entry that is already open', async () => {
    const { answers } = await uploading();
    await save();
    fireEvent.click(screen.getByText('History (1)'));
    fireEvent.click(screen.getByText('Evidence (0)'));
    await screen.findByText('No files yet.');
    answers[0]?.(201);
    expect(
      await screen.findByRole('link', { name: 'photo.png' }),
    ).toBeInTheDocument();
    expect(screen.getByText('Evidence (1)')).toBeInTheDocument();
  });

  it.each(['saved', 'abandoned'])(
    'says that the file is missing when it fails and the session was %s',
    async (how) => {
      const { answers } = await uploading();
      if (how === 'saved') await save();
      else await abandon();
      answers[0]?.(408);
      const alert = await screen.findByRole('alert');
      expect(alert).toHaveTextContent(lost);
      expect(
        within(screen.getByRole('region')).getByRole('alert'),
      ).toBeVisible();
      expect(screen.getByText('Evidence (0)')).toBeInTheDocument();
    },
  );

  it('drops that message once a file is added in the history', async () => {
    const { answers } = await uploading();
    await save();
    answers[0]?.(408);
    await screen.findByText(lost);
    fireEvent.click(screen.getByText('History (1)'));
    await upload(answers);
    answers[1]?.(201);
    expect(await screen.findByText('Evidence (1)')).toBeInTheDocument();
    await waitFor(() => expect(screen.queryByRole('alert')).toBeNull());
  });

  it('shows a failure only in the section while the session is running', async () => {
    const { answers } = await uploading();
    answers[0]?.(408);
    expect(await screen.findByRole('alert')).toHaveTextContent(
      /^The upload stopped\. Try again\.$/,
    );
  });

  it.each(['saved', 'abandoned'])(
    'does not repeat a failure that was seen before the session was %s',
    async (how) => {
      const { answers } = await uploading();
      answers[0]?.(415);
      await screen.findByRole('alert');
      if (how === 'saved') await save();
      else await abandon();
      expect(screen.queryByRole('alert')).toBeNull();
    },
  );

  it('keeps the count when an older list of files answers last', async () => {
    const { answers, held } = await uploading();
    await save();
    let release = () => {};
    held.files = new Promise((resolve) => {
      release = resolve;
    });
    fireEvent.click(screen.getByText('History (1)'));
    fireEvent.click(screen.getByText('Evidence (0)'));
    await waitFor(() => expect(held.files).toBeNull());
    answers[0]?.(201);
    await screen.findByRole('link', { name: 'photo.png' });
    expect(screen.getByText('Evidence (1)')).toBeInTheDocument();
    release();
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(screen.getByText('Evidence (1)')).toBeInTheDocument();
  });

  it('does not bring the running session back with an older answer', async () => {
    const { answers, held } = await uploading();
    let release = () => {};
    held.list = new Promise((resolve) => {
      release = resolve;
    });
    // The upload asks for the sessions, which still says "running", and gets the answer last.
    answers[0]?.(201);
    await waitFor(() => expect(held.list).toBeNull());
    await save();
    release();
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(screen.queryByRole('button', { name: 'Finish' })).toBeNull();
    expect(screen.getByText('Evidence (1)')).toBeInTheDocument();
  });
});
