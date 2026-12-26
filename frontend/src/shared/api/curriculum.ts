import { ApiFailure, record, request } from './http';

export const priorities = ['LOW', 'NORMAL', 'HIGH'] as const;
export const statuses = ['ACTIVE', 'PAUSED', 'ARCHIVED'] as const;
export const competencyTypes = ['KNOWLEDGE', 'PRACTICAL', 'MIXED'] as const;

export type Priority = (typeof priorities)[number];
export type Status = (typeof statuses)[number];
export type CompetencyType = (typeof competencyTypes)[number];

type Item = {
  id: string;
  name: string;
  description: string;
  status: Status;
  revision: number;
};
export type Skill = Item & {
  targetDescription: string;
  priority: Priority;
  competencyIds: string[];
};
export type Competency = Item & { type: CompetencyType };
export type Collection = 'skills' | 'competencies';

function text(value: unknown): string {
  if (typeof value !== 'string') throw new ApiFailure(200);
  return value;
}

function oneOf<T extends string>(options: readonly T[], value: unknown): T {
  const found = options.find((option) => option === value);
  if (found === undefined) throw new ApiFailure(200);
  return found;
}

function array(value: unknown): unknown[] {
  if (!Array.isArray(value)) throw new ApiFailure(200);
  return value;
}

function item(data: Record<string, unknown>): Item {
  const { revision } = data;
  if (typeof revision !== 'number') throw new ApiFailure(200);
  return {
    id: text(data['id']),
    name: text(data['name']),
    description: text(data['description']),
    status: oneOf(statuses, data['status']),
    revision,
  };
}

async function list(
  collection: Collection,
  signal: AbortSignal | undefined,
): Promise<Record<string, unknown>[]> {
  const response = await request(`${collection}?status=ALL`, {
    signal: signal ?? null,
  });
  const data: unknown = await response.json().catch(() => null);
  return array(data).map((entry) => record(entry, response.status));
}

export async function listSkills(signal?: AbortSignal): Promise<Skill[]> {
  return (await list('skills', signal)).map((data) => ({
    ...item(data),
    targetDescription: text(data['targetDescription']),
    priority: oneOf(priorities, data['priority']),
    competencyIds: array(data['competencyIds']).map(text),
  }));
}

export async function listCompetencies(
  signal?: AbortSignal,
): Promise<Competency[]> {
  return (await list('competencies', signal)).map((data) => ({
    ...item(data),
    type: oneOf(competencyTypes, data['type']),
  }));
}

async function write(
  csrfToken: string,
  method: 'POST' | 'PUT' | 'DELETE',
  path: string,
  data?: object,
): Promise<void> {
  await request(path, {
    method,
    headers: {
      'X-CSRF-Token': csrfToken,
      ...(data && { 'Content-Type': 'application/json' }),
    },
    body: data ? JSON.stringify(data) : null,
  });
}

/** Creates the item, or updates the one with `id`. */
export function save(
  csrfToken: string,
  collection: Collection,
  data: object,
  id?: string,
): Promise<void> {
  return id === undefined
    ? write(csrfToken, 'POST', collection, data)
    : write(csrfToken, 'PUT', `${collection}/${id}`, data);
}

export function link(
  csrfToken: string,
  skillId: string,
  competencyId: string,
): Promise<void> {
  return write(csrfToken, 'POST', `skills/${skillId}/competencies`, {
    competencyId,
  });
}

export function unlink(
  csrfToken: string,
  skillId: string,
  competencyId: string,
): Promise<void> {
  return write(
    csrfToken,
    'DELETE',
    `skills/${skillId}/competencies/${competencyId}`,
  );
}
