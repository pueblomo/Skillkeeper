import { type FormEvent, useId, useState } from 'react';
import { type Competency, dimensions } from '../../shared/api/curriculum';
import {
  assessable,
  type Criterion,
  type Dimension,
  type Rubric,
} from '../../shared/api/mastery';
import {
  Alert,
  type Failure,
  levelNames,
  sentence,
} from '../../shared/ui/form';

const MAX_CRITERIA = 40;
const MAX_CHARS = 300;

/** `offered` is the dimension the row came with, which the type may no longer allow. */
type Row = Criterion & { key: number; offered: Dimension };

/** Edits the `rubric` it was opened with. `saveId` is for the save button. */
export function RubricForm({
  competency,
  rubric,
  saveId,
  error,
  pending,
  onSave,
  onCancel,
}: {
  competency: Competency;
  rubric: Rubric;
  saveId: string;
  error: Failure;
  pending: boolean;
  onSave: (rubric: Rubric) => void;
  onCancel: () => void;
}) {
  const id = useId();
  const [rows, setRows] = useState<Row[]>(() =>
    rubric.criteria.map((criterion, key) => ({
      ...criterion,
      key,
      offered: criterion.dimension,
    })),
  );
  const [nextKey, setNextKey] = useState(rows.length);
  const allowed = assessable[competency.type];

  function change(key: number, fields: Partial<Criterion>) {
    setRows((all) =>
      all.map((row) => (row.key === key ? { ...row, ...fields } : row)),
    );
  }

  function add() {
    const above = rows.at(-1);
    const dimension =
      allowed.find((option) => option === above?.dimension) ??
      allowed[0] ??
      'UNDERSTANDING';
    setRows([
      ...rows,
      {
        key: nextKey,
        dimension,
        offered: dimension,
        level: above?.level ?? 1,
        description: '',
      },
    ]);
    setNextKey(nextKey + 1);
  }

  function remove(index: number) {
    // Never to the next Remove button: a repeated Enter would delete another row.
    const near = rows[index + 1] ?? rows[index - 1];
    document
      .getElementById(near ? `${id}-text-${near.key}` : `${id}-add`)
      ?.focus();
    setRows(rows.filter((_, other) => other !== index));
  }

  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    onSave({
      version: rubric.version,
      criteria: rows.map(({ dimension, level, description }) => ({
        dimension,
        level,
        description,
      })),
    });
  }

  return (
    <form aria-label={`Rubric of ${competency.name}`} onSubmit={submit}>
      {rows.map((row, index) => {
        const { key } = row;
        const n = index + 1;
        return (
          <div key={key} className="criterion">
            <div className="field">
              <label htmlFor={`${id}-dimension-${key}`}>
                {`Dimension for criterion ${n}`}
              </label>
              <select
                id={`${id}-dimension-${key}`}
                value={row.dimension}
                // The first row when the form opens, then every added one.
                autoFocus={key === 0 || key >= rubric.criteria.length}
                onChange={({ target }) => {
                  const dimension = dimensions.find(
                    (option) => option === target.value,
                  );
                  if (dimension) change(key, { dimension });
                }}
              >
                {dimensions
                  .filter(
                    (option) =>
                      allowed.includes(option) ||
                      option === row.offered ||
                      // Chosen before the type changed.
                      option === row.dimension,
                  )
                  .map((option) => (
                    <option key={option} value={option}>
                      {sentence(option)}
                    </option>
                  ))}
              </select>
            </div>
            <div className="field">
              <label htmlFor={`${id}-level-${key}`}>
                {`Level for criterion ${n}`}
              </label>
              <select
                id={`${id}-level-${key}`}
                value={row.level}
                onChange={({ target }) =>
                  change(key, { level: Number(target.value) })
                }
              >
                {levelNames.slice(1).map((name, below) => (
                  <option key={name} value={below + 1}>
                    {`${below + 1} – ${name}`}
                  </option>
                ))}
              </select>
            </div>
            <div className="field">
              <label htmlFor={`${id}-text-${key}`}>{`Criterion ${n}`}</label>
              <input
                id={`${id}-text-${key}`}
                type="text"
                required
                maxLength={MAX_CHARS}
                value={row.description}
                onChange={({ target }) =>
                  change(key, { description: target.value })
                }
              />
            </div>
            <button
              type="button"
              className="button-quiet"
              aria-label={`Remove criterion ${n}`}
              disabled={pending}
              onClick={() => remove(index)}
            >
              Remove
            </button>
          </div>
        );
      })}
      <p>
        <button
          type="button"
          id={`${id}-add`}
          className="button-quiet"
          autoFocus={rows.length === 0}
          disabled={pending || rows.length >= MAX_CRITERIA}
          onClick={add}
        >
          Add criterion
        </button>
      </p>
      <Alert error={error} at="rubric" />
      <div className="actions">
        <button type="submit" id={saveId} disabled={pending}>
          Save rubric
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
