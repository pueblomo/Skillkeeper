import { type FormEvent, useEffect, useId, useRef, useState } from 'react';
import type { Competency } from '../../shared/api/curriculum';
import {
  assessable,
  type Dimension,
  type Mastery,
  type NewAssessment,
  type Rubric,
} from '../../shared/api/mastery';
import {
  Alert,
  type Failure,
  levelDescriptions,
  levelNames,
  Parts,
  sentence,
  TextField,
} from '../../shared/ui/form';

/** "Understanding: level 3 (Practitioner)" or "Understanding: not assessed". */
export const levelLine = (dimension: Dimension, level: number | null) =>
  `${sentence(dimension)}: ${levelText(level)}`;

const levelText = (level: number | null) =>
  level === null ? 'not assessed' : `level ${level} (${levelNames[level]})`;

/** Step 2: what will be stored. */
function Confirmation({
  review,
  before,
  criteria,
  confirmId,
  pending,
  onConfirm,
  onBack,
}: {
  review: NewAssessment;
  /** The current level. */
  before: number | null;
  /** How many criteria the dimension has. */
  criteria: number;
  confirmId: string;
  pending: boolean;
  onConfirm: () => void;
  onBack: () => void;
}) {
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => heading.current?.focus(), []);
  return (
    <>
      <h4 ref={heading} tabIndex={-1}>
        Confirm assessment
      </h4>
      <p>
        {`${levelLine(review.dimension, before)} → ${levelText(review.level)}`}
      </p>
      {criteria > 0 && (
        <p>{`${review.metCriteria.length} of ${criteria} criteria checked`}</p>
      )}
      <Parts
        parts={[
          ['Notes', review.notes],
          ['Evidence', review.evidence],
        ]}
      />
      <p className="status-detail">
        You cannot change or delete it later. You can always assess again.
      </p>
      <div className="actions">
        <button
          type="button"
          id={confirmId}
          disabled={pending}
          onClick={onConfirm}
        >
          Confirm assessment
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
    </>
  );
}

/**
 * Fill in, then review and confirm. `review` is what the user reviews in step 2. It only counts
 * while it is based on the loaded `rubric` and `mastery`. `ids` are for the main buttons.
 */
export function AssessmentForm({
  competency,
  rubric,
  mastery,
  review,
  ids,
  error,
  pending,
  onReview,
  onBack,
  onConfirm,
  onCancel,
}: {
  competency: Competency;
  rubric: Rubric;
  mastery: Mastery;
  review: NewAssessment | null;
  ids: { review: string; confirm: string };
  error: Failure;
  pending: boolean;
  onReview: (review: NewAssessment) => void;
  onBack: () => void;
  onConfirm: (assessment: NewAssessment) => void;
  onCancel: () => void;
}) {
  const id = useId();
  const allowed = assessable[competency.type];
  const [chosen, setChosen] = useState<Dimension>();
  // The type can change while the form is open.
  const dimension =
    allowed.find((option) => option === chosen) ??
    allowed[0] ??
    'UNDERSTANDING';
  const criteria = rubric.criteria
    .map((criterion, position) => ({ ...criterion, position }))
    .filter((criterion) => criterion.dimension === dimension)
    .sort((one, other) => one.level - other.level);
  const confirming =
    review?.rubricVersion === rubric.version &&
    review.revision === mastery.revision &&
    review.dimension === dimension
      ? review
      : null;

  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const data = new FormData(event.currentTarget);
    onReview({
      dimension,
      level: Number(data.get('level')),
      rubricVersion: rubric.version,
      revision: mastery.revision,
      metCriteria: data.getAll('met').map(Number),
      notes: String(data.get('notes')),
      evidence: String(data.get('evidence')),
    });
  }

  return (
    <>
      {/* Stays mounted in step 2, so Back shows everything typed. */}
      <form
        aria-label={`Assessment of ${competency.name}`}
        hidden={confirming !== null}
        onSubmit={submit}
      >
        <p className="status-detail">
          This is a self-assessment. Practice never changes your level.
        </p>
        <div className="field">
          <label htmlFor={`${id}-dimension`}>Dimension</label>
          <select
            id={`${id}-dimension`}
            value={dimension}
            autoFocus
            onChange={({ target }) =>
              setChosen(allowed.find((option) => option === target.value))
            }
          >
            {allowed.map((option) => (
              <option key={option} value={option}>
                {sentence(option)}
              </option>
            ))}
          </select>
        </div>
        <div className="field">
          <label htmlFor={`${id}-level`}>Level</label>
          <select id={`${id}-level`} name="level" defaultValue="" required>
            <option value="">Choose a level</option>
            {levelNames.map((name, level) => (
              <option key={name} value={level}>
                {`${level} – ${name}: ${levelDescriptions[level]}`}
              </option>
            ))}
          </select>
        </div>
        {criteria.length > 0 && (
          // The key clears the ticks when they would land on other criteria.
          <fieldset key={`${dimension}-${rubric.version}`}>
            <legend>What can you do?</legend>
            {criteria.map(({ position, level, description }) => (
              <label key={position} className="check">
                <input type="checkbox" name="met" value={position} />
                <span>{`Level ${level}: ${description}`}</span>
              </label>
            ))}
          </fieldset>
        )}
        <TextField
          label="Notes"
          name="notes"
          defaultValue={undefined}
          multiline
        />
        <div className="field">
          <label htmlFor={`${id}-evidence`}>Evidence</label>
          <textarea
            id={`${id}-evidence`}
            name="evidence"
            rows={3}
            aria-describedby={`${id}-hint`}
          />
          <p id={`${id}-hint`} className="field-hint">
            Describe it or paste a link.
          </p>
        </div>
        <div className="actions">
          <button type="submit" id={ids.review} disabled={pending}>
            Review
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
      {confirming && (
        <Confirmation
          review={confirming}
          before={mastery.levels[dimension]}
          criteria={criteria.length}
          confirmId={ids.confirm}
          pending={pending}
          onConfirm={() => onConfirm(confirming)}
          onBack={onBack}
        />
      )}
      <Alert error={error} at="assessment" />
    </>
  );
}
