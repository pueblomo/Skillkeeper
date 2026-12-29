import type { ReactNode } from 'react';

// A subset of Markdown, built only from React elements: raw HTML stays text and nothing is loaded.

export const isWebUrl = (url: string) => /^https?:\/\//i.test(url);

export function WebLink({
  href,
  children,
}: {
  href: string;
  children: string;
}) {
  return (
    <a href={href} target="_blank" rel="noopener noreferrer">
      {children}
    </a>
  );
}

// Code, [text](url), **bold**, *italic*, bare URL. No part can backtrack across its own delimiter.
const inlinePattern =
  /`([^`]+)`|\[([^[\]]*)\]\(((?:[^()\s]|\([^()\s]*\))*)\)|(?<![\p{L}\p{N}*])\*\*(?![\s*])([^*]*[^\s*])\*\*(?![\p{L}\p{N}*])|(?<![\p{L}\p{N}*])\*(?![\s*])([^*]*[^\s*])\*(?![\p{L}\p{N}*])|(?<![^\s(])(https?:\/\/[^\s<>`]+)/giu;

/** Where the URL ends: punctuation after it belongs to the sentence. */
function urlEnd(found: string) {
  let end = found.length;
  while (end > 0) {
    const last = found.charAt(end - 1);
    const url = found.slice(0, end);
    const unopened =
      last === ')' && url.split(')').length > url.split('(').length;
    if (!unopened && !'.,;:!?\'"*]'.includes(last)) break;
    end -= 1;
  }
  return end;
}

function inline(source: string): ReactNode[] {
  const parts: ReactNode[] = [];
  let done = 0;
  for (const match of source.matchAll(inlinePattern)) {
    const [all, code, label, target, bold, italic, bare] = match;
    const key = match.index;
    parts.push(source.slice(done, key));
    done = key + all.length;
    if (code !== undefined) parts.push(<code key={key}>{code}</code>);
    else if (target !== undefined)
      parts.push(
        isWebUrl(target) ? (
          <WebLink key={key} href={target}>
            {label || target}
          </WebLink>
        ) : (
          all
        ),
      );
    else if (bold !== undefined)
      parts.push(<strong key={key}>{inline(bold)}</strong>);
    else if (italic !== undefined)
      parts.push(<em key={key}>{inline(italic)}</em>);
    else if (bare !== undefined) {
      const url = bare.slice(0, urlEnd(bare));
      parts.push(
        <WebLink key={key} href={url}>
          {url}
        </WebLink>,
        bare.slice(url.length),
      );
    }
  }
  parts.push(source.slice(done));
  return parts;
}

const fence = /^(```+)[^`]*$/;
const headingLine = /^(#{1,6}) +(.*)$/;
const bulletLine = /^[-*] +(.*)$/;
const numberLine = /^\d+\. +(.*)$/;
const startsBlock = (line: string) =>
  !line.trim() ||
  [fence, headingLine, bulletLine, numberLine].some((start) =>
    start.test(line),
  );

function blocks(source: string, top: number): ReactNode[] {
  const lines = source.split(/\r?\n/);
  const found: ReactNode[] = [];
  let at = 0;
  /** The next lines as long as they pass. */
  const take = (passes: (line: string) => boolean) => {
    const from = at;
    while (at < lines.length && passes(lines[at] ?? '')) at += 1;
    return lines.slice(from, at);
  };
  while (at < lines.length) {
    const key = at;
    const line = lines[at] ?? '';
    const heading = headingLine.exec(line);
    const list = [bulletLine, numberLine].find((start) => start.test(line));
    if (!line.trim()) at += 1;
    else if (fence.test(line)) {
      at += 1;
      // Only a fence at least as long closes it, so it can quote shorter ones.
      const ticks = fence.exec(line)?.[1] ?? '';
      const code = take(
        (next) => !(next.startsWith(ticks) && fence.test(next)),
      );
      at += 1;
      found.push(
        <pre key={key}>
          <code>{code.join('\n')}</code>
        </pre>,
      );
    } else if (heading) {
      at += 1;
      const level = Math.min(top - 1 + (heading[1]?.length ?? 1), 6);
      const Heading = `h${level}` as 'h4' | 'h5' | 'h6';
      found.push(<Heading key={key}>{inline(heading[2] ?? '')}</Heading>);
    } else if (list) {
      const items = take((next) => list.test(next)).map((entry, index) => (
        <li key={index}>{inline(list.exec(entry)?.[1] ?? '')}</li>
      ));
      found.push(
        list === bulletLine ? (
          <ul key={key}>{items}</ul>
        ) : (
          // The typed number, so a list split by a blank line or code goes on.
          <ol key={key} start={parseInt(line, 10)}>
            {items}
          </ol>
        ),
      );
    } else {
      const text = take((next) => !startsBlock(next));
      found.push(<p key={key}>{inline(text.join('\n'))}</p>);
    }
  }
  return found;
}

/** `top` is the level of a `#` heading: one below the item's own title. */
export function Markdown({ source, top }: { source: string; top: 4 | 5 }) {
  if (!source.trim()) return null;
  return <div className="markdown">{blocks(source, top)}</div>;
}
