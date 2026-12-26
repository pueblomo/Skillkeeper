import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { AuthPanel } from './AuthPanel';

// Requirement 13 (and 9: the CSRF token is sent on sign-out).

const SETUP = '/api/v1/auth/setup';
const LOGIN = '/api/v1/auth/login';
const SESSION = '/api/v1/auth/session';
const LOGOUT = '/api/v1/auth/logout';

const account = { userId: 'u1', username: 'alice', csrfToken: 'csrf-123' };
const failure = (status: number, error: string) => () =>
  Response.json({ error }, { status });
const offline = () => {
  throw new TypeError('offline');
};

type Routes = Record<string, () => Response | Promise<Response>>;

function stub(routes: Routes) {
  const mock = vi.fn<typeof fetch>().mockImplementation(async (input, init) => {
    const key = `${init?.method ?? 'GET'} ${String(input)}`;
    const route = routes[key];
    if (!route) throw new Error(`unexpected request: ${key}`);
    return route();
  });
  vi.stubGlobal('fetch', mock);
  return mock;
}

const fresh: Routes = {
  [`GET ${SETUP}`]: () => Response.json({ required: true }),
  [`GET ${SESSION}`]: failure(401, 'unauthenticated'),
};
const signedOut: Routes = {
  [`GET ${SETUP}`]: () => Response.json({ required: false }),
  [`GET ${SESSION}`]: failure(401, 'unauthenticated'),
};
const signedIn: Routes = {
  [`GET ${SETUP}`]: () => Response.json({ required: false }),
  [`GET ${SESSION}`]: () => Response.json(account),
};

const button = (name: string) => screen.getByRole('button', { name });
const findButton = (name: string) => screen.findByRole('button', { name });
const type = (label: string, value: string) =>
  fireEvent.change(screen.getByLabelText(label), { target: { value } });

function sent(mock: ReturnType<typeof stub>, path: string) {
  const call = mock.mock.calls.find(
    ([input, init]) => String(input) === path && init?.method === 'POST',
  );
  const init = call?.[1];
  return {
    init,
    headers: new Headers(init?.headers),
    body: (): unknown => JSON.parse(String(init?.body)),
  };
}

function fillSetup() {
  type('Setup token', 'the-setup-token-123');
  type('Username', 'alice');
  type('Password', 'correct horse battery');
  fireEvent.click(button('Create account'));
}

function fillSignIn() {
  type('Username', 'alice');
  type('Password', 'correct horse battery');
  fireEvent.click(button('Sign in'));
}

const expectSignedIn = (container: HTMLElement) =>
  waitFor(() => expect(container).toHaveTextContent('Signed in as alice'));

describe('loading and unavailable', () => {
  it('shows a loading state without forms', () => {
    vi.stubGlobal(
      'fetch',
      vi.fn<typeof fetch>().mockReturnValue(new Promise(() => {})),
    );
    const { container } = render(<AuthPanel />);
    expect(container).toHaveTextContent(/loading|checking/i);
    expect(screen.queryByRole('button', { name: 'Sign in' })).toBeNull();
    expect(screen.queryByRole('button', { name: 'Create account' })).toBeNull();
    expect(screen.queryByRole('status')).toBeNull();
  });

  it.each<[string, Routes]>([
    [
      'a network failure',
      { [`GET ${SETUP}`]: offline, [`GET ${SESSION}`]: offline },
    ],
    [
      'server errors',
      {
        [`GET ${SETUP}`]: failure(500, 'internal'),
        [`GET ${SESSION}`]: failure(500, 'internal'),
      },
    ],
    [
      'a malformed setup status',
      { ...fresh, [`GET ${SETUP}`]: () => Response.json({ required: 'yes' }) },
    ],
    [
      'a malformed session',
      { ...signedIn, [`GET ${SESSION}`]: () => Response.json({ userId: 1 }) },
    ],
  ])('reports %s and retries', async (_label, broken) => {
    const routes = { ...broken };
    stub(routes);
    render(<AuthPanel />);
    const retry = await findButton('Retry sign-in');
    expect(screen.getByRole('alert')).toBeVisible();
    Object.assign(routes, signedOut);
    fireEvent.click(retry);
    expect(await findButton('Sign in')).toBeEnabled();
  });
});

describe('first-run setup', () => {
  it('offers labelled fields and signs in after creating the account', async () => {
    const mock = stub({
      ...fresh,
      [`POST ${SETUP}`]: () => Response.json(account, { status: 201 }),
    });
    const { container } = render(<AuthPanel />);
    await findButton('Create account');
    for (const label of ['Setup token', 'Password']) {
      expect(screen.getByLabelText(label)).toHaveAttribute('type', 'password');
    }
    for (const label of ['Username', 'Password']) {
      expect(screen.getByLabelText(label)).toHaveAttribute('autocomplete');
    }
    expect(container.querySelector('form')).toHaveAttribute('method', 'post');

    fillSetup();
    await expectSignedIn(container);
    expect(button('Sign out')).toBeEnabled();
    const request = sent(mock, SETUP);
    expect(request.body()).toEqual({
      setupToken: 'the-setup-token-123',
      username: 'alice',
      password: 'correct horse battery',
    });
    expect(request.headers.get('Content-Type')).toBe('application/json');
    expect(request.init?.credentials).toBe('same-origin');
  });

  it.each<[string, () => Response, RegExp]>([
    ['a wrong token', failure(403, 'invalid_setup_token'), /token/i],
    ['invalid input', failure(400, 'invalid_input'), /invalid|characters/i],
    ['the rate limit', failure(429, 'rate_limited'), /too many/i],
    ['a network failure', offline, /could not|unable|network|connect|reach/i],
  ])('explains %s and keeps the form', async (_label, response, message) => {
    stub({ ...fresh, [`POST ${SETUP}`]: response });
    render(<AuthPanel />);
    await findButton('Create account');
    fillSetup();
    expect(await screen.findByRole('alert')).toHaveTextContent(message);
    await waitFor(() => expect(button('Create account')).toBeEnabled());
  });

  it('switches to sign-in when the instance is already set up', async () => {
    stub({ ...fresh, [`POST ${SETUP}`]: failure(409, 'already_initialized') });
    render(<AuthPanel />);
    await findButton('Create account');
    fillSetup();
    expect(await findButton('Sign in')).toBeEnabled();
    expect(screen.queryByLabelText('Setup token')).toBeNull();
  });
});

describe('sign-in', () => {
  it('signs in and keeps the CSRF token out of browser storage', async () => {
    const mock = stub({
      ...signedOut,
      [`POST ${LOGIN}`]: () => Response.json(account),
    });
    const { container } = render(<AuthPanel />);
    await findButton('Sign in');
    expect(screen.getByLabelText('Password')).toHaveAttribute(
      'type',
      'password',
    );
    expect(screen.queryByLabelText('Setup token')).toBeNull();
    fillSignIn();
    await expectSignedIn(container);
    const request = sent(mock, LOGIN);
    expect(request.body()).toEqual({
      username: 'alice',
      password: 'correct horse battery',
    });
    expect(request.headers.get('Content-Type')).toBe('application/json');
    expect(
      JSON.stringify({ ...localStorage, ...sessionStorage }),
    ).not.toContain(account.csrfToken);
    expect(screen.queryByRole('status')).toBeNull();
  });

  it('disables the button while the request is pending', async () => {
    stub({ ...signedOut, [`POST ${LOGIN}`]: () => new Promise(() => {}) });
    render(<AuthPanel />);
    await findButton('Sign in');
    fillSignIn();
    await waitFor(() =>
      expect(screen.getByRole('button', { name: /sign/i })).toBeDisabled(),
    );
  });

  it.each<[string, () => Response, RegExp]>([
    [
      'wrong credentials',
      failure(401, 'invalid_credentials'),
      /username|password|incorrect|wrong/i,
    ],
    ['the rate limit', failure(429, 'rate_limited'), /too many/i],
    ['a network failure', offline, /could not|unable|network|connect|reach/i],
    ['a malformed response', () => Response.json({ username: 'alice' }), /./],
  ])('explains %s', async (_label, response, message) => {
    stub({ ...signedOut, [`POST ${LOGIN}`]: response });
    const { container } = render(<AuthPanel />);
    await findButton('Sign in');
    fillSignIn();
    expect(await screen.findByRole('alert')).toHaveTextContent(message);
    expect(container).not.toHaveTextContent('Signed in as');
  });
});

describe('signed in', () => {
  it('signs out with the CSRF token', async () => {
    const mock = stub({
      ...signedIn,
      [`POST ${LOGOUT}`]: () => new Response(null, { status: 204 }),
    });
    const { container } = render(<AuthPanel />);
    await expectSignedIn(container);
    fireEvent.click(button('Sign out'));
    expect(await findButton('Sign in')).toBeEnabled();
    const request = sent(mock, LOGOUT);
    expect(request.headers.get('X-CSRF-Token')).toBe('csrf-123');
    expect(request.init?.credentials).toBe('same-origin');
  });

  it('shows sign-in when the session has already ended', async () => {
    stub({ ...signedIn, [`POST ${LOGOUT}`]: failure(401, 'unauthenticated') });
    const { container } = render(<AuthPanel />);
    await expectSignedIn(container);
    fireEvent.click(button('Sign out'));
    expect(await findButton('Sign in')).toBeEnabled();
  });

  it.each<[string, () => Response]>([
    ['a server error', failure(500, 'internal')],
    ['a CSRF rejection', failure(403, 'csrf_failed')],
    ['a network failure', offline],
  ])('stays signed in after %s', async (_label, response) => {
    stub({ ...signedIn, [`POST ${LOGOUT}`]: response });
    const { container } = render(<AuthPanel />);
    await expectSignedIn(container);
    fireEvent.click(button('Sign out'));
    expect(await screen.findByRole('alert')).toBeVisible();
    expect(container).toHaveTextContent('Signed in as alice');
    await waitFor(() => expect(button('Sign out')).toBeEnabled());
  });
});

// CH-11 requirement 14: the curriculum is drawn only for a signed-in account.
describe('signed-in content', () => {
  const content = () => (
    <AuthPanel>
      {(current) => <p>Curriculum of {current.username}</p>}
    </AuthPanel>
  );

  it('is shown when signed in and removed on sign-out', async () => {
    stub({
      ...signedIn,
      [`POST ${LOGOUT}`]: () => new Response(null, { status: 204 }),
    });
    render(content());
    expect(await screen.findByText('Curriculum of alice')).toBeVisible();
    fireEvent.click(button('Sign out'));
    await findButton('Sign in');
    expect(screen.queryByText(/Curriculum of/)).toBeNull();
  });

  it.each<[string, Routes, string]>([
    ['signed out', signedOut, 'Sign in'],
    ['on first run', fresh, 'Create account'],
  ])('is not shown %s', async (_label, routes, submit) => {
    stub(routes);
    render(content());
    await findButton(submit);
    expect(screen.queryByText(/Curriculum of/)).toBeNull();
  });
});
