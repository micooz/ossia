import { soundJobWarning } from '@ossia/viewer/sounds.ts';
import { createUuid } from '@ossia/viewer/utils/uuid.ts';

import { checkLanSession } from '../../components/lanAccess.ts';
import type {
  AgentStatus,
  DocumentPage,
  DeleteVersionsArgs,
  Drawing,
  DocumentSummary,
  EditArgs,
  ImportArgs,
  Job,
  JobOutcome,
  LocateArgs,
  LocateOutcome,
  OutputArgs,
  RenderGeometry,
  ScoreComparison,
  ScorePlayback,
  ScoreSettings,
  RestoreArgs,
  RuntimeEvent,
  Selection,
  Version,
  VersionPage,
  DocumentContext,
  UiLanguage,
} from '../../generated/protocol.ts';
import { jobStateKey, translate } from '../../i18n.tsx';
import type { LibraryMemory } from '../hooks/useLibraryMemory.ts';
import type { streamDiagnostics } from './diagnostics.ts';

export class ApiError extends Error {
  constructor(
    publicStatus: number,
    code: string,
    message: string,
    detail?: unknown,
    requestId?: string | null,
  ) {
    super(message);
    this.status = publicStatus;
    this.code = code;
    this.detail = detail;
    this.requestId = requestId ?? null;
  }
  status: number;
  code: string;
  detail?: unknown;
  requestId: string | null;
}
export function makeApi(language: () => UiLanguage, signal?: AbortSignal) {
  const clientId = createUuid();
  async function request(path: string, init: RequestInit = {}) {
    const response = await fetch(`/api/v1${path}`, {
      ...init,
      signal: init.signal ?? signal,
    });
    checkLanSession(response);
    if (!response.ok) {
      const body = await response.json().catch(() => null);
      const error = body?.error;
      throw new ApiError(
        response.status,
        error?.code ?? 'http-error',
        error?.message ?? translate(language(), 'requestFailed', { status: response.status }),
        error?.detail,
        response.headers.get('X-Ossia-Request-Id'),
      );
    }
    return response;
  }
  async function json<T>(path: string, init?: RequestInit): Promise<T> {
    return (await request(path, init)).json();
  }
  const post = <T>(path: string, body: unknown = {}) =>
    json<T>(path, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(body),
    });
  return {
    clientId,
    context: (documentId: string) => json<DocumentContext>(`/documents/${documentId}/context`),
    memory: (id: string, render: string) =>
      json<LibraryMemory>(`/documents/${id}/memory/${render}`),
    saveMemory: (id: string, render: string, values: LibraryMemory, seed = false) =>
      json<LibraryMemory>(`/documents/${id}/memory/${render}`, {
        method: seed ? 'POST' : 'PUT',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ values, clientId }),
        keepalive: true,
      }),
    drawing: (documentId: string, renderKey: string, version?: string | null) =>
      json<Drawing>(
        `/documents/${documentId}/drawing/${renderKey}${version ? '?version=' + encodeURIComponent(version) : ''}`,
      ),
    scoreSettings: (documentId: string) => json<ScoreSettings>(`/documents/${documentId}/settings`),
    saveScoreSettings: (documentId: string, settings: ScoreSettings) =>
      json<ScoreSettings>(`/documents/${documentId}/settings`, {
        method: 'PUT',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(settings),
      }),
    saveDrawing: (
      documentId: string,
      drawing: Drawing,
      renderKey: string,
      version?: string | null,
    ) =>
      json<Drawing>(
        `/documents/${documentId}/drawing/${renderKey}${version ? '?version=' + encodeURIComponent(version) : ''}`,
        {
          method: 'PUT',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify(drawing),
        },
      ),
    setLanguage: (language: UiLanguage) =>
      json<UiLanguage>('/ui-language', {
        method: 'PUT',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ language }),
      }),
    status: () => json<AgentStatus>('/status'),
    documents: async () => {
      const items: DocumentSummary[] = [];
      let offset = 0;
      for (;;) {
        const page = await json<DocumentPage>(`/documents?limit=200&offset=${offset}`);
        items.push(...page.items);
        if (page.nextOffset === null) return items;
        offset = page.nextOffset;
      }
    },
    history: async (id: string) => {
      const items: Version[] = [];
      let offset = 0;
      for (;;) {
        const page = await json<VersionPage>(
          `/documents/${id}/versions?limit=200&offset=${offset}`,
        );
        items.push(...page.items);
        if (page.nextOffset === null) return items.sort((a, b) => b.seq - a.seq);
        offset = page.nextOffset;
      }
    },
    deleteVersions: (id: string, versionIds: string[]) =>
      post<null>(`/documents/${id}/versions/delete`, { versionIds } satisfies DeleteVersionsArgs),
    selection: (
      documentId: string,
      body: Selection,
      previousAnnotations?: Selection['annotations'],
    ) =>
      json<DocumentContext>(`/documents/${documentId}/selection`, {
        method: 'PUT',
        headers: {
          'Content-Type': 'application/json',
          'X-Ossia-Client-Id': clientId,
        },
        body: JSON.stringify({ ...body, previousAnnotations }),
      }),
    locate: (documentId: string, body: LocateArgs) =>
      post<LocateOutcome>(`/documents/${documentId}/locate`, body),
    compare: (left: string, right: string) =>
      json<ScoreComparison>(`/renders/${left}/compare/${right}`),
    geometry: (key: string) => json<RenderGeometry>(`/renders/${key}/geometry`),
    playback: (key: string) => json<ScorePlayback>(`/renders/${key}/playback`),
    page: async (key: string, page: number, pageSignal?: AbortSignal) => {
      if (!pageSignal || !signal) {
        return (await request(`/renders/${key}/pages/${page}`, { signal: pageSignal })).blob();
      }
      const controller = new AbortController();
      const abort = () => controller.abort();
      if (pageSignal.aborted || signal.aborted) abort();
      else {
        pageSignal.addEventListener('abort', abort, { once: true });
        signal.addEventListener('abort', abort, { once: true });
      }
      try {
        return await (
          await request(`/renders/${key}/pages/${page}`, { signal: controller.signal })
        ).blob();
      } finally {
        pageSignal.removeEventListener('abort', abort);
        signal.removeEventListener('abort', abort);
      }
    },
    renderVersion: (id: string, version: string) =>
      post<Job>(`/documents/${id}/versions/${version}/render`),
    edit: (args: EditArgs) => post<null>(`/documents/${args.documentId}/edits`, args),
    restore: (documentId: string, args: RestoreArgs) =>
      post<Job>(`/documents/${documentId}/restore`, args),
    output: (args: OutputArgs) => post<Job>('/outputs', args),
    outputFile: async (jobId: string) => (await request(`/jobs/${jobId}/output`)).blob(),
    outputBatchFile: async (jobId: string, index: number) =>
      (await request(`/jobs/${jobId}/outputs/${index}`)).blob(),
    outputDownloadUrl: (jobId: string, fileName: string) =>
      `/api/v1/jobs/${encodeURIComponent(jobId)}/output?${new URLSearchParams({ filename: fileName })}`,
    reveal: (id: string) => post<{ opened: boolean }>(`/jobs/${id}/reveal`),
    job: (id: string) => json<JobOutcome>(`/jobs/${id}`),
    cancel: (id: string) => post<JobOutcome>(`/jobs/${id}/cancel`),
    import: (file: File, metadata: Omit<ImportArgs, 'path'>) => {
      const form = new FormData();
      form.append('metadata', JSON.stringify(metadata));
      form.append('file', file);
      return json<Job>('/documents', { method: 'POST', body: form });
    },
    async waitJob<T>(initial: Job, onUpdate?: (outcome: JobOutcome) => void): Promise<T> {
      let job = initial;
      while (job.state === 'queued' || job.state === 'running') {
        await delay(200, signal);
        const outcome = await json<JobOutcome>(`/jobs/${job.jobId}`);
        job = outcome.job;
        onUpdate?.(outcome);
      }
      if (job.state !== 'done')
        throw new ApiError(
          422,
          job.error?.code ?? job.state,
          soundJobWarning(language(), job.error?.detail) ??
            job.error?.message ??
            translate(language(), 'jobState', {
              state: translate(language(), jobStateKey(job.state)),
            }),
          job.error?.detail,
        );
      return job.result as T;
    },
    async events(
      snapshot: { instanceId: string; seq: number },
      onEvent: (event: RuntimeEvent) => void,
      observe?: ReturnType<typeof streamDiagnostics>,
    ) {
      const query = new URLSearchParams({
        instanceId: snapshot.instanceId,
        after: String(snapshot.seq),
      });
      const response = await request(`/events?${query}`).catch((error) => {
        observe?.('event-connect', null, error);
        throw error;
      });
      const id = response.headers.get('X-Ossia-Request-Id');
      if (!response.body) {
        observe?.('event-connect', id);
        throw new Error(translate(language(), 'eventsUnsupported'));
      }
      const reader = response.body.getReader();
      observe?.('connected', id);
      const checkSize = (length: number) => {
        if (length > 1024 * 1024) {
          observe?.('event-oversize', id);
          throw new Error(translate(language(), 'eventTooLarge'));
        }
      };
      const decoder = new TextDecoder();
      let buffer = '';
      try {
        for (;;) {
          const { value, done } = await reader.read().catch((error) => {
            observe?.('event-read', id);
            throw error;
          });
          if (done) {
            observe?.('event-read', id);
            break;
          }
          buffer += decoder.decode(value, { stream: true });
          let boundary: RegExpExecArray | null;
          while ((boundary = /\r?\n\r?\n/.exec(buffer))) {
            checkSize(boundary.index);
            const frame = buffer.slice(0, boundary.index);
            buffer = buffer.slice(boundary.index + boundary[0].length);
            let kind = '';
            const data: string[] = [];
            for (const line of frame.split(/\r?\n/)) {
              if (line.startsWith('event:')) kind = line.slice(6).trim();
              if (line.startsWith('data:')) data.push(line.slice(5).replace(/^ /, ''));
            }
            if (kind === 'resync-required') {
              observe?.('event-resync', id);
              return;
            }
            if (kind === 'runtime' && data.length) {
              let event: RuntimeEvent;
              try {
                event = JSON.parse(data.join('\n'));
              } catch (error) {
                observe?.('event-parse', id);
                throw error;
              }
              onEvent(event);
            }
          }
          checkSize(buffer.length);
        }
      } finally {
        await reader.cancel().catch(() => {});
        reader.releaseLock();
      }
    },
  };
}
export type Api = ReturnType<typeof makeApi>;
export { locatorKey, selectionKey } from '@ossia/viewer/utils/api.ts';
export function delay(ms: number, signal?: AbortSignal): Promise<void> {
  return new Promise((resolve, reject) => {
    if (signal?.aborted) {
      reject(signal.reason ?? new DOMException('Aborted', 'AbortError'));
      return;
    }
    const abort = () => {
      clearTimeout(timer);
      reject(signal?.reason ?? new DOMException('Aborted', 'AbortError'));
    };
    const timer = setTimeout(() => {
      signal?.removeEventListener('abort', abort);
      resolve();
    }, ms);
    signal?.addEventListener('abort', abort, { once: true });
  });
}
