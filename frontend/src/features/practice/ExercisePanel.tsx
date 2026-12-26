import { type FormEvent, useId, useState } from 'react';
import type { Account } from '../../shared/api/auth';
import type { Competency } from '../../shared/api/curriculum';
import {
  difficulties,
  type Exercise,
  exerciseStatuses,
  listExercises,
  modes,
} from '../../shared/api/exercises';
import { save } from '../../shared/api/http';
import {
  Alert,
  Choice,
  type Failure,
  sentence,
  suffix,
  TextField,
} from '../../shared/ui/form';
import { usePanel } from '../../shared/ui/usePanel';

const messages: Record<number, string> = {
  0: 'Could not reach the server.',
  400: 'Check the title, duration and text lengths.',
  401: 'Your session ended. Reload the page to sign in.',
  404: 'This exercise or a linked competency no longer exists.',
  409: 'Changed elsewhere. Cancel and edit again.',
};

const messageFor = (status: number) =>
  messages[status] ?? 'Something went wrong. Try again.';

/** The controls' values; empty means any. */
const noFilters = {
  time: '',
  mode: '',
  difficulty: '',
  competency: '',
  status: 'ACTIVE',
};
type Filters = typeof noFilters;

const matches = (exercise: Exercise, filters: Filters) =>
  exercise.status === filters.status &&
  (!filters.time || exercise.durationMinutes <= Number(filters.time)) &&
  (!filters.mode || exercise.mode === filters.mode) &&
  (!filters.difficulty || exercise.difficulty === filters.difficulty) &&
  (!filters.competency || exercise.competencyIds.includes(filters.competency));

type Option = { value: string; text: string };
const any: Option = { value: '', text: 'Any' };
const toOptions = (values: readonly string[]): Option[] =>
  values.map((value) => ({ value, text: sentence(value) }));

function FilterSelect({
  label,
  options,
  value,
  onChange,
}: {
  label: string;
  options: Option[];
  value: string;
  onChange: (value: string) => void;
}) {
  const id = useId();
  return (
    <div className="field">
      <label htmlFor={id}>{label}</label>
      <select
        id={id}
        value={value}
        onChange={(event) => onChange(event.target.value)}
      >
        {options.map((option) => (
          <option key={option.value} value={option.value}>
            {option.text}
          </option>
        ))}
      </select>
    </div>
  );
}

function FilterBar({
  filters,
  competencies,
  onChange,
}: {
  filters: Filters;
  competencies: Competency[];
  onChange: (change: Partial<Filters>) => void;
}) {
  const time = useId();
  return (
    <fieldset className="filters">
      <legend>Filter exercises</legend>
      <div className="field">
        <label htmlFor={time}>Time available (minutes)</label>
        <input
          id={time}
          type="number"
          min={1}
          value={filters.time}
          onChange={(event) => onChange({ time: event.target.value })}
        />
      </div>
      <FilterSelect
        label="Mode"
        options={[any, ...toOptions(modes)]}
        value={filters.mode}
        onChange={(mode) => onChange({ mode })}
      />
      <FilterSelect
        label="Difficulty"
        options={[any, ...toOptions(difficulties)]}
        value={filters.difficulty}
        onChange={(difficulty) => onChange({ difficulty })}
      />
      <FilterSelect
        label="Competency"
        options={[
          any,
          ...competencies.map(({ id, name, status }) => ({
            value: id,
            text: name + suffix(status),
          })),
        ]}
        value={filters.competency}
        onChange={(competency) => onChange({ competency })}
      />
      <FilterSelect
        label="Status"
        options={toOptions(exerciseStatuses)}
        value={filters.status}
        onChange={(status) => onChange({ status })}
      />
    </fieldset>
  );
}

/** Linked ids without a loaded competency, such as one added in another tab. */
const unknownLinks = (exercise: Exercise, competencies: Competency[]) =>
  exercise.competencyIds.filter(
    (id) => !competencies.some((competency) => competency.id === id),
  );

function ExerciseDetail({
  exercise,
  competencies,
}: {
  exercise: Exercise;
  competencies: Competency[];
}) {
  const linked = competencies
    .filter(({ id }) => exercise.competencyIds.includes(id))
    .map(({ name, status }) => name + suffix(status));
  const unknown = unknownLinks(exercise, competencies).length;
  if (unknown) linked.push(`${unknown} not loaded, reload the page`);
  const parts = [
    ['Instructions', exercise.instructions],
    ['Materials', exercise.materials],
    ['Success criteria', exercise.successCriteria],
    ['Competencies', linked.join(', ') || 'No linked competencies.'],
  ] as const;
  return (
    <details>
      <summary>
        <h3>{exercise.title}</h3>
        <span className="status-detail">
          {sentence(exercise.mode)} · {exercise.durationMinutes} min ·{' '}
          {sentence(exercise.difficulty)}
        </span>
      </summary>
      <dl>
        {parts.map(
          ([name, content]) =>
            content && (
              <div key={name}>
                <dt>{name}</dt>
                <dd>{content}</dd>
              </div>
            ),
        )}
      </dl>
    </details>
  );
}

/** Creates an exercise, or edits `exercise`. Field names are the API's. */
function ExerciseForm({
  exercise,
  competencies,
  error,
  pending,
  onSubmit,
  onCancel,
}: {
  exercise?: Exercise;
  competencies: Competency[];
  error: Failure;
  pending: boolean;
  onSubmit: (event: FormEvent<HTMLFormElement>) => void;
  onCancel?: () => void;
}) {
  const heading = useId();
  const duration = useId();
  const linked = exercise?.competencyIds ?? [];
  // Stay offered when archived meanwhile, so a save cannot drop an unsaved tick.
  const [touched, setTouched] = useState<string[]>([]);
  const offered = competencies.filter(
    ({ id, status }) =>
      status !== 'ARCHIVED' || linked.includes(id) || touched.includes(id),
  );
  return (
    <form
      className={exercise ? undefined : 'new-item'}
      aria-labelledby={heading}
      onSubmit={onSubmit}
      onReset={() => setTouched([])}
    >
      <h3 id={heading}>{exercise ? 'Edit' : 'New'} exercise</h3>
      <TextField
        label="Title"
        name="title"
        defaultValue={exercise?.title}
        required
        autoFocus={exercise !== undefined}
      />
      <TextField
        label="Instructions"
        name="instructions"
        defaultValue={exercise?.instructions}
        multiline
      />
      <Choice
        label="Mode"
        name="mode"
        options={modes}
        defaultValue={exercise?.mode ?? 'PRACTICE'}
      />
      <div className="field">
        <label htmlFor={duration}>Duration (minutes)</label>
        <input
          id={duration}
          name="durationMinutes"
          type="number"
          min={1}
          max={1440}
          defaultValue={exercise?.durationMinutes}
          required
        />
      </div>
      <Choice
        label="Difficulty"
        name="difficulty"
        options={difficulties}
        defaultValue={exercise?.difficulty ?? 'MEDIUM'}
      />
      <TextField
        label="Materials"
        name="materials"
        defaultValue={exercise?.materials}
        multiline
      />
      <TextField
        label="Success criteria"
        name="successCriteria"
        defaultValue={exercise?.successCriteria}
        multiline
      />
      <fieldset>
        <legend>Competencies</legend>
        {offered.map(({ id, name, status }) => (
          <label key={id} className="check">
            <input
              type="checkbox"
              name="competencyIds"
              value={id}
              defaultChecked={linked.includes(id)}
              onChange={() => setTouched((ids) => [...ids, id])}
            />
            <span>
              {name}
              {suffix(status)}
            </span>
          </label>
        ))}
        {offered.length === 0 && (
          <p className="status-detail">
            No competencies yet. Add one above to link it.
          </p>
        )}
      </fieldset>
      {exercise && (
        <Choice
          label="Status"
          name="status"
          options={exerciseStatuses}
          defaultValue={exercise.status}
        />
      )}
      <Alert error={error} at={exercise ? 'edit' : 'new'} />
      {exercise ? (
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
          Add exercise
        </button>
      )}
    </form>
  );
}

/** The API's fields, with `kept` ids added to the ticked competencies. */
function fieldsOf(form: HTMLFormElement, kept: string[] = []) {
  const data = new FormData(form);
  return {
    ...Object.fromEntries(data),
    durationMinutes: Number(data.get('durationMinutes')),
    competencyIds: [...kept, ...data.getAll('competencyIds')],
  };
}

export function ExercisePanel({
  account,
  competencies,
}: {
  account: Account;
  competencies: Competency[];
}) {
  const [filters, setFilters] = useState(noFilters);
  // The exercise as it was when Edit was pressed, so a stale form cannot overwrite.
  const [editing, setEditing] = useState<Exercise | null>(null);
  const {
    data: exercises,
    loadFailed,
    error,
    clearError,
    pending,
    prefix,
    byId,
    focusAfter,
    write,
    retry,
  } = usePanel(listExercises, messageFor);

  function create(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = event.currentTarget;
    const fields = fieldsOf(form);
    void write(
      'new',
      () => save(account.csrfToken, 'exercises', fields),
      () => {
        form.reset();
        setFilters(noFilters);
      },
    );
  }

  function update(event: FormEvent<HTMLFormElement>, exercise: Exercise) {
    event.preventDefault();
    const fields = {
      ...fieldsOf(event.currentTarget, unknownLinks(exercise, competencies)),
      revision: exercise.revision,
    };
    void write(
      'edit',
      () => save(account.csrfToken, 'exercises', fields, exercise.id),
      () => setEditing(null),
      `edit-${exercise.id}`,
      'heading',
    );
  }

  function open(exercise: Exercise | null) {
    clearError();
    setEditing(exercise);
  }

  function close(id: string) {
    focusAfter(() => byId(`edit-${id}`) ?? byId('heading'));
    open(null);
  }

  // The edited exercise stays listed, so typed input is never lost.
  const shown = (exercises ?? []).filter(
    (exercise) => exercise.id === editing?.id || matches(exercise, filters),
  );

  return (
    <section className="status-card" aria-labelledby={`${prefix}-heading`}>
      <h2 id={`${prefix}-heading`} tabIndex={-1}>
        Exercises
      </h2>
      {loadFailed && (
        <div className="field">
          <p className="form-error" role="alert">
            Could not load your exercises.
          </p>
          <button
            type="button"
            id={`${prefix}-retry`}
            disabled={pending}
            onClick={() => void retry('heading')}
          >
            Retry loading exercises
          </button>
        </div>
      )}
      {!exercises && !loadFailed && (
        <p className="status-detail">Loading your exercises…</p>
      )}
      {exercises && (
        <>
          <FilterBar
            filters={filters}
            competencies={competencies}
            onChange={(change) =>
              setFilters((previous) => ({ ...previous, ...change }))
            }
          />
          {shown.length > 0 && (
            <ul className="item-list">
              {shown.map((exercise) => (
                <li key={exercise.id}>
                  {editing?.id === exercise.id ? (
                    <ExerciseForm
                      exercise={editing}
                      competencies={competencies}
                      error={error}
                      pending={pending}
                      onSubmit={(event) => update(event, editing)}
                      onCancel={() => close(exercise.id)}
                    />
                  ) : (
                    <>
                      <ExerciseDetail
                        exercise={exercise}
                        competencies={competencies}
                      />
                      <button
                        type="button"
                        id={`${prefix}-edit-${exercise.id}`}
                        className="button-quiet"
                        aria-label={`Edit ${exercise.title}`}
                        disabled={pending}
                        onClick={() => open(exercise)}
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
                {exercises.length
                  ? `No ${filters.status.toLowerCase()} exercises match these filters.`
                  : 'No exercises yet. Add your first one below.'}
              </p>
            )}
          </div>
          <ExerciseForm
            competencies={competencies}
            error={error}
            pending={pending}
            onSubmit={create}
          />
        </>
      )}
    </section>
  );
}
