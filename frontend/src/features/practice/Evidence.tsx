import {
  type FormEvent,
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from 'react';
import {
  attachmentUrl,
  type EvidenceFile,
  listEvidence,
  removeEvidence,
  uploadEvidence,
} from '../../shared/api/evidence';
import { Alert } from '../../shared/ui/form';
import { usePanel } from '../../shared/ui/usePanel';

const messages: Record<number, string> = {
  0: 'Could not reach the server.',
  400: 'This file is empty or its name is not allowed. Use up to 120 characters without slashes.',
  401: 'You are signed out. Reload the page to sign in.',
  408: 'The upload stopped. Try again.',
  413: 'This file is too large.',
  415: 'This file type is not supported, or the content does not match the name.',
};

/** `at` is `upload` or `remove`. `gone` says that the parent no longer exists. */
function messageFor(status: number, at: string, gone: string) {
  if (status === 404)
    return at === 'remove' ? 'This file is already removed.' : gone;
  return messages[status] ?? 'Something went wrong. Try again.';
}

/** How an upload ended. `failure` is null when the file was added. */
export type Upload = { name: string; failure: string | null };

const MB = 1024 * 1024;

/** "340 KB", "2.4 MB" or "25 MB". */
const sizeOf = (bytes: number) =>
  bytes < MB
    ? `${Math.max(1, Math.round(bytes / 1024))} KB`
    : `${Number((bytes / MB).toFixed(1))} MB`;

function Files({
  csrfToken,
  path,
  gone,
  late,
  onUpload,
  onRemove,
  onCount,
}: {
  csrfToken: string;
  path: string;
  gone: string;
  late: Upload | undefined;
  onUpload: (upload: Upload) => void;
  onRemove: (() => void) | undefined;
  onCount: (count: number) => void;
}) {
  const [message, setMessage] = useState('');
  const input = useRef<HTMLInputElement>(null);
  const fetchFiles = useCallback(
    (signal?: AbortSignal) => listEvidence(path, signal),
    [path],
  );
  const messageOf = useCallback(
    (status: number, at: string) => messageFor(status, at, gone),
    [gone],
  );
  const { data, loadFailed, error, pending, prefix, reload, write, retry } =
    usePanel(fetchFiles, messageOf);

  // From the shown list, so an outdated answer cannot change the count. Both change in one paint.
  useLayoutEffect(() => {
    if (data) onCount(data.items.length);
  }, [data, onCount]);

  useEffect(() => {
    if (late && !late.failure) void reload();
  }, [late, reload]);

  async function upload(event: FormEvent<HTMLFormElement>, maxBytes: number) {
    event.preventDefault();
    const form = event.currentTarget;
    const file = input.current?.files?.[0];
    if (!file) return;
    setMessage(`Uploading ${file.name}…`);
    const failure = await write(
      'upload',
      () => uploadEvidence(csrfToken, path, file, maxBytes),
      () => {
        form.reset();
        setMessage(`${file.name} added.`);
      },
      'file',
    );
    onUpload({ name: file.name, failure });
  }

  function remove({ id, name }: EvidenceFile) {
    if (
      !window.confirm(`Remove ${name}? The file is deleted from Skillkeeper.`)
    )
      return;
    setMessage('');
    void write(
      'remove',
      () => removeEvidence(csrfToken, path, id),
      () => {
        setMessage(`${name} removed.`);
        onRemove?.();
      },
      'file',
    );
  }

  return (
    <>
      <div aria-live="polite">
        {message && !error && <p className="status-detail">{message}</p>}
      </div>
      {loadFailed && (
        <div className="field">
          <p className="form-error" role="alert">
            Could not load your files.
          </p>
          <button
            type="button"
            id={`${prefix}-retry`}
            disabled={pending}
            onClick={() => void retry('file')}
          >
            Retry loading files
          </button>
        </div>
      )}
      {!data && !loadFailed && (
        <p className="status-detail">Loading your files…</p>
      )}
      {data && (
        <>
          <Alert error={error} at="remove" />
          {data.items.length > 0 ? (
            <ul className="item-list">
              {data.items.map((file) => (
                <li key={file.id}>
                  <span>
                    <a href={attachmentUrl(file.id)} download>
                      {file.name}
                    </a>{' '}
                    <span className="status-detail">
                      {sizeOf(file.byteSize)}
                    </span>
                  </span>
                  <button
                    type="button"
                    className="button-quiet"
                    aria-label={`Remove ${file.name}`}
                    disabled={pending}
                    onClick={() => remove(file)}
                  >
                    Remove
                  </button>
                </li>
              ))}
            </ul>
          ) : (
            <p className="status-detail">No files yet.</p>
          )}
          <form onSubmit={(event) => void upload(event, data.maxBytes)}>
            <div className="field">
              <label htmlFor={`${prefix}-file`}>Add a file</label>
              <input
                ref={input}
                id={`${prefix}-file`}
                type="file"
                required
                disabled={pending}
                accept={data.extensions.map((name) => `.${name}`).join(',')}
                aria-describedby={`${prefix}-hint`}
              />
              <p id={`${prefix}-hint`} className="field-hint">
                {`${data.extensions.join(', ').toUpperCase()} up to `}
                <span>{`${sizeOf(data.maxBytes)}.`}</span>
              </p>
            </div>
            <Alert error={error} at="upload" />
            <button type="submit" disabled={pending}>
              Upload
            </button>
          </form>
        </>
      )}
    </>
  );
}

/**
 * The files of a parent, loaded when first opened. `count` is shown until then. `late` is an
 * upload that another section of this parent started: the files load again when it changes.
 * `onUpload` is called even when this section is gone by then.
 */
export function Evidence({
  csrfToken,
  path,
  label,
  gone,
  count,
  late,
  onUpload,
  onRemove,
}: {
  csrfToken: string;
  path: string;
  label: string;
  gone: string;
  count: number;
  late?: Upload | undefined;
  onUpload: (upload: Upload) => void;
  onRemove?: () => void;
}) {
  // Stays true, so a chosen file survives closing.
  const [opened, setOpened] = useState(false);
  const [loaded, setLoaded] = useState<number | null>(null);
  return (
    <details
      className="evidence"
      onToggle={(event) => {
        if (event.currentTarget.open) setOpened(true);
      }}
    >
      <summary>{`${label} (${loaded ?? count})`}</summary>
      {opened && (
        <Files
          csrfToken={csrfToken}
          path={path}
          gone={gone}
          late={late}
          onUpload={onUpload}
          onRemove={onRemove}
          onCount={setLoaded}
        />
      )}
    </details>
  );
}
