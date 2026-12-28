import { type CompetencyType, dimensions } from './curriculum';
import {
  array,
  body,
  flag,
  number,
  oneOf,
  optional,
  record,
  request,
  text,
  write,
} from './http';

export type Dimension = (typeof dimensions)[number];

/** What a competency of each type can be assessed in. */
export const assessable: Record<CompetencyType, readonly Dimension[]> = {
  KNOWLEDGE: ['UNDERSTANDING'],
  PRACTICAL: ['APPLICATION'],
  MIXED: dimensions,
};

/** `level` is 1 to 5. */
export type Criterion = {
  dimension: Dimension;
  level: number;
  description: string;
};
/** A save names the `version` it is based on. */
export type Rubric = { version: number; criteria: Criterion[] };

/** `level` is 0 to 5. `criteria` is a copy from when it was confirmed. */
export type Assessment = {
  id: string;
  dimension: Dimension;
  level: number;
  rubricVersion: number;
  notes: string;
  evidence: string;
  createdAt: number;
  criteria: { level: number; description: string; met: boolean }[];
};
/** A new assessment names the `revision` it is based on. */
export type Mastery = {
  revision: number;
  /** `null` is not assessed, which is not level 0. */
  levels: Record<Dimension, number | null>;
  /** Newest first. */
  assessments: Assessment[];
};
export type NewAssessment = {
  dimension: Dimension;
  level: number;
  rubricVersion: number;
  revision: number;
  /** Positions in the rubric. */
  metCriteria: number[];
  notes: string;
  evidence: string;
};

const read = (competencyId: string, part: string, signal?: AbortSignal) =>
  request(`competencies/${competencyId}/${part}`, { signal: signal ?? null });

export async function getRubric(
  competencyId: string,
  signal?: AbortSignal,
): Promise<Rubric> {
  const response = await read(competencyId, 'rubric', signal);
  const data = await body(response);
  return {
    version: number(data['version']),
    criteria: array(data['criteria'])
      .map((entry) => record(entry, response.status))
      .map((criterion) => ({
        dimension: oneOf(dimensions, criterion['dimension']),
        level: number(criterion['level']),
        description: text(criterion['description']),
      })),
  };
}

export function saveRubric(
  csrfToken: string,
  competencyId: string,
  rubric: Rubric,
): Promise<void> {
  return write(csrfToken, 'PUT', `competencies/${competencyId}/rubric`, rubric);
}

export async function getAssessments(
  competencyId: string,
  signal?: AbortSignal,
): Promise<Mastery> {
  const response = await read(competencyId, 'assessments', signal);
  const data = await body(response);
  return {
    revision: number(data['revision']),
    levels: {
      UNDERSTANDING: optional(number, data['understandingLevel']),
      APPLICATION: optional(number, data['applicationLevel']),
    },
    assessments: array(data['assessments'])
      .map((entry) => record(entry, response.status))
      .map((entry) => ({
        id: text(entry['id']),
        dimension: oneOf(dimensions, entry['dimension']),
        level: number(entry['level']),
        rubricVersion: number(entry['rubricVersion']),
        notes: text(entry['notes']),
        evidence: text(entry['evidence']),
        createdAt: number(entry['createdAt']),
        criteria: array(entry['criteria'])
          .map((item) => record(item, response.status))
          .map((criterion) => ({
            level: number(criterion['level']),
            description: text(criterion['description']),
            met: flag(criterion['met']),
          })),
      })),
  };
}

/** Call it only after the user confirmed: the assessment cannot be changed or deleted. */
export function confirmAssessment(
  csrfToken: string,
  competencyId: string,
  assessment: NewAssessment,
): Promise<void> {
  return write(csrfToken, 'POST', `competencies/${competencyId}/assessments`, {
    ...assessment,
    confirmed: true,
  });
}
