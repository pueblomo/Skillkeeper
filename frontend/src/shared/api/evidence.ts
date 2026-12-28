import {
  ApiFailure,
  array,
  body,
  number,
  record,
  request,
  text,
  write,
} from './http';

/** A file linked to a practice session. */
export type EvidenceFile = {
  id: string;
  name: string;
  mediaType: string;
  byteSize: number;
  /** Unix seconds. */
  createdAt: number;
};

/** The files of a session, oldest first, and what the server accepts. */
export type EvidenceList = {
  maxBytes: number;
  /** Without dots. */
  extensions: string[];
  items: EvidenceFile[];
};

export async function listEvidence(
  sessionId: string,
  signal?: AbortSignal,
): Promise<EvidenceList> {
  const response = await request(`sessions/${sessionId}/evidence`, {
    signal: signal ?? null,
  });
  const data = await body(response);
  return {
    maxBytes: number(data['maxBytes']),
    extensions: array(data['extensions']).map(text),
    items: array(data['items'])
      .map((entry) => record(entry, response.status))
      .map((item) => ({
        id: text(item['id']),
        name: text(item['name']),
        mediaType: text(item['mediaType']),
        byteSize: number(item['byteSize']),
        createdAt: number(item['createdAt']),
      })),
  };
}

/** A server that refuses a large file early looks like a lost connection, so it is not sent. */
export async function uploadEvidence(
  csrfToken: string,
  sessionId: string,
  file: File,
  maxBytes: number,
): Promise<void> {
  if (file.size > maxBytes) throw new ApiFailure(413);
  await request(
    `sessions/${sessionId}/evidence/${encodeURIComponent(file.name)}`,
    { method: 'POST', headers: { 'X-CSRF-Token': csrfToken }, body: file },
  );
}

export const removeEvidence = (
  csrfToken: string,
  sessionId: string,
  id: string,
) => write(csrfToken, 'DELETE', `sessions/${sessionId}/evidence/${id}`);

export const attachmentUrl = (id: string) => `/api/v1/attachments/${id}`;
