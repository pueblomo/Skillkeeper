import { useId } from 'react';

/** `at` names the form or control the message belongs to. */
export type Failure = { at: string; message: string } | null;

export const sentence = (value: string) =>
  value.charAt(0) + value.slice(1).toLowerCase().replaceAll('_', ' ');

/** Names a status other than active, as every list does. */
export const suffix = (status: string) =>
  status === 'ACTIVE' ? '' : ` (${status.toLowerCase()})`;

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
