import {
  type FormEvent,
  lazy,
  type ReactNode,
  Suspense,
  useId,
  useState,
} from 'react';
import type { Account } from '../../shared/api/auth';
import {
  addPrerequisite,
  type Collection,
  type Competency,
  competencyTypes,
  dimensions,
  getGraph,
  link,
  listCompetencies,
  listSkills,
  priorities,
  type Recommendation,
  removePrerequisite,
  type Skill,
  type Status,
  statuses,
  unlink,
} from '../../shared/api/curriculum';
import { ApiFailure, save } from '../../shared/api/http';
import {
  Alert,
  Choice,
  type Failure,
  levelNames,
  recommendation,
  sentence,
  suffix,
  TextField,
} from '../../shared/ui/form';
import { usePanel } from '../../shared/ui/usePanel';

const messages: Record<number, string> = {
  0: 'Could not reach the server.',
  400: 'Check the name and text lengths.',
  401: 'Your session ended. Reload the page to sign in.',
};

/** By error code: each of these is a 409. */
const prerequisiteMessages: Record<string, string> = {
  cycle: 'That would create a loop. Nothing was added.',
  duplicate: 'Already a prerequisite.',
  conflict: 'The graph changed elsewhere and was reloaded. Try again.',
};

/** One choice for both values, so a level without a dimension cannot be chosen. */
const recommendations: (Recommendation & { label: string })[] = [
  {
    label: 'No specific level',
    requiredDimension: null,
    recommendedLevel: null,
  },
  ...dimensions.flatMap((requiredDimension) => [
    {
      label: `${sentence(requiredDimension)}, any level`,
      requiredDimension,
      recommendedLevel: null,
    },
    ...levelNames.slice(1).map((name, index) => ({
      label: `${sentence(requiredDimension)}, level ${index + 1} (${name})`,
      requiredDimension,
      recommendedLevel: index + 1,
    })),
  ]),
];

// Without the catch, a chunk that fails to load would blank the whole page.
const PrerequisiteGraph = lazy(() =>
  import('./PrerequisiteGraph').catch(() => ({
    default: () => (
      <p className="form-error" role="alert">
        Could not load the graph. The list above has the same information.
      </p>
    ),
  })),
);

/** For a remove. 404: already removed elsewhere, which is what was asked for. */
function ignoreMissing(failure: unknown) {
  if (!(failure instanceof ApiFailure && failure.status === 404)) throw failure;
}

function messageFor(status: number, at: string, code: string): string {
  const refused = at.startsWith('prerequisite-') && prerequisiteMessages[code];
  if (refused) return refused;
  if (status === 409)
    return at.startsWith('member-')
      ? 'Already linked.'
      : 'Changed elsewhere. Cancel and edit again.';
  return messages[status] ?? 'Something went wrong. Try again.';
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

async function fetchAll(signal?: AbortSignal) {
  const [skills, competencies, graph] = await Promise.all([
    listSkills(signal),
    listCompetencies(signal),
    getGraph(signal),
  ]);
  return { skills, competencies, graph };
}

/** The items as they were when Edit was pressed, so a stale form cannot overwrite. */
type Editing = { skill: Skill | null; competency: Competency | null };

export function CurriculumPanel({
  account,
  lead,
  detail,
  children,
}: {
  account: Account;
  /** Rendered first, once loaded. */
  lead?: ReactNode;
  /**
   * More about a competency, below it. While `setDraft` says that it holds typed text, the
   * competency stays listed.
   */
  detail?: (
    competency: Competency,
    setDraft: (open: boolean) => void,
  ) => ReactNode;
  /** Rendered last, once loaded, with every competency whatever its status. */
  children?: (competencies: Competency[]) => ReactNode;
}) {
  const [view, setView] = useState<Status>('ACTIVE');
  const [graphOpen, setGraphOpen] = useState(false);
  const [editing, setEditing] = useState<Editing>({
    skill: null,
    competency: null,
  });
  const [drafts, setDrafts] = useState<string[]>([]);
  const {
    data,
    loadFailed,
    error,
    clearError,
    pending,
    prefix,
    byId,
    focusAfter,
    write,
    retry,
  } = usePanel(fetchAll, messageFor);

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
    clearError();
    setEditing((previous) => ({ ...previous, ...change }));
  }

  function close(kind: keyof Editing, id: string, collection: Collection) {
    focusAfter(() => byId(`edit-${id}`) ?? byId(collection));
    open({ [kind]: null });
  }

  function setDraft(id: string, open: boolean) {
    setDrafts((ids) =>
      open ? [...ids, id] : ids.filter((other) => other !== id),
    );
    // Under another filter the competency leaves the list, with the button that had the focus.
    if (!open)
      focusAfter(() => (byId(`item-${id}`) ? null : byId('competencies')));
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
        onClick={() => void retry('skills')}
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

  const { skills, competencies, graph } = data;
  const edges = graph.edges.flatMap((edge) => {
    const find = (id: string) => competencies.find((item) => item.id === id);
    const competency = find(edge.competencyId);
    const prerequisite = find(edge.prerequisiteId);
    return competency && prerequisite
      ? [{ ...edge, competency, prerequisite }]
      : [];
  });
  // An item with an open form stays listed, so typed input is never lost.
  const shownSkills = skills.filter(
    (skill) => skill.status === view || skill.id === editing.skill?.id,
  );
  const shownCompetencies = competencies.filter(
    (competency) =>
      competency.status === view ||
      competency.id === editing.competency?.id ||
      drafts.includes(competency.id),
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
                        ).catch(ignoreMissing),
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

  function prerequisiteParts(competency: Competency) {
    const { id, name } = competency;
    const needs = edges.filter((edge) => edge.competencyId === id);
    const leadsTo = edges
      .filter((edge) => edge.prerequisiteId === id)
      .map(
        (edge) => `${edge.competency.name}${suffix(edge.competency.status)}`,
      );
    const addable = competencies.filter(
      (other) =>
        other.status !== 'ARCHIVED' &&
        other.id !== id &&
        !needs.some((edge) => edge.prerequisiteId === other.id),
    );
    const at = `prerequisite-${id}`;
    const heading = `competency-${id}`;
    const picker = `${prefix}-first-${id}`;
    const levelPicker = `${prefix}-level-${id}`;
    return (
      <>
        {needs.length > 0 && (
          <>
            <p>Learn first:</p>
            <ul>
              {needs.map((edge) => (
                <li key={edge.prerequisiteId}>
                  <span>
                    {[edge.prerequisite.name, recommendation(edge)]
                      .filter(Boolean)
                      .join(' · ')}
                    {suffix(edge.prerequisite.status)}
                  </span>
                  <button
                    type="button"
                    className="button-quiet"
                    aria-label={`Remove ${edge.prerequisite.name} as prerequisite of ${name}`}
                    disabled={pending}
                    onClick={() =>
                      void write(
                        at,
                        () =>
                          removePrerequisite(
                            account.csrfToken,
                            id,
                            edge.prerequisiteId,
                            graph.revision,
                          ).catch(ignoreMissing),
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
          </>
        )}
        {leadsTo.length > 0 && <p>Leads to: {leadsTo.join(', ')}</p>}
        {addable.length > 0 ? (
          <form
            onSubmit={(event) => {
              event.preventDefault();
              const form = event.currentTarget;
              const fields = new FormData(form);
              const chosen = recommendations[Number(fields.get('level'))];
              void write(
                at,
                () =>
                  addPrerequisite(account.csrfToken, id, {
                    prerequisiteId: String(fields.get('prerequisiteId')),
                    graphRevision: graph.revision,
                    requiredDimension: chosen?.requiredDimension ?? null,
                    recommendedLevel: chosen?.recommendedLevel ?? null,
                  }),
                () => form.reset(),
                heading,
              );
            }}
          >
            <div className="field">
              <label htmlFor={picker}>Learn first for {name}</label>
              <select
                id={picker}
                name="prerequisiteId"
                defaultValue=""
                required
              >
                <option value="">Choose a competency</option>
                {addable.map((other) => (
                  <option key={other.id} value={other.id}>
                    {other.name}
                    {suffix(other.status)}
                  </option>
                ))}
              </select>
            </div>
            <div className="field">
              <label htmlFor={levelPicker}>Recommended level for {name}</label>
              <select id={levelPicker} name="level">
                {recommendations.map(({ label }, index) => (
                  <option key={label} value={index}>
                    {label}
                  </option>
                ))}
              </select>
            </div>
            <Alert error={error} at={at} />
            <p>
              <button
                type="submit"
                className="button-quiet"
                aria-label={`Add prerequisite to ${name}`}
                disabled={pending}
              >
                Add
              </button>
            </p>
          </form>
        ) : (
          <Alert error={error} at={at} />
        )}
      </>
    );
  }

  function competencyItem(competency: Competency) {
    const owners = skills
      .filter((skill) => skill.competencyIds.includes(competency.id))
      .map((skill) => `${skill.name}${suffix(skill.status)}`);
    return (
      <>
        <h3 id={`${prefix}-competency-${competency.id}`} tabIndex={-1}>
          {competency.name}
        </h3>
        <p className="status-detail">{sentence(competency.type)}</p>
        {competency.description && <p>{competency.description}</p>}
        <p>{owners.length ? `In: ${owners.join(', ')}` : 'Unassigned'}</p>
        {prerequisiteParts(competency)}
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
      {lead}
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
              <li key={competency.id} id={`${prefix}-item-${competency.id}`}>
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
                {detail?.(competency, (open) => setDraft(competency.id, open))}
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
      <section className="status-card" aria-labelledby={`${prefix}-graph`}>
        <h2 id={`${prefix}-graph`}>Prerequisite graph</h2>
        <p className="status-detail">
          Prerequisites are recommendations. You can practise anything at any
          time.
        </p>
        {edges.length ? (
          <>
            <p>
              <button
                type="button"
                className="button-quiet"
                aria-expanded={graphOpen}
                onClick={() => setGraphOpen(!graphOpen)}
              >
                {graphOpen ? 'Hide graph' : 'Show graph'}
              </button>
            </p>
            {graphOpen && (
              <Suspense
                fallback={<p className="status-detail">Loading graph…</p>}
              >
                {/* The key fits the view again after an edit. */}
                <PrerequisiteGraph
                  key={graph.revision}
                  competencies={competencies}
                  edges={edges}
                />
              </Suspense>
            )}
          </>
        ) : (
          <p className="status-detail">No prerequisites yet.</p>
        )}
      </section>
      {children?.(competencies)}
    </div>
  );
}
