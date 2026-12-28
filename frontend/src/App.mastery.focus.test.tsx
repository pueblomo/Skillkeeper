import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { CurriculumPanel } from './features/curriculum/CurriculumPanel';
import { AssessmentForm } from './features/mastery/AssessmentForm';
import { RubricForm } from './features/mastery/RubricForm';
import type { Competency } from './shared/api/curriculum';
import type { Criterion } from './shared/api/mastery';

// CH-38 requirements 5, 22 and 24: what App.mastery.test.tsx does not reach.

const competency: Competency = {
  id: 'c1',
  name: 'Ownership',
  description: '',
  type: 'MIXED',
  status: 'ACTIVE',
  revision: 1,
};
const criterion = (description: string): Criterion => ({
  dimension: 'UNDERSTANDING',
  level: 2,
  description,
});
const press = (name: string) =>
  fireEvent.click(screen.getByRole('button', { name }));

it('moves focus to a text field, never to another Remove button', () => {
  render(
    <RubricForm
      competency={competency}
      rubric={{ version: 1, criteria: ['A', 'B', 'C'].map(criterion) }}
      saveId="save"
      error={null}
      pending={false}
      onSave={() => {}}
      onCancel={() => {}}
    />,
  );
  press('Remove criterion 2');
  expect(screen.getByLabelText('Criterion 2')).toHaveFocus();
  expect(screen.getByLabelText('Criterion 2')).toHaveValue('C');
  press('Remove criterion 2');
  expect(screen.getByLabelText('Criterion 1')).toHaveFocus();
  press('Remove criterion 1');
  expect(screen.getByRole('button', { name: 'Add criterion' })).toHaveFocus();
  press('Add criterion');
  expect(screen.getByLabelText('Dimension for criterion 1')).toHaveFocus();
});

it('leaves step 2 when the type stops allowing the reviewed dimension', () => {
  const form = (type: Competency['type']) => (
    <AssessmentForm
      competency={{ ...competency, type }}
      rubric={{ version: 0, criteria: [] }}
      mastery={{
        revision: 0,
        levels: { UNDERSTANDING: null, APPLICATION: null },
        assessments: [],
      }}
      review={{
        dimension: 'UNDERSTANDING',
        level: 3,
        rubricVersion: 0,
        revision: 0,
        metCriteria: [],
        notes: '',
        evidence: '',
      }}
      ids={{ review: 'review', confirm: 'confirm' }}
      error={null}
      pending={false}
      onReview={() => {}}
      onBack={() => {}}
      onConfirm={() => {}}
      onCancel={() => {}}
    />
  );
  const { rerender } = render(form('KNOWLEDGE'));
  expect(
    screen.getByRole('heading', { name: 'Confirm assessment' }),
  ).toHaveFocus();
  expect(screen.queryByText(/criteria checked/)).toBeNull();
  rerender(form('PRACTICAL'));
  expect(screen.queryByText('Confirm assessment')).toBeNull();
  expect(screen.getByLabelText('Dimension')).toHaveValue('APPLICATION');
});

it('focuses the list when a closed form lets its competency leave it', async () => {
  vi.stubGlobal(
    'fetch',
    vi.fn<typeof fetch>().mockImplementation(async (input) => {
      const url = String(input);
      if (url.includes('graph'))
        return Response.json({ revision: 0, edges: [] });
      return Response.json(url.includes('competencies') ? [competency] : []);
    }),
  );
  render(
    <CurriculumPanel
      account={{ userId: 'u1', username: 'alice', csrfToken: 'csrf' }}
      detail={(_, setDraft) => (
        <>
          <button type="button" onClick={() => setDraft(true)}>
            Open form
          </button>
          <button type="button" onClick={() => setDraft(false)}>
            Close form
          </button>
        </>
      )}
    />,
  );
  const heading = await screen.findByRole('heading', { name: 'Competencies' });
  press('Open form');
  press('Close form');
  // Still listed, so the focus is not taken.
  expect(heading).not.toHaveFocus();
  press('Open form');
  fireEvent.change(screen.getByLabelText('Show'), {
    target: { value: 'PAUSED' },
  });
  press('Close form');
  expect(screen.queryByRole('button', { name: 'Close form' })).toBeNull();
  await waitFor(() => expect(heading).toHaveFocus());
});
