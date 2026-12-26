import { array, list, number, oneOf, text } from './http';

export const modes = ['LEARN', 'PRACTICE', 'REVIEW', 'APPLY'] as const;
export const difficulties = ['EASY', 'MEDIUM', 'HARD'] as const;
export const exerciseStatuses = ['ACTIVE', 'ARCHIVED'] as const;

export type Exercise = {
  id: string;
  title: string;
  instructions: string;
  mode: (typeof modes)[number];
  durationMinutes: number;
  difficulty: (typeof difficulties)[number];
  materials: string;
  successCriteria: string;
  status: (typeof exerciseStatuses)[number];
  revision: number;
  competencyIds: string[];
};

export async function listExercises(signal?: AbortSignal): Promise<Exercise[]> {
  return (await list('exercises', signal)).map((data) => ({
    id: text(data['id']),
    title: text(data['title']),
    instructions: text(data['instructions']),
    mode: oneOf(modes, data['mode']),
    durationMinutes: number(data['durationMinutes']),
    difficulty: oneOf(difficulties, data['difficulty']),
    materials: text(data['materials']),
    successCriteria: text(data['successCriteria']),
    status: oneOf(exerciseStatuses, data['status']),
    revision: number(data['revision']),
    competencyIds: array(data['competencyIds']).map(text),
  }));
}
