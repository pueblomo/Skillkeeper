/** `status` is the HTTP status, or 0 when the server could not be reached. */
export class ApiFailure extends Error {
  readonly status: number;

  constructor(status: number) {
    super(`request failed with status ${status}`);
    this.status = status;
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
  if (!response.ok) throw new ApiFailure(response.status);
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
