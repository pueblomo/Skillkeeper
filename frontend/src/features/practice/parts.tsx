import { useState } from 'react';
import type { Competency } from '../../shared/api/curriculum';
import { suffix } from '../../shared/ui/form';

type Part = readonly [name: string, content: string];

/** Named texts, without the empty ones. */
export function Parts({ parts }: { parts: readonly Part[] }) {
  return (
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
  );
}

/** Linked ids without a loaded competency, such as one added in another tab. */
export const unknownLinks = (ids: string[], competencies: Competency[]) =>
  ids.filter((id) => !competencies.some((competency) => competency.id === id));

export function competencyNames(ids: string[], competencies: Competency[]) {
  const linked = competencies
    .filter(({ id }) => ids.includes(id))
    .map(({ name, status }) => name + suffix(status));
  const unknown = unknownLinks(ids, competencies).length;
  if (unknown) linked.push(`${unknown} not loaded, reload the page`);
  return linked.join(', ') || 'No linked competencies.';
}

/** What an exercise and a session both show. */
export const exerciseParts = (
  item: {
    instructions: string;
    materials: string;
    successCriteria: string;
    competencyIds: string[];
  },
  competencies: Competency[],
): Part[] => [
  ['Instructions', item.instructions],
  ['Materials', item.materials],
  ['Success criteria', item.successCriteria],
  ['Competencies', competencyNames(item.competencyIds, competencies)],
];

/** Checkboxes named `competencyIds`. A new `key` resets them. */
export function CompetencyPicker({
  competencies,
  linked,
}: {
  competencies: Competency[];
  linked: string[];
}) {
  // Stay offered when archived meanwhile, so a save cannot drop an unsaved tick.
  const [touched, setTouched] = useState<string[]>([]);
  const offered = competencies.filter(
    ({ id, status }) =>
      status !== 'ARCHIVED' || linked.includes(id) || touched.includes(id),
  );
  return (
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
  );
}
