import { useId } from 'react';
import type { Recommendation } from '../api/curriculum';

/** `at` names the form or control the message belongs to. */
export type Failure = { at: string; message: string } | null;

export const sentence = (value: string) =>
  value.charAt(0) + value.slice(1).toLowerCase().replaceAll('_', ' ');

/** Names a status other than active, as every list does. */
export const suffix = (status: string) =>
  status === 'ACTIVE' ? '' : ` (${status.toLowerCase()})`;

/** "Understanding, level 3", or empty when nothing is recommended. */
export const recommendation = ({
  requiredDimension,
  recommendedLevel,
}: Recommendation) =>
  requiredDimension === null
    ? ''
    : sentence(requiredDimension) +
      (recommendedLevel === null ? '' : `, level ${recommendedLevel}`);

/** By mastery level, 0 to 5. Stored assessments keep the number, so a new name relabels them. */
export const levelNames = [
  'Undiscovered',
  'Novice',
  'Apprentice',
  'Practitioner',
  'Advanced',
  'Master',
];
export const levelDescriptions = [
  'Known to be not yet learned',
  'Understand basic concepts',
  'Apply with guidance',
  'Apply independently',
  'Apply flexibly in varied contexts',
  'Transfer, explain and adapt reliably',
];

export type Part = readonly [name: string, content: string];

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

export function Alert({ error, at }: { error: Failure; at: string }) {
  if (error?.at !== at) return null;
  return (
    <p className="form-error" role="alert">
      {error.message}
    </p>
  );
}

export function TextField({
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

export function Choice({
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
            {sentence(option) || 'Not set'}
          </option>
        ))}
      </select>
    </div>
  );
}

export type Option = { value: string; text: string };

/** A select that the caller controls. */
export function FilterSelect({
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
