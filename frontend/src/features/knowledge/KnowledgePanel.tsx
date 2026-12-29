import { type FormEvent, useId, useState } from 'react';
import type { Account } from '../../shared/api/auth';
import type { Competency } from '../../shared/api/curriculum';
import { save } from '../../shared/api/http';
import {
  type Kind,
  kinds,
  type KnowledgeItem,
  knowledgeStatuses,
  listKnowledge,
} from '../../shared/api/knowledge';
import {
  Alert,
  Choice,
  type Failure,
  FilterSelect,
  Parts,
  sentence,
  suffix,
  TextField,
} from '../../shared/ui/form';
import { usePanel } from '../../shared/ui/usePanel';
import { Evidence, type Upload } from '../practice/Evidence';
import {
  CompetencyPicker,
  competencyNames,
  unknownLinks,
} from '../practice/parts';
import { Content } from './Material';

const messages: Record<number, string> = {
  0: 'Could not reach the server.',
  400: 'Check the title, URL, text length and tags.',
  401: 'Your session ended. Copy your text, then reload the page to sign in.',
  404: 'This item or a linked competency no longer exists.',
  409: 'Changed elsewhere. Cancel and edit again.',
};

const messageFor = (status: number) =>
  messages[status] ?? 'Something went wrong. Try again.';

/** The controls' values; empty means any. */
const noFilters = { status: 'INBOX', tag: '', competency: '' };
type Filters = typeof noFilters;

const matches = (item: KnowledgeItem, filters: Filters) =>
  (filters.status === 'ALL' || item.status === filters.status) &&
  (!filters.tag || item.tags.includes(filters.tag)) &&
  (!filters.competency || item.competencyIds.includes(filters.competency));

/** The form's fields. A pasted space around a URL is invisible, so it is not sent. */
function formData(form: HTMLFormElement) {
  const data = new FormData(form);
  const source = data.get('source');
  if (typeof source === 'string') data.set('source', source.trim());
  return data;
}

/** Title, source and text, which capture and edit share. */
function ItemFields({ kind, item }: { kind: Kind; item?: KnowledgeItem }) {
  return (
    <>
      <TextField
        label="Title"
        name="title"
        defaultValue={item?.title}
        required={kind !== 'LINK'}
        autoFocus={item !== undefined}
      />
      {(kind === 'LINK' || kind === 'BOOK') && (
        // Keyed, so typed text never moves between a URL and a book reference.
        <TextField
          key={kind}
          label={kind === 'LINK' ? 'URL' : 'Book reference'}
          name="source"
          defaultValue={item?.source}
          required={false}
        />
      )}
      <TextField
        label={kind === 'QUESTION' ? 'Question' : 'Note'}
        name="body"
        defaultValue={item?.body}
        multiline
        required={kind === 'NOTE' || kind === 'QUESTION'}
      />
    </>
  );
}

function CaptureForm({
  error,
  pending,
  onCapture,
}: {
  error: Failure;
  pending: boolean;
  onCapture: (form: HTMLFormElement, done: () => void) => void;
}) {
  const heading = useId();
  const kindId = useId();
  const [kind, setKind] = useState<Kind>('LINK');
  return (
    <form
      id="quick-capture"
      tabIndex={-1}
      aria-labelledby={heading}
      onSubmit={(event) => {
        event.preventDefault();
        const form = event.currentTarget;
        onCapture(form, () => {
          form.reset();
          setKind('LINK');
        });
      }}
    >
      <h3 id={heading}>Quick capture</h3>
      <div className="field">
        <label htmlFor={kindId}>Kind</label>
        <select
          id={kindId}
          name="kind"
          value={kind}
          onChange={(event) =>
            setKind(kinds.find((k) => k === event.target.value) ?? 'LINK')
          }
        >
          {kinds.map((option) => (
            <option key={option} value={option}>
              {sentence(option)}
            </option>
          ))}
        </select>
      </div>
      <ItemFields kind={kind} />
      <Alert error={error} at="capture" />
      <button type="submit" disabled={pending}>
        Capture
      </button>
    </form>
  );
}

function EditForm({
  item,
  competencies,
  error,
  pending,
  onSubmit,
  onCancel,
}: {
  item: KnowledgeItem;
  competencies: Competency[];
  error: Failure;
  pending: boolean;
  onSubmit: (event: FormEvent<HTMLFormElement>) => void;
  onCancel: () => void;
}) {
  const heading = useId();
  return (
    <form aria-labelledby={heading} onSubmit={onSubmit}>
      <h3 id={heading}>Edit item</h3>
      <ItemFields kind={item.kind} item={item} />
      <Choice
        label="Status"
        name="status"
        options={knowledgeStatuses}
        defaultValue={item.status}
      />
      <TextField
        label="Tags (comma separated)"
        name="tags"
        defaultValue={item.tags.join(', ')}
      />
      <CompetencyPicker
        competencies={competencies}
        linked={item.competencyIds}
      />
      <Alert error={error} at="edit" />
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
    </form>
  );
}

function ItemDetail({
  item,
  competencies,
}: {
  item: KnowledgeItem;
  competencies: Competency[];
}) {
  const facts = [sentence(item.kind), sentence(item.status)];
  if (item.tags.length) facts.push(item.tags.join(', '));
  return (
    <details>
      <summary>
        <h3>{item.title}</h3>
        <span className="status-detail">{facts.join(' · ')}</span>
      </summary>
      <Content item={item} top={4} />
      <Parts
        parts={[
          ['Competencies', competencyNames(item.competencyIds, competencies)],
        ]}
      />
    </details>
  );
}

export function KnowledgePanel({
  account,
  competencies,
}: {
  account: Account;
  competencies: Competency[];
}) {
  const [filters, setFilters] = useState(noFilters);
  // The item as it was when Edit was pressed, so a stale form cannot overwrite.
  const [editing, setEditing] = useState<KnowledgeItem | null>(null);
  // The last upload into each item, whose Files section may be gone when it fails.
  const [uploads, setUploads] = useState<Record<string, Upload>>({});
  const {
    data: items,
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
  } = usePanel(listKnowledge, messageFor);

  const change = (next: Partial<Filters>) => {
    forgetSeen();
    setFilters((previous) => ({ ...previous, ...next }));
  };

  function capture(form: HTMLFormElement, done: () => void) {
    const fields = Object.fromEntries(formData(form));
    void write(
      'capture',
      () => save(account.csrfToken, 'knowledge', fields),
      () => {
        done();
        change(noFilters);
      },
    );
  }

  function update(event: FormEvent<HTMLFormElement>, item: KnowledgeItem) {
    event.preventDefault();
    const data = formData(event.currentTarget);
    const tags = String(data.get('tags'))
      .split(',')
      .map((tag) => tag.trim())
      .filter(Boolean);
    const fields = {
      source: '',
      ...Object.fromEntries(data),
      tags: [...new Set(tags)],
      competencyIds: [
        ...unknownLinks(item.competencyIds, competencies),
        ...data.getAll('competencyIds'),
      ],
      revision: item.revision,
    };
    void write(
      'edit',
      () => save(account.csrfToken, 'knowledge', fields, item.id),
      () => setEditing(null),
      `edit-${item.id}`,
      'heading',
    );
  }

  function open(item: KnowledgeItem | null) {
    clearError();
    if (item) forgetSeen();
    setEditing(item);
  }

  function close(id: string) {
    focusAfter(() => byId(`edit-${id}`) ?? byId('heading'));
    open(null);
  }

  // The edited item stays listed, so typed input is never lost.
  const shown = (items ?? []).filter(
    (item) => item.id === editing?.id || matches(item, filters),
  );
  // The chosen tag stays offered when no item has it any more.
  const tags = [
    ...new Set([...(items ?? []).flatMap((item) => item.tags), filters.tag]),
  ]
    .filter(Boolean)
    .sort();
  const filesShown = new Set(
    shown.filter(({ id }) => id !== editing?.id).map(({ id }) => id),
  );
  const lost = (items ?? []).flatMap(({ id, title }) => {
    const upload = uploads[id];
    return upload?.failure && !filesShown.has(id)
      ? [
          {
            id,
            text: `${upload.name} was not added to ${title}. ${upload.failure}`,
          },
        ]
      : [];
  });

  /** Before Files sections go: a failure so far was seen there, only a later one is lost. */
  function forgetSeen() {
    setUploads((before) =>
      Object.fromEntries(
        Object.entries(before).filter(([id]) => !filesShown.has(id)),
      ),
    );
  }

  return (
    <section className="status-card" aria-labelledby={`${prefix}-heading`}>
      <h2 id={`${prefix}-heading`} tabIndex={-1}>
        Knowledge
      </h2>
      <CaptureForm error={error} pending={pending} onCapture={capture} />
      {lost.map(({ id, text }) => (
        <p key={id} className="form-error" role="alert">
          {text}
        </p>
      ))}
      {loadFailed && (
        <div className="field">
          <p className="form-error" role="alert">
            Could not load your material.
          </p>
          <button
            type="button"
            id={`${prefix}-retry`}
            disabled={pending}
            onClick={() => void retry('heading')}
          >
            Retry loading material
          </button>
        </div>
      )}
      {!items && !loadFailed && (
        <p className="status-detail">Loading your material…</p>
      )}
      {items && (
        <>
          <fieldset className="filters">
            <legend>Filter material</legend>
            <FilterSelect
              label="Status"
              options={[...knowledgeStatuses, 'ALL'].map((value) => ({
                value,
                text: sentence(value),
              }))}
              value={filters.status}
              onChange={(status) => change({ status })}
            />
            <FilterSelect
              label="Tag"
              options={[
                { value: '', text: 'Any' },
                ...tags.map((tag) => ({ value: tag, text: tag })),
              ]}
              value={filters.tag}
              onChange={(tag) => change({ tag })}
            />
            <FilterSelect
              label="Competency"
              options={[
                { value: '', text: 'Any' },
                ...competencies.map(({ id, name, status }) => ({
                  value: id,
                  text: name + suffix(status),
                })),
              ]}
              value={filters.competency}
              onChange={(competency) => change({ competency })}
            />
          </fieldset>
          {shown.length > 0 && (
            <ul className="item-list">
              {shown.map((item) => (
                <li key={item.id}>
                  {editing?.id === item.id ? (
                    <EditForm
                      item={editing}
                      competencies={competencies}
                      error={error}
                      pending={pending}
                      onSubmit={(event) => update(event, editing)}
                      onCancel={() => close(item.id)}
                    />
                  ) : (
                    <>
                      <ItemDetail item={item} competencies={competencies} />
                      <Evidence
                        csrfToken={account.csrfToken}
                        path={`knowledge/${item.id}/files`}
                        label="Files"
                        gone="This item no longer exists."
                        count={item.fileCount}
                        onUpload={(upload) => {
                          setUploads((all) => ({ ...all, [item.id]: upload }));
                          if (!upload.failure) void reload();
                        }}
                        onRemove={() => void reload()}
                      />
                      <button
                        type="button"
                        id={`${prefix}-edit-${item.id}`}
                        className="button-quiet"
                        aria-label={`Edit ${item.title}`}
                        disabled={pending}
                        onClick={() => open(item)}
                      >
                        Edit
                      </button>
                    </>
                  )}
                </li>
              ))}
            </ul>
          )}
          <div aria-live="polite">
            {shown.length === 0 && (
              <p className="status-detail">
                {items.length
                  ? 'No material matches these filters.'
                  : 'Nothing captured yet. Use Quick capture above.'}
              </p>
            )}
          </div>
        </>
      )}
    </section>
  );
}
