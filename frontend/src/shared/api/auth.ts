export type Account = { userId: string; username: string; csrfToken: string };

/** `status` is the HTTP status, or 0 when the server could not be reached. */
export class ApiFailure extends Error {
  readonly status: number;

  constructor(status: number) {
    super(`request failed with status ${status}`);
    this.status = status;
  }
}

async function request(path: string, init: RequestInit): Promise<Response> {
  let response: Response;
  try {
    response = await fetch(`/api/v1/auth/${path}`, {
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

async function body(response: Response): Promise<Record<string, unknown>> {
  const data: unknown = await response.json().catch(() => null);
  if (typeof data !== 'object' || data === null)
    throw new ApiFailure(response.status);
  return { ...data };
}

async function account(response: Response): Promise<Account> {
  const { userId, username, csrfToken } = await body(response);
  if (
    typeof userId !== 'string' ||
    typeof username !== 'string' ||
    typeof csrfToken !== 'string'
  )
    throw new ApiFailure(response.status);
  return { userId, username, csrfToken };
}

export async function setupRequired(signal: AbortSignal): Promise<boolean> {
  const response = await request('setup', { signal });
  const { required } = await body(response);
  if (typeof required !== 'boolean') throw new ApiFailure(response.status);
  return required;
}

/** Null when nobody is signed in. */
export async function currentAccount(
  signal: AbortSignal,
): Promise<Account | null> {
  try {
    return await account(await request('session', { signal }));
  } catch (error) {
    if (error instanceof ApiFailure && error.status === 401) return null;
    throw error;
  }
}

function post(path: string, data: object): Promise<Response> {
  return request(path, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(data),
  });
}

export async function createAccount(data: {
  setupToken: string;
  username: string;
  password: string;
}): Promise<Account> {
  return account(await post('setup', data));
}

export async function signIn(data: {
  username: string;
  password: string;
}): Promise<Account> {
  return account(await post('login', data));
}

export async function signOut(csrfToken: string): Promise<void> {
  await request('logout', {
    method: 'POST',
    headers: { 'X-CSRF-Token': csrfToken },
  });
}
