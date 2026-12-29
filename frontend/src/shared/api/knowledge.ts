import { array, list, number, oneOf, text } from './http';

export const kinds = ['LINK', 'BOOK', 'NOTE', 'QUESTION'] as const;
export const knowledgeStatuses = [
  'INBOX',
  'SAVED',
  'IN_PROGRESS',
  'COMPLETED',
  'ARCHIVED',
] as const;

export type Kind = (typeof kinds)[number];

export type KnowledgeItem = {
  id: string;
  kind: Kind;
  title: string;
  source: string;
  body: string;
  status: (typeof knowledgeStatuses)[number];
  revision: number;
  tags: string[];
  competencyIds: string[];
  fileCount: number;
};

/** Every item, newest first. */
export async function listKnowledge(
  signal?: AbortSignal,
): Promise<KnowledgeItem[]> {
  return (await list('knowledge', signal)).map((data) => ({
    id: text(data['id']),
    kind: oneOf(kinds, data['kind']),
    title: text(data['title']),
    source: text(data['source']),
    body: text(data['body']),
    status: oneOf(knowledgeStatuses, data['status']),
    revision: number(data['revision']),
    tags: array(data['tags']).map(text),
    competencyIds: array(data['competencyIds']).map(text),
    fileCount: number(data['fileCount']),
  }));
}
