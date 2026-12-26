import { modes } from './exercises';
import { array, list, number, oneOf, text, write } from './http';

export const outcomes = ['STRUGGLED', 'MOSTLY_WORKED', 'CONFIDENT'] as const;
const sessionStatuses = ['STARTED', 'COMPLETED', 'ABANDONED'] as const;

/** A practice session. The exercise texts are those from its start. */
export type Session = {
  id: string;
  status: (typeof sessionStatuses)[number];
  mode: (typeof modes)[number];
  /** Unix seconds. */
  startedAt: number;
  /** The start on this device's clock, in milliseconds. Only of use while running. */
  runningSince: number;
  durationMinutes: number | null;
  outcome: (typeof outcomes)[number] | null;
  reflection: string;
  competencyIds: string[];
  /** Null for free practice. */
  title: string | null;
  instructions: string;
  materials: string;
  successCriteria: string;
};

const optional = <T>(read: (value: unknown) => T, value: unknown) =>
  value === null ? null : read(value);

export async function listSessions(signal?: AbortSignal): Promise<Session[]> {
  return (await list('sessions', signal)).map((data) => ({
    id: text(data['id']),
    status: oneOf(sessionStatuses, data['status']),
    mode: oneOf(modes, data['mode']),
    startedAt: number(data['startedAt']),
    runningSince: Date.now() - number(data['elapsedSeconds']) * 1000,
    durationMinutes: optional(number, data['durationMinutes']),
    outcome: optional((value) => oneOf(outcomes, value), data['outcome']),
    reflection: text(data['reflection']),
    competencyIds: array(data['competencyIds']).map(text),
    title: optional(text, data['title']),
    instructions: text(data['instructions']),
    materials: text(data['materials']),
    successCriteria: text(data['successCriteria']),
  }));
}

/** `data` holds `exerciseId`, or `mode` and `competencyIds` for free practice. */
export const startSession = (csrfToken: string, data: object) =>
  write(csrfToken, 'POST', 'sessions', data);

export const completeSession = (csrfToken: string, id: string, data: object) =>
  write(csrfToken, 'POST', `sessions/${id}/complete`, data);

export const abandonSession = (csrfToken: string, id: string) =>
  write(csrfToken, 'POST', `sessions/${id}/abandon`);
