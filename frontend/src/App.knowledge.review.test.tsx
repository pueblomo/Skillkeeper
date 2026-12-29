import { fireEvent, render, screen } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { KnowledgePanel } from './features/knowledge/KnowledgePanel';
import { Markdown } from './shared/ui/Markdown';

const show = (source: string) =>
  render(<Markdown source={source} top={5} />).container;

it('keeps what was typed around fences, numbers and parentheses', () => {
  const view = show(
    [
      '```npm test``` runs it',
      '',
      '# Steps',
      '2024. We moved.',
      '',
      '(see http://x.example/A_(b))',
    ].join('\n'),
  );
  expect(view.querySelector('pre')).toBeNull();
  expect(view).toHaveTextContent('npm test');
  expect(view.querySelector('h5')).toHaveTextContent('Steps');
  expect(view.querySelector('ol')).toHaveAttribute('start', '2024');
  expect(view.querySelector('a')).toHaveAttribute(
    'href',
    'http://x.example/A_(b)',
  );
});

it('keeps a failed upload visible after its Files section is gone', async () => {
  const item = {
    id: 'k1',
    kind: 'NOTE',
    title: 'Draft',
    source: '',
    body: 'text',
    status: 'INBOX',
    tags: [],
    competencyIds: [],
    fileCount: 0,
    revision: 1,
    createdAt: 1,
    updatedAt: 1,
  };
  let answer: (response: Response) => void = () => {};
  vi.stubGlobal('fetch', (url: string, init?: RequestInit) => {
    if (init?.method === 'POST')
      return new Promise<Response>((resolve) => (answer = resolve));
    return Promise.resolve(
      Response.json(
        url.endsWith('/files')
          ? { items: [], maxBytes: 1000, extensions: ['txt'] }
          : [item],
      ),
    );
  });
  render(
    <KnowledgePanel
      account={{ userId: 'u', username: 'alice', csrfToken: 'c' }}
      competencies={[]}
    />,
  );
  fireEvent.click(await screen.findByText('Files (0)'));
  const input = await screen.findByLabelText('Add a file');
  fireEvent.change(input, {
    target: { files: [new File(['x'], 'a.txt')] },
  });
  const form = input.closest('form');
  if (!form) throw new Error('no upload form');
  fireEvent.submit(form);
  fireEvent.click(screen.getByRole('button', { name: 'Edit Draft' }));
  fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));
  answer(Response.json({ error: 'unsupported' }, { status: 415 }));
  expect(await screen.findByRole('alert')).toHaveTextContent(
    'a.txt was not added to Draft.',
  );
});

it('closes a long fence only with one as long', () => {
  const view = show(['````', '```', 'code', '```', '````', 'after'].join('\n'));
  expect(view.querySelector('pre')?.textContent).toBe('```\ncode\n```');
  expect(view.querySelector('p')).toHaveTextContent('after');
});
