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

  // CH-11 requirements 1-4, 7, 8, 14 and 16 against the real server.
  const show = page.getByLabel('Show');
  const addSkill = page
    .locator('form')
    .filter({ has: page.getByRole('button', { name: 'Add skill' }) });
  for (const name of ['Rust', 'Go']) {
    await addSkill.getByLabel('Name').fill(name);
    await addSkill.getByRole('button', { name: 'Add skill' }).click();
    await expect(
      page.getByRole('button', { name: `Edit ${name}` }),
    ).toBeVisible();
    // Start the next one from an empty page state.
    await page.reload();
  }
  const addCompetency = page
    .locator('form')
    .filter({ has: page.getByRole('button', { name: 'Add competency' }) });
  await addCompetency.getByLabel('Name').fill('Testing');
  await addCompetency.getByRole('button', { name: 'Add competency' }).click();
  for (const name of ['Rust', 'Go']) {
    await page
      .getByLabel(`Competency for ${name}`)
      .selectOption({ label: 'Testing' });
    await page.getByRole('button', { name: `Link to ${name}` }).click();
    await expect(
      page.getByRole('button', { name: `Remove Testing from ${name}` }),
    ).toBeVisible();
  }

  await page.getByRole('button', { name: 'Edit Go' }).click();
  const edit = page
    .locator('form')
    .filter({ has: page.getByRole('button', { name: 'Save' }) });
  await edit.getByLabel('Status').selectOption({ label: 'Archived' });
  await edit.getByRole('button', { name: 'Save' }).click();
  await expect(page.getByRole('button', { name: 'Edit Go' })).toHaveCount(0);

  await page.reload();
  await expect(page.getByRole('button', { name: 'Edit Rust' })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Edit Go' })).toHaveCount(0);
  await show.selectOption({ label: 'Archived' });
  await expect(page.getByRole('button', { name: 'Edit Go' })).toBeVisible();
  await expect(
    page.getByRole('button', { name: 'Remove Testing from Go' }),
  ).toBeVisible();

  await page.setViewportSize({ width: 375, height: 800 });
  for (const colorScheme of ['light', 'dark'] as const) {
    await page.emulateMedia({ colorScheme });
    expect(
      await page.evaluate(
        () =>
          document.documentElement.scrollWidth -
          document.documentElement.clientWidth,
      ),
    ).toBeLessThanOrEqual(0);
  }
});
