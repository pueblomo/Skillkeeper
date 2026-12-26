import {
  type FormEvent,
  type ReactNode,
  useEffect,
  useRef,
  useState,
} from 'react';
import {
  type Account,
  ApiFailure,
  createAccount,
  currentAccount,
  setupRequired,
  signIn,
  signOut,
} from '../../shared/api/auth';

type View =
  | { name: 'loading' | 'unavailable' | 'setup' | 'signIn' }
  | { name: 'signedIn'; account: Account };

const headings: Record<View['name'], string> = {
  loading: 'Account',
  unavailable: 'Account',
  setup: 'Create your account',
  signIn: 'Sign in',
  signedIn: 'Account',
};

const messages: Record<number, string> = {
  0: 'Could not reach the server. Check your connection, then try again.',
  400: 'Invalid input. Use 3–64 characters for the username and 12–128 for the password.',
  401: 'Wrong username or password.',
  403: 'The setup token was not accepted. Check SKILLKEEPER_SETUP_TOKEN on the server.',
  429: 'Too many attempts. Wait a minute, then try again.',
};

const statusOf = (error: unknown) =>
  error instanceof ApiFailure ? error.status : undefined;

function value(data: FormData, name: string): string {
  const entry = data.get(name);
  return typeof entry === 'string' ? entry : '';
}

function Field({
  label,
  name,
  hint,
  ...input
}: React.InputHTMLAttributes<HTMLInputElement> & {
  label: string;
  name: string;
  hint?: string | undefined;
}) {
  const id = `auth-${name}`;
  return (
    <div className="field">
      <label htmlFor={id}>{label}</label>
      <input
        {...input}
        id={id}
        name={name}
        required
        aria-describedby={hint ? `${id}-hint` : undefined}
      />
      {hint && (
        <p className="field-hint" id={`${id}-hint`}>
          {hint}
        </p>
      )}
    </div>
  );
}

export function AuthPanel({
  children,
}: {
  /** Drawn below the card while someone is signed in. */
  children?: (account: Account) => ReactNode;
}) {
  const [view, setView] = useState<View>({ name: 'loading' });
  const [error, setError] = useState<string | null>(null);
  const [pending, setPending] = useState(false);
  const [attempt, setAttempt] = useState(0);
  const heading = useRef<HTMLHeadingElement>(null);
  // Focus follows view changes the user caused, never the first load.
  const moveFocus = useRef(false);
  // Disabling a focused button drops focus; this is the one to give it back to.
  const pressed = useRef<HTMLButtonElement | null>(null);

  useEffect(() => {
    const controller = new AbortController();
    const load = async (): Promise<View> => {
      if (await setupRequired(controller.signal)) return { name: 'setup' };
      const account = await currentAccount(controller.signal);
      return account ? { name: 'signedIn', account } : { name: 'signIn' };
    };
    void load()
      .catch((): View => ({ name: 'unavailable' }))
      .then((next) => {
        if (!controller.signal.aborted) setView(next);
      });
    return () => controller.abort();
  }, [attempt]);

  useEffect(() => {
    if (moveFocus.current && view.name !== 'loading') {
      moveFocus.current = false;
      heading.current?.focus();
    }
  }, [view]);

  useEffect(() => {
    const button = pressed.current;
    if (pending || !button) return;
    pressed.current = null;
    // Skipped if the view replaced the button or the user moved focus.
    if (button.isConnected && document.activeElement === document.body)
      button.focus();
  }, [pending]);

  function show(next: View) {
    moveFocus.current = true;
    setView(next);
  }

  async function run(action: () => Promise<void>) {
    const focused = document.activeElement;
    pressed.current = focused instanceof HTMLButtonElement ? focused : null;
    setPending(true);
    setError(null);
    try {
      await action();
    } finally {
      setPending(false);
    }
  }

  function retry() {
    show({ name: 'loading' });
    setAttempt((previous) => previous + 1);
  }

  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const data = new FormData(event.currentTarget);
    const credentials = {
      username: value(data, 'username'),
      password: value(data, 'password'),
    };
    void run(async () => {
      try {
        const account =
          view.name === 'setup'
            ? await createAccount({
                setupToken: value(data, 'setupToken'),
                ...credentials,
              })
            : await signIn(credentials);
        show({ name: 'signedIn', account });
      } catch (failure) {
        const status = statusOf(failure);
        if (status === 409) {
          show({ name: 'signIn' });
          setError('An account already exists. Sign in instead.');
        } else {
          setError(
            messages[status ?? -1] ?? 'Something went wrong. Try again.',
          );
        }
      }
    });
  }

  function leave(csrfToken: string) {
    void run(async () => {
      try {
        await signOut(csrfToken);
        show({ name: 'signIn' });
      } catch (failure) {
        if (statusOf(failure) === 401) show({ name: 'signIn' });
        else
          setError(
            'Could not sign out. You are still signed in. Reload the page if this continues.',
          );
      }
    });
  }

  const alert = error && (
    <p className="form-error" role="alert">
      {error}
    </p>
  );
  const setup = view.name === 'setup';

  return (
    <>
      <section className="status-card auth-card" aria-labelledby="auth-heading">
        <h2 id="auth-heading" ref={heading} tabIndex={-1}>
          {headings[view.name]}
        </h2>
        {view.name === 'loading' && (
          <p className="status-detail">Checking sign-in…</p>
        )}
        {view.name === 'unavailable' && (
          <>
            <p className="form-error" role="alert">
              Sign-in is unavailable. Check your server connection.
            </p>
            <button type="button" onClick={retry}>
              Retry sign-in
            </button>
          </>
        )}
        {(view.name === 'setup' || view.name === 'signIn') && (
          // The key keeps typed values from carrying over between the two forms.
          <form key={view.name} method="post" onSubmit={submit}>
            {setup && (
              <Field
                label="Setup token"
                name="setupToken"
                type="password"
                autoComplete="off"
                hint="The SKILLKEEPER_SETUP_TOKEN value set on the server."
              />
            )}
            <Field
              label="Username"
              name="username"
              type="text"
              autoComplete="username"
              autoCapitalize="none"
              spellCheck={false}
              minLength={setup ? 3 : undefined}
              hint={setup ? '3–64 characters.' : undefined}
            />
            <Field
              label="Password"
              name="password"
              type="password"
              autoComplete={setup ? 'new-password' : 'current-password'}
              minLength={setup ? 12 : undefined}
              hint={setup ? '12–128 characters.' : undefined}
            />
            {alert}
            <button type="submit" disabled={pending}>
              {setup ? 'Create account' : 'Sign in'}
            </button>
          </form>
        )}
        {view.name === 'signedIn' && (
          <>
            <p>Signed in as {view.account.username}</p>
            {alert}
            <button
              type="button"
              disabled={pending}
              onClick={() => leave(view.account.csrfToken)}
            >
              Sign out
            </button>
          </>
        )}
      </section>
      {view.name === 'signedIn' && children?.(view.account)}
    </>
  );
}
