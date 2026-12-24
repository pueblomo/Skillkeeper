import { act, screen } from '@testing-library/react';
import { expect, it, vi } from 'vitest';

it('mounts the actual entry point into the HTML root', async () => {
  document.body.innerHTML = '<div id="root"></div>';
  vi.stubGlobal(
    'fetch',
    vi
      .fn<typeof fetch>()
      .mockImplementation(async () => Response.json({ status: 'ok' })),
  );
  await act(async () => {
    await import('./main');
  });
  expect(
    await screen.findByRole('heading', { name: 'Welcome to Skillkeeper' }),
  ).toBeVisible();
  expect(await screen.findByText('Application is running')).toBeVisible();
});
