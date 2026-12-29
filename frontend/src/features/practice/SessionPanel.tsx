import {
  type FormEvent,
  type ReactNode,
  useEffect,
  useId,
  useState,
} from 'react';
import type { Account } from '../../shared/api/auth';
import type { Competency } from '../../shared/api/curriculum';
import { modes } from '../../shared/api/exercises';
import {
  abandonSession,
  completeSession,
  listSessions,
  outcomes,
  type Session,
  startSession,
} from '../../shared/api/sessions';
import {
  Alert,
  Choice,
  type Failure,
  Parts,
  sentence,
  TextField,
} from '../../shared/ui/form';
import { usePanel } from '../../shared/ui/usePanel';
import { Evidence, type Upload } from './Evidence';
import { CompetencyPicker, exerciseParts } from './parts';

const MAX_MINUTES = 1440;

const evidenceOf = (sessionId: string) => ({
  path: `sessions/${sessionId}/evidence`,
  label: 'Evidence',
  gone: 'This session no longer exists.',
});

const messages: Record<number, string> = {
  0: 'Could not reach the server.',
  400: 'Check the duration and the text length.',
  401: 'You are signed out. Reload the page to sign in.',
  404: 'This session no longer exists.',
  409: 'This session already ended elsewhere.',
};
const startMessages: Record<number, string> = {
  ...messages,
  404: 'This exercise or a competency is no longer available. Reload the page.',
  409: 'A session is already running.',
};
const finishMessages: Record<number, string> = {
  ...messages,
  401: 'You are signed out. Reload the page to sign in. Copy your reflection before you reload.',
  409: 'This session already ended elsewhere. Copy your reflection before you go back.',
};

/** `at` is `start`, `start-{exercise id}`, `finish` or `abandon`. */
function messageFor(status: number, at: string) {
  const known = at.startsWith('start')
    ? startMessages
    : at === 'finish'
      ? finishMessages
      : messages;
  return known[status] ?? 'Something went wrong. Try again.';
}

const titleOf = (session: Session) => session.title ?? 'Free practice';

function clock(milliseconds: number) {
  const total = Math.max(0, Math.floor(milliseconds / 1000));
  const two = (value: number) => String(value).padStart(2, '0');
  const hours = Math.floor(total / 3600);
  const minutes = Math.floor(total / 60) % 60;
  const seconds = two(total % 60);
  return hours
    ? `${hours}:${two(minutes)}:${seconds}`
    : `${minutes}:${seconds}`;
}

/** Display only: the server keeps the start. */
function Timer({ since }: { since: number }) {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const interval = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(interval);
  }, []);
  return (
    <p className="timer" role="timer">
      {clock(now - since)}
    </p>
  );
}

function FreePracticeForm({
  competencies,
  error,
  pending,
  onSubmit,
}: {
  competencies: Competency[];
  error: Failure;
  pending: boolean;
  onSubmit: (event: FormEvent<HTMLFormElement>) => void;
}) {
  const heading = useId();
  return (
    <form aria-labelledby={heading} onSubmit={onSubmit}>
      <h3 id={heading}>Free practice</h3>
      <Choice
        label="Mode"
        name="mode"
        options={modes}
        defaultValue="PRACTICE"
      />
      <CompetencyPicker competencies={competencies} linked={[]} />
      <Alert error={error} at="start" />
      <button type="submit" disabled={pending}>
        Start free practice
      </button>
    </form>
  );
}

/** `minutes` is what the timer showed, or null when that is more than a day. */
function FinishForm({
  minutes,
  error,
  pending,
  onSubmit,
  onBack,
}: {
  minutes: number | null;
  error: Failure;
  pending: boolean;
  onSubmit: (event: FormEvent<HTMLFormElement>) => void;
  onBack: () => void;
}) {
  const heading = useId();
  const duration = useId();
  const hint = useId();
  return (
    <form aria-labelledby={heading} onSubmit={onSubmit}>
      <h3 id={heading}>Finish session</h3>
      <div className="field">
        <label htmlFor={duration}>Duration (minutes)</label>
        <input
          id={duration}
          name="durationMinutes"
          type="number"
          min={1}
          max={MAX_MINUTES}
          defaultValue={minutes ?? undefined}
          required
          autoFocus
          aria-describedby={minutes === null ? hint : undefined}
        />
        {minutes === null && (
          <p id={hint} className="field-hint">
            This session ran for more than a day. Enter the minutes you
            practised.
          </p>
        )}
      </div>
      <Choice
        label="Result"
        name="outcome"
        options={['', ...outcomes]}
        defaultValue=""
      />
      <TextField
        label="Reflection"
        name="reflection"
        defaultValue={undefined}
        multiline
      />
      <Alert error={error} at="finish" />
      <div className="actions">
        <button type="submit" disabled={pending}>
          Save session
        </button>
        <button
          type="button"
          className="button-quiet"
          disabled={pending}
          onClick={onBack}
        >
          Back
        </button>
      </div>
    </form>
  );
}

function HistoryEntry({
  csrfToken,
  session,
  competencies,
  late,
  onUpload,
}: {
  csrfToken: string;
  session: Session;
  competencies: Competency[];
  late: Upload | undefined;
  onUpload: (upload: Upload) => void;
}) {
  const date = new Date(session.startedAt * 1000).toLocaleDateString(
    undefined,
    { dateStyle: 'medium' },
  );
  const result =
    session.status === 'ABANDONED'
      ? ['Abandoned']
      : [
          `${session.durationMinutes} min`,
          ...(session.outcome ? [sentence(session.outcome)] : []),
        ];
  return (
    <details>
      <summary>
        <h3>{titleOf(session)}</h3>
        <span className="status-detail">
          {[date, sentence(session.mode), ...result].join(' · ')}
        </span>
      </summary>
      <Parts
        parts={[
          ['Reflection', session.reflection],
          ...exerciseParts(session, competencies),
        ]}
      />
      <Evidence
        csrfToken={csrfToken}
        {...evidenceOf(session.id)}
        count={session.evidenceCount}
        late={late}
        onUpload={onUpload}
      />
    </details>
  );
}

/** What the exercises need to start a session. Without `start` none can be started now. */
export type SessionStart = {
  start?: (exerciseId: string) => void;
  error: Failure;
};

export function SessionPanel({
  account,
  competencies,
  children,
}: {
  account: Account;
  competencies: Competency[];
  children: (session: SessionStart) => ReactNode;
}) {
  // The session as it was when Finish was pressed, so a reload cannot remove typed text.
  const [finishing, setFinishing] = useState<{
    session: Session;
    minutes: number | null;
  } | null>(null);
  const [message, setMessage] = useState('');
  // The last upload of each session from its running section, which may be gone when it ends.
  const [uploads, setUploads] = useState<Record<string, Upload>>({});
  const {
    data: sessions,
    loadFailed,
    error,
    clearError,
    pending,
    prefix,
    byId,
    focusAfter,
    reload,
    write,
    retry,
  } = usePanel(listSessions, messageFor);

  const current =
    finishing?.session ?? sessions?.find(({ status }) => status === 'STARTED');
  // After a reload the control the message belongs to may be gone, or far from the focus.
  const displaced =
    error && (current ? error.at.startsWith('start') : error.at === 'abandon');
  const ended = (sessions ?? []).filter(({ status }) => status !== 'STARTED');

  // Seen in its own section while the session is running.
  const lost = ended.flatMap((session) => {
    const upload = uploads[session.id];
    return upload?.failure && session.id !== current?.id
      ? [
          {
            id: session.id,
            text: `${upload.name} was not added to the ended session ${titleOf(session)}. ${upload.failure}`,
          },
        ]
      : [];
  });

  function uploaded(id: string, upload: Upload) {
    setUploads((before) => ({ ...before, [id]: upload }));
    // The section may be gone, so the count comes from the sessions.
    if (!upload.failure) void reload();
  }

  /** Before a session ends: a failure so far was seen in its section, only a later one is lost. */
  function forget(id: string) {
    setUploads((before) =>
      Object.fromEntries(Object.entries(before).filter(([key]) => key !== id)),
    );
  }

  /** A file added in the history replaces the message about a lost one. */
  function recovered(id: string, upload: Upload) {
    setUploads((before) =>
      before[id]?.failure ? { ...before, [id]: upload } : before,
    );
  }

  function start(at: string, data: object) {
    setMessage('');
    setUploads({});
    void write(
      at,
      () => startSession(account.csrfToken, data),
      () => {},
      'heading',
    );
  }

  function startFree(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const data = new FormData(event.currentTarget);
    start('start', {
      mode: data.get('mode'),
      competencyIds: data.getAll('competencyIds'),
    });
  }

  function finish(session: Session) {
    const minutes = Math.max(
      1,
      Math.round((Date.now() - session.runningSince) / 60_000),
    );
    clearError();
    setMessage('');
    setFinishing({ session, minutes: minutes > MAX_MINUTES ? null : minutes });
  }

  function back() {
    focusAfter(() => byId('finish') ?? byId('heading'));
    clearError();
    setFinishing(null);
  }

  function complete(event: FormEvent<HTMLFormElement>, id: string) {
    event.preventDefault();
    const data = new FormData(event.currentTarget);
    const result = {
      durationMinutes: Number(data.get('durationMinutes')),
      outcome: data.get('outcome') || null,
      reflection: data.get('reflection'),
    };
    forget(id);
    void write(
      'finish',
      () => completeSession(account.csrfToken, id, result),
      () => {
        setFinishing(null);
        setMessage('Session saved.');
      },
      'heading',
    );
  }

  function abandon(id: string) {
    forget(id);
    void write(
      'abandon',
      () => abandonSession(account.csrfToken, id),
      () => setMessage('Session abandoned.'),
      'heading',
    );
  }

  return (
    <>
      <section className="status-card" aria-labelledby={`${prefix}-heading`}>
        <h2 id={`${prefix}-heading`} tabIndex={-1}>
          Practice session
        </h2>
        <div aria-live="polite">
          {message && <p className="status-detail">{message}</p>}
        </div>
        {lost.map(({ id, text }) => (
          <p key={id} className="form-error" role="alert">
            {text}
          </p>
        ))}
        {displaced && <Alert error={error} at={error.at} />}
        {loadFailed && (
          <div className="field">
            <p className="form-error" role="alert">
              Could not load your sessions.
            </p>
            <button
              type="button"
              id={`${prefix}-retry`}
              disabled={pending}
              onClick={() => void retry('heading')}
            >
              Retry loading sessions
            </button>
          </div>
        )}
        {!sessions && !loadFailed && (
          <p className="status-detail">Loading your sessions…</p>
        )}
        {sessions && (
          <>
            {current ? (
              <>
                <h3>{titleOf(current)}</h3>
                <p className="status-detail">
                  {`${sentence(current.mode)} · started ${new Date(
                    current.startedAt * 1000,
                  ).toLocaleTimeString(undefined, { timeStyle: 'short' })}`}
                </p>
                <Timer since={current.runningSince} />
                <Parts parts={exerciseParts(current, competencies)} />
                <Evidence
                  key={current.id}
                  csrfToken={account.csrfToken}
                  {...evidenceOf(current.id)}
                  count={current.evidenceCount}
                  onUpload={(upload) => uploaded(current.id, upload)}
                />
                {finishing ? (
                  <FinishForm
                    minutes={finishing.minutes}
                    error={error}
                    pending={pending}
                    onSubmit={(event) => complete(event, current.id)}
                    onBack={back}
                  />
                ) : (
                  <>
                    <p className="status-detail">
                      Finish or abandon this session before you start another.
                    </p>
                    <Alert error={error} at="abandon" />
                    <div className="actions">
                      <button
                        type="button"
                        id={`${prefix}-finish`}
                        disabled={pending}
                        onClick={() => finish(current)}
                      >
                        Finish
                      </button>
                      <button
                        type="button"
                        className="button-quiet"
                        disabled={pending}
                        onClick={() => abandon(current.id)}
                      >
                        Abandon
                      </button>
                    </div>
                  </>
                )}
              </>
            ) : (
              <FreePracticeForm
                competencies={competencies}
                error={error}
                pending={pending}
                onSubmit={startFree}
              />
            )}
            {ended.length > 0 && (
              <details className="history">
                <summary>
                  <h3>{`History (${ended.length})`}</h3>
                </summary>
                <ul className="item-list">
                  {ended.map((session) => (
                    <li key={session.id}>
                      <HistoryEntry
                        csrfToken={account.csrfToken}
                        session={session}
                        competencies={competencies}
                        late={uploads[session.id]}
                        onUpload={(upload) => {
                          // A failure is shown in the entry itself.
                          if (!upload.failure) recovered(session.id, upload);
                        }}
                      />
                    </li>
                  ))}
                </ul>
              </details>
            )}
            {sessions.length === 0 && (
              <p className="status-detail history">No sessions yet.</p>
            )}
          </>
        )}
      </section>
      {children({
        ...(sessions &&
          !current &&
          !pending && {
            start: (exerciseId: string) =>
              start(`start-${exerciseId}`, { exerciseId }),
          }),
        error: displaced ? null : error,
      })}
    </>
  );
}
