import { fireEvent, render, screen } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { RubricForm } from './features/mastery/RubricForm';
import type { Competency } from './shared/api/curriculum';
import type { Rubric } from './shared/api/mastery';

// CH-38 requirements 5 and 22: the type changes around a saved or an open rubric.

const onSave = vi.fn<(rubric: Rubric) => void>();
const form = (
  type: Competency['type'],
  dimension: 'UNDERSTANDING' | 'APPLICATION',
) => (
  <RubricForm
    competency={{
      id: 'c1',
      name: 'Ownership',
      description: '',
      type,
      status: 'ACTIVE',
      revision: 1,
    }}
    rubric={{
      version: 1,
      criteria: [{ dimension, level: 2, description: 'A' }],
    }}
    saveId="save"
    error={null}
    pending={false}
    onSave={onSave}
    onCancel={() => {}}
  />
);
const select = (n: number) =>
  screen.getByLabelText(`Dimension for criterion ${n}`);

it('adds a criterion only in a dimension that the type allows', () => {
  render(form('KNOWLEDGE', 'APPLICATION'));
  fireEvent.click(screen.getByRole('button', { name: 'Add criterion' }));
  expect(select(1)).toHaveValue('APPLICATION');
  expect(select(2)).toHaveValue('UNDERSTANDING');
  expect(select(2)).toHaveTextContent(/^Understanding$/);
  // The level is still copied from the row above.
  expect(screen.getByLabelText('Level for criterion 2')).toHaveValue('2');
});

it('shows the dimension it saves when the type changes under an edited row', () => {
  const { rerender } = render(form('MIXED', 'UNDERSTANDING'));
  fireEvent.change(select(1), { target: { value: 'APPLICATION' } });
  rerender(form('KNOWLEDGE', 'UNDERSTANDING'));
  expect(select(1)).toHaveValue('APPLICATION');
  fireEvent.click(screen.getByRole('button', { name: 'Save rubric' }));
  expect(onSave).toHaveBeenCalledWith({
    version: 1,
    criteria: [{ dimension: 'APPLICATION', level: 2, description: 'A' }],
  });
});
