import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { AuthPanel } from './AuthPanel';

it('gives the button its focus back when the request fails', async () => {
  let respond: (response: Response) => void = () => {};
  vi.stubGlobal(
    'fetch',
    vi.fn<typeof fetch>().mockImplementation(async (input, init) => {
      if (init?.method === 'POST')
        return new Promise<Response>((resolve) => (respond = resolve));
      return String(input).endsWith('/setup')
        ? Response.json({ required: false })
        : Response.json({ error: 'unauthenticated' }, { status: 401 });
    }),
  );
  render(<AuthPanel />);
  const button = await screen.findByRole('button', { name: 'Sign in' });
  fireEvent.change(screen.getByLabelText('Username'), {
    target: { value: 'alice' },
  });
  fireEvent.change(screen.getByLabelText('Password'), {
    target: { value: 'correct horse battery' },
  });
  button.focus();
  fireEvent.click(button);
  await waitFor(() => expect(button).toBeDisabled());
  // jsdom keeps focus on a disabled button; browsers drop it to the body.
  const elsewhere = document.body.appendChild(document.createElement('input'));
  elsewhere.focus();
  elsewhere.remove();
  expect(document.body).toHaveFocus();

  respond(Response.json({ error: 'rate_limited' }, { status: 429 }));

  await waitFor(() => expect(button).toHaveFocus());
});
