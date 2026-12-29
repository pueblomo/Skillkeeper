import { useState } from 'react';
import { type KnowledgeItem, listKnowledge } from '../../shared/api/knowledge';
import { Parts, sentence } from '../../shared/ui/form';
import { isWebUrl, Markdown, WebLink } from '../../shared/ui/Markdown';
import { usePanel } from '../../shared/ui/usePanel';

/** The source and body of an item. */
export function Content({ item, top }: { item: KnowledgeItem; top: 4 | 5 }) {
  return (
    <>
      {item.kind === 'LINK' && (
        <p>
          {isWebUrl(item.source) ? (
            <WebLink href={item.source}>{item.source}</WebLink>
          ) : (
            item.source
          )}
        </p>
      )}
      {item.kind === 'BOOK' && item.source && (
        <Parts parts={[['Book reference', item.source]]} />
      )}
      <Markdown source={item.body} top={top} />
    </>
  );
}

const noMessage = () => '';

function Linked({ competencyId }: { competencyId: string }) {
  const { data, loadFailed, pending, prefix, retry } = usePanel(
    listKnowledge,
    noMessage,
  );
  const linked = data?.filter((item) =>
    item.competencyIds.includes(competencyId),
  );
  return (
    <div id={`${prefix}-content`} tabIndex={-1}>
      {loadFailed && (
        <div className="field">
          <p className="form-error" role="alert">
            Could not load your material.
          </p>
          <button
            type="button"
            id={`${prefix}-retry`}
            disabled={pending}
            onClick={() => void retry('content')}
          >
            Retry loading material
          </button>
        </div>
      )}
      {!linked && !loadFailed && (
        <p className="status-detail">Loading your material…</p>
      )}
      {linked?.length === 0 && (
        <p className="status-detail">No linked material.</p>
      )}
      {linked && linked.length > 0 && (
        <ul className="item-list">
          {linked.map((item) => (
            <li key={item.id}>
              <h4>{item.title}</h4>
              <p className="status-detail">
                {sentence(item.kind)} · {sentence(item.status)}
              </p>
              <Content item={item} top={5} />
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

/** The items linked to a competency, loaded each time it is opened. */
export function Material({ competencyId }: { competencyId: string }) {
  const [open, setOpen] = useState(false);
  return (
    <details
      className="material"
      onToggle={(event) => setOpen(event.currentTarget.open)}
    >
      <summary>Material</summary>
      {open && <Linked competencyId={competencyId} />}
    </details>
  );
}
