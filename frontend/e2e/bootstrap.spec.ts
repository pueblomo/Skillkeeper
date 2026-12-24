import { expect, test } from '@playwright/test';

test('Rust serves the compiled shell and real independent health endpoint', async ({
  page,
  request,
}) => {
  const health = await request.get('/health');
  expect(health.ok()).toBe(true);
  expect(await health.json()).toEqual({ status: 'ok' });
  expect(health.headers()['cache-control']).toBe('no-store');

  const response = await page.goto('/');
  expect(response?.ok()).toBe(true);
  expect(response?.headers()['content-security-policy']).toContain(
    "default-src 'self'",
  );
  await expect(page).toHaveTitle('Skillkeeper');
  await expect(
    page.getByRole('heading', { name: 'Welcome to Skillkeeper' }),
  ).toBeVisible();
  await expect(page.getByRole('status')).toHaveText('Application is running');
  const refresh = page.getByRole('button', { name: 'Refresh status' });
  const [check] = await Promise.all([
    page.waitForResponse(
      (response) => response.url().endsWith('/health') && response.ok(),
    ),
    refresh.click(),
  ]);
  expect(await check.json()).toEqual({ status: 'ok' });
  await expect(page.getByRole('status')).toHaveText('Application is running');
  expect((await request.get('/api/v1/missing')).status()).toBe(404);
});

test('mobile shell fits the viewport and recovers when the connection returns', async ({
  page,
}) => {
  await page.setViewportSize({ width: 375, height: 812 });
  await page.route('**/health', (route) => route.abort('failed'));
  await page.goto('/');
  await expect(page.getByRole('status')).toHaveText(
    'Application is unavailable',
  );
  const dimensions = await page.evaluate(() => ({
    content: document.documentElement.scrollWidth,
    viewport: document.documentElement.clientWidth,
  }));
  expect(dimensions.content).toBeLessThanOrEqual(dimensions.viewport);
  await page.unroute('**/health');
  await page.getByRole('button', { name: 'Try again' }).click();
  await expect(page.getByRole('status')).toHaveText('Application is running');
});
