import {
  array,
  body,
  list,
  number,
  oneOf,
  optional,
  record,
  request,
  text,
  write,
} from './http';

export const priorities = ['LOW', 'NORMAL', 'HIGH'] as const;
export const statuses = ['ACTIVE', 'PAUSED', 'ARCHIVED'] as const;
export const competencyTypes = ['KNOWLEDGE', 'PRACTICAL', 'MIXED'] as const;

/** What a prerequisite can recommend. */
export const dimensions = ['UNDERSTANDING', 'APPLICATION'] as const;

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
export type Recommendation = {
  requiredDimension: (typeof dimensions)[number] | null;
  /** 1 to 5, only together with a dimension. */
  recommendedLevel: number | null;
};
/** `prerequisiteId` is recommended before `competencyId`. */
export type Prerequisite = Recommendation & {
  competencyId: string;
  prerequisiteId: string;
};
/** Every edit names the `revision` it is based on. */
export type Graph = { revision: number; edges: Prerequisite[] };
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

export async function getGraph(signal?: AbortSignal): Promise<Graph> {
  const response = await request('graph', { signal: signal ?? null });
  const data = await body(response);
  return {
    revision: number(data['revision']),
    edges: array(data['edges'])
      .map((entry) => record(entry, response.status))
      .map((edge) => ({
        competencyId: text(edge['competencyId']),
        prerequisiteId: text(edge['prerequisiteId']),
        requiredDimension: optional(
          (value) => oneOf(dimensions, value),
          edge['requiredDimension'],
        ),
        recommendedLevel: optional(number, edge['recommendedLevel']),
      })),
  };
}

export function addPrerequisite(
  csrfToken: string,
  competencyId: string,
  data: Recommendation & { prerequisiteId: string; graphRevision: number },
): Promise<void> {
  return write(
    csrfToken,
    'POST',
    `competencies/${competencyId}/prerequisites`,
    data,
  );
}

export function removePrerequisite(
  csrfToken: string,
  competencyId: string,
  prerequisiteId: string,
  revision: number,
): Promise<void> {
  return write(
    csrfToken,
    'DELETE',
    `competencies/${competencyId}/prerequisites/${prerequisiteId}?revision=${revision}`,
  );
}
