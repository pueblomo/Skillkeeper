import {
  type FormEvent,
  useCallback,
  useEffect,
  useId,
  useRef,
  useState,
} from 'react';
import type { Account } from '../../shared/api/auth';
import {
  type Collection,
  type Competency,
  competencyTypes,
  link,
  listCompetencies,
  listSkills,
  priorities,
  save,
  type Skill,
  type Status,
  statuses,
  unlink,
} from '../../shared/api/curriculum';
import { ApiFailure } from '../../shared/api/http';

/** `at` names the form or control the message belongs to. */
type Failure = { at: string; message: string } | null;

const messages: Record<number, string> = {
  0: 'Could not reach the server.',
  400: 'Check the name and text lengths.',
  401: 'Your session ended. Reload the page to sign in.',
};

function messageFor(status: number, at: string): string {
  if (status === 409)
    return at.startsWith('member-')
      ? 'Already linked.'
      : 'Changed elsewhere. Cancel and edit again.';
  return messages[status] ?? 'Something went wrong. Try again.';
}

const sentence = (value: string) =>
  value.charAt(0) + value.slice(1).toLowerCase();

const suffix = (status: Status) =>
  status === 'ACTIVE' ? '' : ` (${status.toLowerCase()})`;

function Alert({ error, at }: { error: Failure; at: string }) {
  if (error?.at !== at) return null;
  return (
    <p className="form-error" role="alert">
      {error.message}
    </p>
  );
}

function TextField({
  label,
  multiline,
  ...field
}: {
  label: string;
  name: string;
  defaultValue: string | undefined;
  multiline?: boolean;
  required?: boolean;
  autoFocus?: boolean;
}) {
  const id = useId();
  return (
    <div className="field">
      <label htmlFor={id}>{label}</label>
      {multiline ? (
        <textarea id={id} rows={3} {...field} />
      ) : (
        <input id={id} type="text" {...field} />
      )}
    </div>
  );
}

function Choice({
  label,
  options,
  ...select
}: {
  label: string;
  name: string;
  options: readonly string[];
  defaultValue: string;
}) {
  const id = useId();
  return (
    <div className="field">
      <label htmlFor={id}>{label}</label>
      <select id={id} {...select}>
        {options.map((option) => (
          <option key={option} value={option}>
            {sentence(option)}
          </option>
        ))}
      </select>
    </div>
  );
}

/** Creates an item, or edits `item`. Field names are the API's. */
function ItemForm({
  kind,
  item,
  error,
  pending,
  onSubmit,
  onCancel,
}: {
  kind: 'skill' | 'competency';
  item?: Skill | Competency;
  error: Failure;
  pending: boolean;
  onSubmit: (event: FormEvent<HTMLFormElement>) => void;
  onCancel?: () => void;
}) {
  const heading = useId();
  const skill = item && 'priority' in item ? item : undefined;
  const competency = item && 'type' in item ? item : undefined;
  return (
    <form
      className={item ? undefined : 'new-item'}
      aria-labelledby={heading}
      onSubmit={onSubmit}
    >
      <h3 id={heading}>
        {item ? 'Edit' : 'New'} {kind}
      </h3>
      <TextField
        label="Name"
        name="name"
        defaultValue={item?.name}
        required
        autoFocus={item !== undefined}
      />
      <TextField
        label="Description"
        name="description"
        defaultValue={item?.description}
        multiline
      />
      {kind === 'skill' ? (
        <>
          <TextField
            label="Target"
            name="targetDescription"
            defaultValue={skill?.targetDescription}
            multiline
          />
          <Choice
            label="Priority"
            name="priority"
            options={priorities}
            defaultValue={skill?.priority ?? 'NORMAL'}
          />
        </>
      ) : (
        <Choice
          label="Type"
          name="type"
          options={competencyTypes}
          defaultValue={competency?.type ?? 'KNOWLEDGE'}
        />
      )}
      {item && (
        <Choice
          label="Status"
          name="status"
          options={statuses}
          defaultValue={item.status}
        />
      )}
      <Alert error={error} at={item ? `edit-${kind}` : `new-${kind}`} />
      {item ? (
        <div className="actions">
          <button type="submit" disabled={pending}>
            Save
          </button>
          <button
            type="button"
            className="button-quiet"
            disabled={pending}
            onClick={onCancel}
          >
            Cancel
          </button>
        </div>
      ) : (
        <button type="submit" disabled={pending}>
          Add {kind}
        </button>
      )}
    </form>
  );
}

type Data = { skills: Skill[]; competencies: Competency[] };
/** The items as they were when Edit was pressed, so a stale form cannot overwrite. */
type Editing = { skill: Skill | null; competency: Competency | null };

export function CurriculumPanel({ account }: { account: Account }) {
  const [data, setData] = useState<Data | null>(null);
  const [loadFailed, setLoadFailed] = useState(false);
  const [view, setView] = useState<Status>('ACTIVE');
  const [editing, setEditing] = useState<Editing>({
    skill: null,
    competency: null,
  });
  const [error, setError] = useState<Failure>(null);
  const [pending, setPending] = useState(false);
  const prefix = useId();
  // Where focus goes once the next render shows it.
  const focusNext = useRef<(() => HTMLElement | null) | null>(null);
  const byId = (name: string) => document.getElementById(`${prefix}-${name}`);

  const load = useCallback(async (signal?: AbortSignal) => {
    try {
      const [skills, competencies] = await Promise.all([
        listSkills(signal),
        listCompetencies(signal),
      ]);
      if (signal?.aborted) return;
      setData({ skills, competencies });
      setLoadFailed(false);
    } catch {
      if (!signal?.aborted) setLoadFailed(true);
    }
  }, []);

  useEffect(() => {
    const controller = new AbortController();
    void load(controller.signal);
    return () => controller.abort();
  }, [load]);

  useEffect(() => {
    const target = focusNext.current;
    if (pending || !target) return;
    focusNext.current = null;
    // Never taken from somewhere the user has moved to.
    if (document.activeElement === document.body) target()?.focus();
  });

  async function retry() {
    setPending(true);
    setLoadFailed(false);
    await load();
    // The new Retry button if it failed again, else the first heading.
    focusNext.current = () => byId('retry') ?? byId('skills');
    setPending(false);
  }

  /** `fallback` names where focus goes if the pressed button is gone afterwards. */
  async function write(
    at: string,
    action: () => Promise<void>,
    done: () => void,
    ...fallback: string[]
  ) {
    const active = document.activeElement;
    const pressed = active instanceof HTMLButtonElement ? active : null;
    setPending(true);
    setError(null);
    try {
      await action();
      await load();
      done();
    } catch (failure) {
      const status = failure instanceof ApiFailure ? failure.status : -1;
      setError({ at, message: messageFor(status, at) });
      if (status === 409 || status === 404) await load();
    }
    focusNext.current = () =>
      pressed?.isConnected
        ? pressed
        : (fallback.map(byId).find((found) => found !== null) ?? null);
    setPending(false);
  }

  function create(collection: Collection, kind: 'skill' | 'competency') {
    return (event: FormEvent<HTMLFormElement>) => {
      event.preventDefault();
      const form = event.currentTarget;
      const fields = Object.fromEntries(new FormData(form));
      void write(
        `new-${kind}`,
        () => save(account.csrfToken, collection, fields),
        () => {
          form.reset();
          setView('ACTIVE');
        },
      );
    };
  }

  function update(
    collection: Collection,
    kind: 'skill' | 'competency',
    item: Skill | Competency,
  ) {
    return (event: FormEvent<HTMLFormElement>) => {
      event.preventDefault();
      const fields = {
        ...Object.fromEntries(new FormData(event.currentTarget)),
        revision: item.revision,
      };
      void write(
        `edit-${kind}`,
        () => save(account.csrfToken, collection, fields, item.id),
        () => setEditing((open) => ({ ...open, [kind]: null })),
        `edit-${item.id}`,
        collection,
      );
    };
  }

  function open(change: Partial<Editing>) {
    setError(null);
    setEditing((previous) => ({ ...previous, ...change }));
  }

  function close(kind: keyof Editing, id: string, collection: Collection) {
    focusNext.current = () => byId(`edit-${id}`) ?? byId(collection);
    open({ [kind]: null });
  }

  const loadError = loadFailed && (
    <>
      <p className="form-error" role="alert">
        Could not load your skills.
      </p>
      <button
        type="button"
        id={`${prefix}-retry`}
        disabled={pending}
        onClick={() => void retry()}
      >
        Retry loading
      </button>
    </>
  );

  if (!data)
    return (
      <div className="curriculum">
        <section className="status-card">
          {loadError || <p className="status-detail">Loading your skills…</p>}
        </section>
      </div>
    );

  const { skills, competencies } = data;
  // The edited item stays listed, so typed input is never lost.
  const shownSkills = skills.filter(
    (skill) => skill.status === view || skill.id === editing.skill?.id,
  );
  const shownCompetencies = competencies.filter(
    (competency) =>
      competency.status === view || competency.id === editing.competency?.id,
  );

  function skillItem(skill: Skill) {
    const members = competencies.filter((competency) =>
      skill.competencyIds.includes(competency.id),
    );
    const linkable = competencies.filter(
      (competency) =>
        competency.status !== 'ARCHIVED' &&
        !skill.competencyIds.includes(competency.id),
    );
    const at = `member-${skill.id}`;
    const heading = `skill-${skill.id}`;
    const picker = `${prefix}-picker-${skill.id}`;
    return (
      <>
        <h3 id={`${prefix}-${heading}`} tabIndex={-1}>
          {skill.name}
        </h3>
        <p className="status-detail">{sentence(skill.priority)} priority</p>
        {skill.description && <p>{skill.description}</p>}
        {skill.targetDescription && <p>Target: {skill.targetDescription}</p>}
        {members.length > 0 && (
          <ul>
            {members.map((competency) => (
              <li key={competency.id}>
                <span>
                  {competency.name} · {sentence(competency.type)}
                  {suffix(competency.status)}
                </span>
                <button
                  type="button"
                  className="button-quiet"
                  aria-label={`Remove ${competency.name} from ${skill.name}`}
                  disabled={pending}
                  onClick={() =>
                    void write(
                      at,
                      () =>
                        unlink(
                          account.csrfToken,
                          skill.id,
                          competency.id,
                        ).catch((failure: unknown) => {
                          // 404: already removed elsewhere, which is what was asked for.
                          const gone =
                            failure instanceof ApiFailure &&
                            failure.status === 404;
                          if (!gone) throw failure;
                        }),
                      () => {},
                      heading,
                    )
                  }
                >
                  Remove
                </button>
              </li>
            ))}
          </ul>
        )}
        {linkable.length > 0 ? (
          <form
            onSubmit={(event) => {
              event.preventDefault();
              const form = event.currentTarget;
              const chosen = new FormData(form).get('competencyId');
              void write(
                at,
                () => link(account.csrfToken, skill.id, String(chosen)),
                () => form.reset(),
                heading,
              );
            }}
          >
            <div className="field">
              <label htmlFor={picker}>Competency for {skill.name}</label>
              <select id={picker} name="competencyId" defaultValue="" required>
                <option value="">Choose a competency</option>
                {linkable.map((competency) => (
                  <option key={competency.id} value={competency.id}>
                    {competency.name}
                    {suffix(competency.status)}
                  </option>
                ))}
              </select>
            </div>
            <Alert error={error} at={at} />
            <p>
              <button
                type="submit"
                className="button-quiet"
                aria-label={`Link to ${skill.name}`}
                disabled={pending}
              >
                Link
              </button>
            </p>
          </form>
        ) : (
          <Alert error={error} at={at} />
        )}
        <button
          type="button"
          id={`${prefix}-edit-${skill.id}`}
          className="button-quiet"
          aria-label={`Edit ${skill.name}`}
          disabled={pending}
          onClick={() => open({ skill })}
        >
          Edit
        </button>
      </>
    );
  }

  function competencyItem(competency: Competency) {
    const owners = skills
      .filter((skill) => skill.competencyIds.includes(competency.id))
      .map((skill) => `${skill.name}${suffix(skill.status)}`);
    return (
      <>
        <h3>{competency.name}</h3>
        <p className="status-detail">{sentence(competency.type)}</p>
        {competency.description && <p>{competency.description}</p>}
        <p>{owners.length ? `In: ${owners.join(', ')}` : 'Unassigned'}</p>
        <button
          type="button"
          id={`${prefix}-edit-${competency.id}`}
          className="button-quiet"
          aria-label={`Edit ${competency.name}`}
          disabled={pending}
          onClick={() => open({ competency })}
        >
          Edit
        </button>
      </>
    );
  }

  return (
    <div className="curriculum">
      {loadError && <div className="field">{loadError}</div>}
      <div className="field">
        <label htmlFor={`${prefix}-show`}>Show</label>
        <select
          id={`${prefix}-show`}
          value={view}
          onChange={(event) =>
            setView(
              statuses.find((status) => status === event.target.value) ??
                'ACTIVE',
            )
          }
        >
          {statuses.map((status) => (
            <option key={status} value={status}>
              {sentence(status)}
            </option>
          ))}
        </select>
      </div>
      <section className="status-card" aria-labelledby={`${prefix}-skills`}>
        <h2 id={`${prefix}-skills`} tabIndex={-1}>
          Skills
        </h2>
        {shownSkills.length ? (
          <ul className="item-list">
            {shownSkills.map((skill) => (
              <li key={skill.id}>
                {editing.skill?.id === skill.id ? (
                  <ItemForm
                    kind="skill"
                    item={editing.skill}
                    error={error}
                    pending={pending}
                    onSubmit={update('skills', 'skill', editing.skill)}
                    onCancel={() => close('skill', skill.id, 'skills')}
                  />
                ) : (
                  skillItem(skill)
                )}
              </li>
            ))}
          </ul>
        ) : (
          <p className="status-detail">No {view.toLowerCase()} skills yet.</p>
        )}
        <ItemForm
          kind="skill"
          error={error}
          pending={pending}
          onSubmit={create('skills', 'skill')}
        />
      </section>
      <section
        className="status-card"
        aria-labelledby={`${prefix}-competencies`}
      >
        <h2 id={`${prefix}-competencies`} tabIndex={-1}>
          Competencies
        </h2>
        {shownCompetencies.length ? (
          <ul className="item-list">
            {shownCompetencies.map((competency) => (
              <li key={competency.id}>
                {editing.competency?.id === competency.id ? (
                  <ItemForm
                    kind="competency"
                    item={editing.competency}
                    error={error}
                    pending={pending}
                    onSubmit={update(
                      'competencies',
                      'competency',
                      editing.competency,
                    )}
                    onCancel={() =>
                      close('competency', competency.id, 'competencies')
                    }
                  />
                ) : (
                  competencyItem(competency)
                )}
              </li>
            ))}
          </ul>
        ) : (
          <p className="status-detail">
            No {view.toLowerCase()} competencies yet.
          </p>
        )}
        <ItemForm
          kind="competency"
          error={error}
          pending={pending}
          onSubmit={create('competencies', 'competency')}
        />
      </section>
    </div>
  );
}
