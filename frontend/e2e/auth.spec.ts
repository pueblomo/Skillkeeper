import { expect, test } from '@playwright/test';
import { readFile } from 'node:fs/promises';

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

  await show.selectOption({ label: 'Active' });

  // CH-34 requirements 1-5 and 20-23 against the real server.
  const knowledge = page.getByRole('region', { name: 'Knowledge' });
  const capture = knowledge.locator('#quick-capture');
  await page.getByRole('link', { name: 'Quick capture' }).press('Enter');
  await expect(capture).toBeFocused();
  await capture.getByLabel('Kind').selectOption({ label: 'Note' });
  await capture.getByLabel('Title').fill('Capture idea');
  await capture.getByLabel('Note').fill('**Read** it later');
  await capture.getByRole('button', { name: 'Capture' }).press('Enter');
  const editItem = knowledge.getByRole('button', { name: 'Edit Capture idea' });
  await editItem.click();
  const saveItem = knowledge
    .locator('form')
    .filter({ has: page.getByRole('button', { name: 'Save' }) });
  await saveItem.getByRole('checkbox', { name: 'Testing' }).check();
  await saveItem.getByRole('button', { name: 'Save' }).click();
  await expect(saveItem).toHaveCount(0);
  const testing = page.getByRole('listitem').filter({
    has: page.getByRole('button', { name: 'Mastery of Testing' }),
  });
  await testing.getByText('Material', { exact: true }).click();
  await expect(testing.getByText('Capture idea')).toBeVisible();

  await editItem.click();
  await saveItem.getByLabel('Status').selectOption({ label: 'Archived' });
  await saveItem.getByRole('button', { name: 'Save' }).click();
  await expect(saveItem).toHaveCount(0);
  await page.reload();
  await expect(capture).toBeVisible();
  await expect(editItem).toHaveCount(0);
  await knowledge
    .getByRole('group', { name: 'Filter material' })
    .getByLabel('Status')
    .selectOption({ label: 'Archived' });
  await expect(editItem).toBeVisible();

  // CH-41 requirements 1, 3, 4, 8, 14 and 15 against the real server.
  const exercises = page.getByRole('region', { name: 'Exercises' });
  const filters = exercises.getByRole('group', { name: 'Filter exercises' });
  const editExercise = exercises.getByRole('button', {
    name: 'Edit Kata one',
  });
  const addExercise = exercises
    .locator('form')
    .filter({ has: page.getByRole('button', { name: 'Add exercise' }) });
  await addExercise.getByLabel('Title').fill('Kata one');
  await addExercise.getByLabel('Instructions').fill('Write the test first');
  await addExercise.getByLabel('Duration (minutes)').fill('25');
  await addExercise.getByRole('checkbox', { name: 'Testing' }).check();
  await addExercise.getByRole('button', { name: 'Add exercise' }).click();
  await expect(editExercise).toBeVisible();

  const kata = exercises
    .getByRole('listitem')
    .filter({ has: page.getByRole('button', { name: 'Edit Kata one' }) });
  await expect(kata.getByText('Write the test first')).toBeHidden();
  await kata.getByText('Practice · 25 min · Medium').click();
  await expect(kata.getByText('Write the test first')).toBeVisible();
  await expect(kata.getByText('Testing')).toBeVisible();

  const time = filters.getByLabel('Time available (minutes)');
  await time.fill('24');
  await expect(editExercise).toHaveCount(0);
  await time.fill('25');
  await expect(editExercise).toBeVisible();

  // CH-40 requirements 1, 4, 13, 16, 17, 19 and 20 against the real server.
  const practice = page.getByRole('region', { name: 'Practice session' });
  const practiceHeading = practice.getByRole('heading', {
    name: 'Practice session',
  });
  const kataHeading = practice.getByRole('heading', { name: 'Kata one' });
  const steps = practice.getByText('Write the test first');
  const finish = practice.getByRole('button', { name: 'Finish', exact: true });
  await exercises
    .getByRole('button', { name: 'Start Kata one' })
    .press('Enter');
  await expect(finish).toBeVisible();
  await expect(practiceHeading).toBeFocused();
  await expect(kataHeading).toBeVisible();

  await page.reload();
  await expect(kataHeading).toBeVisible();
  await expect(steps).toBeVisible();
  await expect(practice.getByRole('timer')).toHaveText(/^\d+:\d\d$/);
  await expect(
    exercises.getByRole('button', { name: 'Start Kata one' }),
  ).toBeDisabled();

  // CH-39 requirements 1, 11, 17 and 18 against the real server.
  const notes = Buffer.from('Take 1: too fast\nÜbung\n');
  await practice.getByText('Evidence (0)').click();
  await expect(practice.getByText('No files yet.')).toBeVisible();
  await practice.getByLabel('Add a file').setInputFiles({
    name: 'take 1.txt',
    mimeType: 'text/plain',
    buffer: notes,
  });
  await practice.getByRole('button', { name: 'Upload' }).press('Enter');
  await expect(practice.getByText('take 1.txt added.')).toBeVisible();
  await page.reload();
  await practice.getByText('Evidence (1)').click();
  const file = practice.getByRole('link', { name: 'take 1.txt' });
  const [download] = await Promise.all([
    page.waitForEvent('download'),
    file.click(),
  ]);
  expect(download.suggestedFilename()).toBe('take 1.txt');
  expect(await readFile(await download.path())).toEqual(notes);

  await finish.press('Enter');
  const minutes = practice.getByLabel('Duration (minutes)');
  await expect(minutes).toBeFocused();
  await expect(minutes).toHaveValue(/^\d+$/);
  await minutes.fill('30');
  await practice.getByLabel('Result').selectOption({ label: 'Mostly worked' });
  await practice.getByLabel('Reflection').fill('Names were hard');
  await practice.getByRole('button', { name: 'Save session' }).click();
  await expect(practice.getByText('Session saved.')).toBeVisible();
  await expect(practiceHeading).toBeFocused();
  await practice.getByText('History (1)').click();
  await expect(
    practice.getByText('Practice · 30 min · Mostly worked'),
  ).toBeVisible();

  await editExercise.click();
  const saveExercise = exercises
    .locator('form')
    .filter({ has: page.getByRole('button', { name: 'Save' }) });
  await saveExercise.getByLabel('Status').selectOption({ label: 'Archived' });
  await saveExercise.getByRole('button', { name: 'Save' }).click();
  await expect(saveExercise).toHaveCount(0);
  await expect(editExercise).toHaveCount(0);

  await page.reload();
  await expect(
    exercises.getByRole('button', { name: 'Add exercise' }),
  ).toBeVisible();
  await expect(editExercise).toHaveCount(0);
  await filters.getByLabel('Status').selectOption({ label: 'Archived' });
  await expect(editExercise).toBeVisible();

  // Archiving the exercise changed nothing in the history.
  await practice.getByText('History (1)').click();
  await expect(steps).toBeHidden();
  await kataHeading.click();
  await expect(steps).toBeVisible();
  await expect(practice.getByText('Names were hard')).toBeVisible();
  // CH-39 requirement 18, and 20 with the width check below.
  await practice.getByText('Evidence (1)').click();
  await expect(file).toBeVisible();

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

  // CH-42 requirements 1, 3, 14, 15 and 16, at 375 px and with the keyboard only.
  const blocked: string[] = [];
  page.on('console', (message) => {
    if (message.text().includes('Content Security Policy'))
      blocked.push(message.text());
  });
  await addCompetency.getByLabel('Name').fill('Ownership');
  await addCompetency.getByRole('button', { name: 'Add competency' }).click();
  const learnFirst = page.getByLabel('Learn first for Testing');
  await expect(
    learnFirst.getByRole('option', { name: 'Ownership' }),
  ).toBeAttached();
  await learnFirst.focus();
  await page.keyboard.type('Own');
  await expect(learnFirst.locator('option:checked')).toHaveText('Ownership');
  await page.keyboard.press('Tab');
  const recommended = page.getByLabel('Recommended level for Testing');
  await expect(recommended).toBeFocused();
  await page.keyboard.type('U');
  await expect(recommended.locator('option:checked')).toHaveText(
    'Understanding, any level',
  );
  await page.keyboard.press('Tab');
  await expect(
    page.getByRole('button', { name: 'Add prerequisite to Testing' }),
  ).toBeFocused();
  await page.keyboard.press('Enter');
  const remove = page.getByRole('button', {
    name: 'Remove Ownership as prerequisite of Testing',
  });
  await expect(remove).toBeVisible();

  await page.reload();
  await expect(remove).toBeVisible();
  await expect(page.getByText('Leads to: Testing')).toBeVisible();

  const graph = page.getByRole('region', { name: 'Prerequisite graph' });
  await graph.getByRole('button', { name: 'Show graph' }).focus();
  await page.keyboard.press('Enter');
  for (const name of ['Ownership', 'Testing'])
    await expect(graph.getByText(name, { exact: true })).toBeVisible();
  await expect(graph.getByText('Understanding', { exact: true })).toBeVisible();
  expect(
    await page.evaluate(
      () =>
        document.documentElement.scrollWidth -
        document.documentElement.clientWidth,
    ),
  ).toBeLessThanOrEqual(0);
  expect(blocked).toEqual([]);

  await remove.focus();
  await page.keyboard.press('Enter');
  await expect(remove).toHaveCount(0);
  await expect(
    page.getByRole('heading', { level: 3, name: 'Testing', exact: true }),
  ).toBeFocused();
  await expect(graph.getByText('No prerequisites yet.')).toBeVisible();

  // CH-38 requirements 2, 7, 8, 19, 20, 21 and 24, at 375 px and with the keyboard.
  const toggle = page.getByRole('button', { name: 'Mastery of Testing' });
  const mastery = page.getByRole('listitem').filter({ has: toggle });
  await toggle.focus();
  await page.keyboard.press('Enter');
  await expect(mastery.getByText('Understanding: not assessed')).toBeVisible();
  await mastery
    .getByRole('button', { name: 'Edit rubric of Testing' })
    .press('Enter');
  await mastery.getByRole('button', { name: 'Add criterion' }).press('Enter');
  await mastery
    .getByLabel('Level for criterion 1', { exact: true })
    .selectOption({ index: 1 });
  await mastery
    .getByLabel('Criterion 1', { exact: true })
    .fill('Explain what a test proves');
  const saveRubric = mastery.getByRole('button', { name: 'Save rubric' });
  await saveRubric.press('Enter');
  await expect(saveRubric).toHaveCount(0);
  await expect(mastery.getByText('Explain what a test proves')).toBeVisible();

  await mastery.getByRole('button', { name: 'Assess Testing' }).press('Enter');
  await expect(mastery.getByLabel('Dimension', { exact: true })).toBeFocused();
  await page.keyboard.press('Tab');
  const level = mastery.getByLabel('Level', { exact: true });
  await expect(level).toBeFocused();
  await expect(level.locator('option:checked')).toHaveText('Choose a level');
  await page.keyboard.type('2');
  await expect(level.locator('option:checked')).toHaveText(
    '2 – Apprentice: Apply with guidance',
  );
  await page.keyboard.press('Tab');
  const met = mastery.getByRole('checkbox', {
    name: 'Explain what a test proves',
  });
  await expect(met).toBeFocused();
  await page.keyboard.press('Space');
  await expect(met).toBeChecked();
  await page.keyboard.press('Tab');
  await page.keyboard.type('Explained it to a colleague');
  await mastery.getByRole('button', { name: 'Review' }).press('Enter');
  await expect(
    mastery.getByRole('heading', { name: 'Confirm assessment' }),
  ).toBeFocused();
  await expect(mastery.getByText('1 of 1 criteria checked')).toBeVisible();
  await mastery
    .getByRole('button', { name: 'Confirm assessment' })
    .press('Enter');
  await expect(mastery.getByText('Assessment saved.')).toBeVisible();

  await page.reload();
  await toggle.press('Enter');
  await expect(
    mastery.getByText('Understanding: level 2 (Apprentice)').first(),
  ).toBeVisible();
  await mastery.getByText('History (1)').click();
  await expect(mastery.getByText('self-assessment').first()).toBeVisible();
  expect(
    await page.evaluate(
      () =>
        document.documentElement.scrollWidth -
        document.documentElement.clientWidth,
    ),
  ).toBeLessThanOrEqual(0);
});
