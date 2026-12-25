import { expect, test } from '@playwright/test';

test('first-run setup, sign-out and sign-in against the real server', async ({
  page,
}) => {
  const password = 'correct horse battery';
  await page.goto('/');
  await page.getByLabel('Setup token').fill('e2e-setup-token-only');
  await page.getByLabel('Username').fill('alice');
  await page.getByLabel('Password').fill(password);
  await page.getByRole('button', { name: 'Create account' }).click();
  await expect(page.getByText('Signed in as alice')).toBeVisible();

  await page.reload();
  await page.getByRole('button', { name: 'Sign out' }).click();
  await page.getByLabel('Username').fill('alice');
  await page.getByLabel('Password').fill(password);
  await page.getByRole('button', { name: 'Sign in' }).click();
  await expect(page.getByText('Signed in as alice')).toBeVisible();
});
