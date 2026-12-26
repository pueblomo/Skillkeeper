import { array, list, number, oneOf, text, write } from './http';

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

function item(data: Record<string, unknown>): Item {
  return {
    id: text(data['id']),
    name: text(data['name']),
    description: text(data['description']),
    status: oneOf(statuses, data['status']),
    revision: number(data['revision']),
  };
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
