import { fireEvent, render, screen } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import type { Competency } from '../../shared/api/curriculum';
import { CurriculumPanel } from './CurriculumPanel';

// Requirement 18: the panel below sees every competency, always up to date.

const account = { userId: 'u1', username: 'alice', csrfToken: 'csrf-123' };
const competency = (id: string, name: string, status: Competency['status']) =>
  ({
    id,
    name,
    description: '',
    type: 'KNOWLEDGE',
    status,
    revision: 1,
  }) satisfies Competency;

it('hands all loaded competencies to its child, also a newly added one', async () => {
  const competencies = [
    competency('c1', 'Testing', 'ACTIVE'),
    competency('c2', 'Lifetimes', 'PAUSED'),
    competency('c3', 'Retired', 'ARCHIVED'),
  ];
  vi.stubGlobal(
    'fetch',
    vi.fn<typeof fetch>().mockImplementation(async (input, init) => {
      if (init?.method === 'POST') {
        competencies.push(competency('c4', 'Ownership', 'ACTIVE'));
        return Response.json({ id: 'c4' }, { status: 201 });
      }
      if (String(input) === '/api/v1/graph')
        return Response.json({ revision: 0, edges: [] });
      return Response.json(
        String(input).includes('/competencies') ? competencies : [],
      );
    }),
  );
  render(
    <CurriculumPanel account={account}>
      {(all) => (
        <p>
          Child sees {all.map(({ name, status }) => name + status).join(' ')}
        </p>
      )}
    </CurriculumPanel>,
  );
  // Nothing to hand over yet.
  expect(screen.getByText('Loading your skills…')).toBeVisible();
  expect(screen.queryByText(/^Child sees/)).toBeNull();
  expect(await screen.findByText(/^Child sees/)).toHaveTextContent(
    'Child sees TestingACTIVE LifetimesPAUSED RetiredARCHIVED',
  );

  const submit = screen.getByRole('button', { name: 'Add competency' });
  fireEvent.submit(submit);
  expect(await screen.findByText(/OwnershipACTIVE/)).toBeVisible();
});
