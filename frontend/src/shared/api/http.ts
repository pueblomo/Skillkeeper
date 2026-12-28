/**
 * `status` is the HTTP status, or 0 when the server could not be reached. `code` is the server's
 * name for the reason, or empty.
 */
export class ApiFailure extends Error {
  readonly status: number;
  readonly code: string;

  constructor(status: number, code = '') {
    super(`request failed with status ${status}`);
    this.status = status;
    this.code = code;
  }
}

/** `path` is relative to `/api/v1/`. */
export async function request(
  path: string,
  init: RequestInit,
): Promise<Response> {
  let response: Response;
  try {
    response = await fetch(`/api/v1/${path}`, {
      ...init,
      cache: 'no-store',
      credentials: 'same-origin',
    });
  } catch {
    throw new ApiFailure(0);
  }
  if (!response.ok) {
    const data: { error?: unknown } | null = await response
      .json()
      .catch(() => null);
    const code = data?.error;
    throw new ApiFailure(response.status, typeof code === 'string' ? code : '');
  }
  return response;
}

/** `value` as an object, or the response counts as failed. */
export function record(
  value: unknown,
  status: number,
): Record<string, unknown> {
  if (typeof value !== 'object' || value === null) throw new ApiFailure(status);
  return { ...value };
}

export async function body(
  response: Response,
): Promise<Record<string, unknown>> {
  const data: unknown = await response.json().catch(() => null);
  return record(data, response.status);
}

// Guards: a value of another type means the response counts as failed.

export function text(value: unknown): string {
  if (typeof value !== 'string') throw new ApiFailure(200);
  return value;
}

export function number(value: unknown): number {
  if (typeof value !== 'number') throw new ApiFailure(200);
  return value;
}

export function flag(value: unknown): boolean {
  if (typeof value !== 'boolean') throw new ApiFailure(200);
  return value;
}

export function oneOf<T extends string>(
  options: readonly T[],
  value: unknown,
): T {
  const found = options.find((option) => option === value);
  if (found === undefined) throw new ApiFailure(200);
  return found;
}

export function array(value: unknown): unknown[] {
  if (!Array.isArray(value)) throw new ApiFailure(200);
  return value;
}

export const optional = <T>(read: (value: unknown) => T, value: unknown) =>
  value === null ? null : read(value);

/** Every item of the collection, whatever its status. */
export async function list(
  collection: string,
  signal: AbortSignal | undefined,
): Promise<Record<string, unknown>[]> {
  const response = await request(`${collection}?status=ALL`, {
    signal: signal ?? null,
  });
  const data: unknown = await response.json().catch(() => null);
  return array(data).map((entry) => record(entry, response.status));
}

export async function write(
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
  collection: string,
  data: object,
  id?: string,
): Promise<void> {
  return id === undefined
    ? write(csrfToken, 'POST', collection, data)
    : write(csrfToken, 'PUT', `${collection}/${id}`, data);
}
