import { ApiFailure, body, request } from './http';

export { ApiFailure };

export type Account = { userId: string; username: string; csrfToken: string };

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
  const response = await request('auth/setup', { signal });
  const { required } = await body(response);
  if (typeof required !== 'boolean') throw new ApiFailure(response.status);
  return required;
}

/** Null when nobody is signed in. */
export async function currentAccount(
  signal: AbortSignal,
): Promise<Account | null> {
  try {
    return await account(await request('auth/session', { signal }));
  } catch (error) {
    if (error instanceof ApiFailure && error.status === 401) return null;
    throw error;
  }
}

function post(path: string, data: object): Promise<Response> {
  return request(`auth/${path}`, {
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
  await request('auth/logout', {
    method: 'POST',
    headers: { 'X-CSRF-Token': csrfToken },
  });
}
