import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { App } from './App';

const validHealth = () => Response.json({ status: 'ok' });

// Health answers come from `health`; the auth panel gets a signed-out server.
function stubFetch(health: typeof fetch) {
  vi.stubGlobal(
    'fetch',
    vi.fn<typeof fetch>().mockImplementation(async (input, init) => {
      if (input === '/health') return health(input, init);
      if (input === '/api/v1/auth/setup')
        return Response.json({ required: false });
      return Response.json({ error: 'unauthenticated' }, { status: 401 });
    }),
  );
}

describe('Application status', () => {
  it('displays the actual health response and provides a refresh action', async () => {
    const fetchMock = vi.fn<typeof fetch>().mockResolvedValue(validHealth());
    stubFetch(fetchMock);
    render(<App />);
    expect(
      screen.getByRole('heading', { name: 'Welcome to Skillkeeper' }),
    ).toBeVisible();
    expect(screen.getByRole('status')).toHaveTextContent('Checking connection');
    expect(
      screen.getByRole('button', { name: 'Refresh status' }),
    ).toBeDisabled();
    await screen.findByText('Application is running');
    expect(fetchMock).toHaveBeenCalledWith('/health', {
      signal: expect.any(AbortSignal),
      cache: 'no-store',
      headers: { Accept: 'application/json' },
    });
    expect(
      screen.getByRole('button', { name: 'Refresh status' }),
    ).toBeEnabled();
    fetchMock.mockResolvedValueOnce(validHealth());
    fireEvent.click(screen.getByRole('button', { name: 'Refresh status' }));
    await screen.findByText('Application is running');
    expect(fetchMock).toHaveBeenCalledTimes(2);
  });

  // Requirement 13
  it('renders the sign-in panel below the status card', async () => {
    stubFetch(vi.fn<typeof fetch>().mockResolvedValue(validHealth()));
    render(<App />);
    expect(
      await screen.findByRole('button', { name: 'Sign in' }),
    ).toBeVisible();
    expect(screen.queryByText(/accounts are not available/)).toBeNull();
  });

  it.each([
    ['HTTP error', () => new Response(null, { status: 503 })],
    ['unexpected status', () => Response.json({ status: 'offline' })],
    ['unexpected type', () => Response.json('ok')],
    ['null response', () => Response.json(null)],
    ['missing status', () => Response.json({})],
    ['malformed JSON', () => new Response('invalid-json')],
  ])(
    'shows an honest error for %s and permits retry',
    async (_label, response) => {
      const fetchMock = vi
        .fn<typeof fetch>()
        .mockResolvedValueOnce(response())
        .mockResolvedValueOnce(validHealth());
      stubFetch(fetchMock);
      render(<App />);
      await screen.findByText('Application is unavailable');
      expect(
        screen.getByText('Check your server connection, then try again.'),
      ).toBeVisible();
      fireEvent.click(screen.getByRole('button', { name: 'Try again' }));
      await screen.findByText('Application is running');
    },
  );

  it('recovers from a network error', async () => {
    stubFetch(
      vi
        .fn<typeof fetch>()
        .mockRejectedValueOnce(new Error('offline'))
        .mockResolvedValueOnce(validHealth()),
    );
    render(<App />);
    await screen.findByText('Application is unavailable');
    fireEvent.click(screen.getByRole('button', { name: 'Try again' }));
    await screen.findByText('Application is running');
  });

  it('aborts in-flight requests when the shell is removed', async () => {
    const fetchMock = vi.fn<typeof fetch>().mockImplementation(
      (_input, init) =>
        new Promise((_resolve, reject) => {
          init?.signal?.addEventListener('abort', () =>
            reject(new DOMException('Aborted', 'AbortError')),
          );
        }),
    );
    stubFetch(fetchMock);
    const { unmount } = render(<App />);
    await waitFor(() => expect(fetchMock).toHaveBeenCalledOnce());
    const signal = fetchMock.mock.calls[0]?.[1]?.signal;
    expect(signal?.aborted).toBe(false);
    unmount();
    expect(signal?.aborted).toBe(true);
  });
});
