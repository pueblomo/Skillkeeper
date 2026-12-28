import { Fragment, useCallback, useState } from 'react';
import { type Competency, dimensions } from '../../shared/api/curriculum';
import {
  type Assessment,
  assessable,
  confirmAssessment,
  type Criterion,
  getAssessments,
  getRubric,
  type NewAssessment,
  type Rubric,
  saveRubric,
} from '../../shared/api/mastery';
import { levelNames, Parts } from '../../shared/ui/form';
import { usePanel } from '../../shared/ui/usePanel';
import { AssessmentForm, levelLine } from './AssessmentForm';
import { RubricForm } from './RubricForm';

const messages: Record<number, string> = {
  0: 'Could not reach the server.',
  401: 'Your session ended. Copy your text, then reload the page to sign in.',
  404: 'This competency no longer exists.',
};
const rubricMessages: Record<number, string> = {
  ...messages,
  400: 'Check the criteria texts and levels.',
  409: 'Changed elsewhere. Cancel and edit again.',
};
const assessmentMessages: Record<number, string> = {
  ...messages,
  400: 'Check the level, the criteria and the text lengths.',
  409: 'The criteria or the history changed elsewhere and were reloaded. Check the history before you confirm again.',
};

/** `at` is `rubric` or `assessment`. */
function messageFor(status: number, at: string) {
  const known = at === 'rubric' ? rubricMessages : assessmentMessages;
  return known[status] ?? 'Something went wrong. Try again.';
}

/** The criteria of one dimension by level, without the levels that have none. */
function CriteriaList({ criteria }: { criteria: Criterion[] }) {
  return (
    <dl>
      {levelNames.map((name, level) => {
        const own = criteria.filter((criterion) => criterion.level === level);
        return (
          own.length > 0 && (
            <Fragment key={name}>
              <dt>{`Level ${level} (${name})`}</dt>
              {own.map(({ description }, index) => (
                <dd key={index}>{description}</dd>
              ))}
            </Fragment>
          )
        );
      })}
    </dl>
  );
}

function HistoryEntry({ assessment }: { assessment: Assessment }) {
  const date = new Date(assessment.createdAt * 1000).toLocaleDateString(
    undefined,
    { dateStyle: 'medium' },
  );
  const criteria = (met: boolean) =>
    assessment.criteria
      .filter((criterion) => criterion.met === met)
      .map(({ level, description }) => `Level ${level}: ${description}`)
      .join('\n');
  return (
    <details>
      <summary>
        {levelLine(assessment.dimension, assessment.level)}
        <span className="status-detail">{`${date} · self-assessment`}</span>
      </summary>
      <Parts
        parts={[
          ['Notes', assessment.notes],
          ['Evidence', assessment.evidence],
          ['Criteria met', criteria(true)],
          ['Criteria not met', criteria(false)],
          ['Rubric version', String(assessment.rubricVersion)],
        ]}
      />
    </details>
  );
}

type Props = {
  csrfToken: string;
  competency: Competency;
  /** Called when a form opens or closes. */
  setDraft: (open: boolean) => void;
};

/** `rubric` is as it was when Edit was pressed, so a stale form cannot overwrite. */
type OpenForm =
  | { kind: 'rubric'; rubric: Rubric }
  | { kind: 'assessment'; review: NewAssessment | null };

function Content({ csrfToken, competency, setDraft }: Props) {
  const { id, name, type } = competency;
  const [form, setForm] = useState<OpenForm | null>(null);
  const [message, setMessage] = useState('');
  const fetchAll = useCallback(
    async (signal?: AbortSignal) => {
      const [rubric, mastery] = await Promise.all([
        getRubric(id, signal),
        getAssessments(id, signal),
      ]);
      return { rubric, mastery };
    },
    [id],
  );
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

  function open(next: OpenForm) {
    clearError();
    setMessage('');
    setForm(next);
    setDraft(true);
  }

  function close() {
    setForm(null);
    setDraft(false);
  }

  function cancel(button: string) {
    focusAfter(() => byId(button));
    clearError();
    close();
  }

  function save(rubric: Rubric) {
    void write(
      'rubric',
      () => saveRubric(csrfToken, id, rubric),
      close,
      'edit',
      'save',
    );
  }

  function review(next: NewAssessment | null) {
    if (!next) focusAfter(() => byId('review'));
    clearError();
    setForm({ kind: 'assessment', review: next });
  }

  function confirm(assessment: NewAssessment) {
    void write(
      'assessment',
      () => confirmAssessment(csrfToken, id, assessment),
      () => {
        close();
        setMessage('Assessment saved.');
      },
      'assess',
      'confirm',
      'review',
    );
  }

  const loadError = loadFailed && (
    <div className="field">
      <p className="form-error" role="alert">
        Could not load the mastery.
      </p>
      <button
        type="button"
        id={`${prefix}-retry`}
        disabled={pending}
        onClick={() => void retry('levels')}
      >
        Retry loading mastery
      </button>
    </div>
  );
  if (!data)
    return loadError || <p className="status-detail">Loading mastery…</p>;

  const { rubric, mastery } = data;
  const { assessments, levels } = mastery;
  // What no longer fits the type stays visible.
  const shown = dimensions
    .map((dimension) => ({
      dimension,
      criteria: rubric.criteria.filter(
        (criterion) => criterion.dimension === dimension,
      ),
    }))
    .filter(
      ({ dimension, criteria }) =>
        assessable[type].includes(dimension) ||
        levels[dimension] !== null ||
        criteria.length > 0,
    );
  return (
    <>
      {loadError}
      {shown.map(({ dimension, criteria }, index) => (
        <Fragment key={dimension}>
          <h4
            id={index === 0 ? `${prefix}-levels` : undefined}
            tabIndex={index === 0 ? -1 : undefined}
          >
            {levelLine(dimension, levels[dimension])}
          </h4>
          {!form && criteria.length > 0 && <CriteriaList criteria={criteria} />}
        </Fragment>
      ))}
      {!form && rubric.criteria.length === 0 && (
        <p className="status-detail">
          No criteria yet. Add your own, or use the general level descriptions.
        </p>
      )}
      <div aria-live="polite">
        {message && <p className="status-detail">{message}</p>}
      </div>
      {!form && (
        <div className="actions">
          <button
            type="button"
            id={`${prefix}-assess`}
            aria-label={`Assess ${name}`}
            disabled={pending}
            onClick={() => open({ kind: 'assessment', review: null })}
          >
            Assess
          </button>
          <button
            type="button"
            id={`${prefix}-edit`}
            className="button-quiet"
            aria-label={`Edit rubric of ${name}`}
            disabled={pending}
            onClick={() => open({ kind: 'rubric', rubric })}
          >
            Edit rubric
          </button>
        </div>
      )}
      {form?.kind === 'rubric' && (
        <RubricForm
          competency={competency}
          rubric={form.rubric}
          saveId={`${prefix}-save`}
          error={error}
          pending={pending}
          onSave={save}
          onCancel={() => cancel('edit')}
        />
      )}
      {form?.kind === 'assessment' && (
        <AssessmentForm
          competency={competency}
          rubric={rubric}
          mastery={mastery}
          review={form.review}
          ids={{ review: `${prefix}-review`, confirm: `${prefix}-confirm` }}
          error={error}
          pending={pending}
          onReview={review}
          onBack={() => review(null)}
          onConfirm={confirm}
          onCancel={() => cancel('assess')}
        />
      )}
      {assessments.length > 0 ? (
        <details className="history">
          <summary>
            <h4>{`History (${assessments.length})`}</h4>
          </summary>
          <ul className="item-list">
            {assessments.map((assessment) => (
              <li key={assessment.id}>
                <HistoryEntry assessment={assessment} />
              </li>
            ))}
          </ul>
        </details>
      ) : (
        <p className="status-detail history">No assessments yet.</p>
      )}
    </>
  );
}

/** Levels, criteria and assessments of a competency, loaded when first opened. */
export function MasteryPanel(props: Props) {
  const [open, setOpen] = useState(false);
  // Stays true, so typed text survives closing.
  const [opened, setOpened] = useState(false);
  return (
    <div className="mastery">
      <button
        type="button"
        className="button-quiet"
        aria-label={`Mastery of ${props.competency.name}`}
        aria-expanded={open}
        onClick={() => {
          setOpen(!open);
          setOpened(true);
        }}
      >
        Mastery
      </button>
      {opened && (
        <div hidden={!open}>
          <Content {...props} />
        </div>
      )}
    </div>
  );
}
