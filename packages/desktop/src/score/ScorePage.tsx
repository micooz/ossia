import { ScoreNotice } from '@ossia/viewer/components/ScoreFeedback.tsx';
import { ScoreReader } from '@ossia/viewer/components/ScoreReader.tsx';
import { TooltipProvider } from '@ossia/viewer/components/ui/tooltip.tsx';
import { describe } from '@ossia/viewer/errors.ts';
import { ScoreAppearance } from '@ossia/viewer/hooks/ScoreAppearance.tsx';
import { useModalGestureLock } from '@ossia/viewer/hooks/useModalGestureLock.ts';
import { useScoreFullscreen } from '@ossia/viewer/hooks/useScoreFullscreen.ts';
import { useScoreInteraction } from '@ossia/viewer/hooks/useScoreInteraction.ts';
import { useScorePlayback } from '@ossia/viewer/hooks/useScorePlayback.ts';
import { useScoreViewMemory } from '@ossia/viewer/hooks/useScoreViewMemory.ts';
import { loadScorePlayback } from '@ossia/viewer/utils/renderCache.ts';
import { focusScorePage } from '@ossia/viewer/utils/scoreFocus.ts';
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';

import { lanReader } from '../components/lanAccess.ts';
import { ToastRegion, useToasts } from '../components/Toast.tsx';
import type {
  DocumentState,
  Job,
  ScorePlayback,
  UiLanguage,
  Version,
} from '../generated/protocol.ts';
import { I18nProvider, useI18n } from '../i18n.tsx';
import { registerDialogFallback } from '../polyfills.ts';
import {
  RestoreDialog,
  ScorePageHeader,
  EditorWorkspace,
} from './components/ScorePageSections.tsx';
import { useComparisonSession } from './hooks/useComparison.ts';
import { useDrawing } from './hooks/useDrawing.ts';
import { useLibraryMemory } from './hooks/useLibraryMemory.ts';
import { useScoreSettings } from './hooks/useScoreSettings.ts';
import { useScoreSync } from './hooks/useScoreSync.ts';
import { useSelection } from './hooks/useSelection.ts';
import { useVersionRender } from './hooks/useVersionRender.ts';
import { makeApi } from './utils/api.ts';
import { readComparison, rememberComparison } from './utils/comparisonMemory.ts';
import { panAt } from './utils/deviceMemory.ts';
import {
  documentIdFromLocation,
  pushDocumentIdToLocation,
  scoreDebugFlagsFromLocation,
} from './utils/endpoint.ts';
import { formatDocumentHint } from './utils/scorePageHint.ts';
import { readRememberedVersion, rememberVersion } from './utils/scoreVersionMemory.ts';

export function ScorePage({ fallbackLanguage }: { fallbackLanguage: UiLanguage }) {
  const [language, setLanguage] = useState<UiLanguage>(fallbackLanguage);
  useEffect(() => {
    document.documentElement.lang = language;
  }, [language]);
  return (
    <I18nProvider language={language}>
      <TooltipProvider delayDuration={150}>
        <ScoreApp language={language} onLanguage={setLanguage} />
      </TooltipProvider>
    </I18nProvider>
  );
}

type RestoreConfirmation = { version: Version; document: DocumentState };

function isPendingRenderJob(job: Job) {
  return ['check', 'import'].includes(job.kind) && ['queued', 'running'].includes(job.state);
}

function ScoreApp({
  language,
  onLanguage,
}: {
  language: UiLanguage;
  onLanguage: (language: UiLanguage) => void;
}) {
  const { t } = useI18n();
  const toast = useToasts();
  useModalGestureLock();
  const languageRef = useRef(language);
  useEffect(() => {
    languageRef.current = language;
  }, [language]);
  useEffect(() => {
    const returnFocusToScore = (event: Event) => {
      if (
        !(event.target instanceof HTMLDialogElement) ||
        !event.target.closest('.score-app') ||
        document.querySelector('dialog[open]')
      )
        return;
      focusScorePage();
    };
    document.addEventListener('close', returnFocusToScore, true);
    return () => document.removeEventListener('close', returnFocusToScore, true);
  }, []);
  const lifetime = useMemo(() => new AbortController(), []);
  const api = useMemo(() => makeApi(() => languageRef.current, lifetime.signal), [lifetime]);
  const fullscreen = useScoreFullscreen();
  const documentIdRef = useRef(documentIdFromLocation());
  const debugFlags = useMemo(scoreDebugFlagsFromLocation, []);
  const showHitBoxes = debugFlags.has('hitboxes');
  const [working, setWorking] = useState(false);
  const [notice, setNotice] = useState('');
  const [historyVersion, setHistoryVersion] = useState<string | null>(() =>
    readRememberedVersion(documentIdRef.current),
  );
  const [comparisonSelection, setComparisonSelection] = useState<{
    baseId: string;
    targetId: string;
  } | null>(() => readComparison(documentIdRef.current, historyVersion));
  const [annotationMode, setAnnotationMode] = useState(false);
  const [confirm, setConfirm] = useState<RestoreConfirmation | null>(null);
  const dialog = useRef<HTMLDialogElement>(null);
  const onError = useCallback(
    (error: unknown) => {
      if (lifetime.signal.aborted) return;
      toast.show(describe(error), 'error');
    },
    [lifetime, toast.show],
  );
  const { state, contextRef, applyContext, refresh, notFound } = useScoreSync(
    api,
    lifetime,
    documentIdRef,
    onLanguage,
    onError,
  );
  const drawingDirty = useRef(false);
  const resetDocumentView = useCallback(() => {
    const viewed = readRememberedVersion(documentIdRef.current);
    setHistoryVersion(viewed);
    setComparisonSelection(readComparison(documentIdRef.current, viewed));
    setConfirm(null);
    setNotice('');
    setAnnotationMode(false);
  }, []);
  const selectVersion = useCallback(
    (versionId: string | null) => {
      if (drawingDirty.current) {
        setNotice(t('drawingUnsaved'));
        return;
      }
      setHistoryVersion(versionId);
      rememberVersion(documentIdRef.current, versionId);
    },
    [t],
  );
  const selection = useSelection(api, state.context, contextRef, applyContext, refresh, onError);
  const selectDocument = useCallback(
    (next: string) => {
      if (next === documentIdRef.current) return;
      if (drawingDirty.current) {
        setNotice(t('drawingUnsaved'));
        return;
      }
      documentIdRef.current = next;
      resetDocumentView();
      pushDocumentIdToLocation(next);
      void refresh().catch(onError);
    },
    [onError, refresh, resetDocumentView, t],
  );
  useEffect(() => {
    const onPopState = () => {
      const next = documentIdFromLocation();
      if (next === documentIdRef.current) return;
      if (drawingDirty.current) {
        if (documentIdRef.current) pushDocumentIdToLocation(documentIdRef.current);
        setNotice(t('drawingUnsaved'));
        return;
      }
      documentIdRef.current = next;
      resetDocumentView();
      void refresh().catch(onError);
    };
    window.addEventListener('popstate', onPopState);
    return () => window.removeEventListener('popstate', onPopState);
  }, [onError, refresh, resetDocumentView, t]);
  const doc = state.context?.document;
  const documentId = doc?.documentId;
  const latestVersion = state.versions.reduce<Version | null>(
    (latest, version) => (!latest || version.seq > latest.seq ? version : latest),
    null,
  );
  const draftAvailable =
    !!doc &&
    (doc.editState === 'active' ||
      doc.dirty ||
      (state.versionsReady && doc.sourceHash !== latestVersion?.sourceHash));
  // Validate remembered revisions before either render hook can start a job.
  const available = (id: string) =>
    id === 'draft' ? draftAvailable : state.versions.some((v) => v.versionId === id);
  const compareVersion =
    state.versionsReady &&
    comparisonSelection &&
    available(comparisonSelection.baseId) &&
    available(comparisonSelection.targetId)
      ? comparisonSelection.targetId
      : null;
  const baseId = historyVersion ?? (draftAvailable ? 'draft' : latestVersion?.versionId);
  const selectComparison = useCallback(
    (targetId: string | null) => {
      const next = targetId && baseId ? { baseId, targetId } : null;
      rememberComparison(documentIdRef.current, historyVersion, next);
      setComparisonSelection(next);
    },
    [historyVersion, baseId],
  );
  const scoreSettings = useScoreSettings(api, documentId, onError);
  useEffect(() => {
    if (documentId && documentId === documentIdRef.current) resetDocumentView();
  }, [documentId, resetDocumentView]);
  useEffect(() => {
    if (
      !state.versionsReady ||
      state.versionsLoading ||
      !documentId ||
      documentIdRef.current !== documentId ||
      state.documentId !== documentId
    )
      return;
    if (historyVersion && !state.versions.some((version) => version.versionId === historyVersion)) {
      selectVersion(null);
      selectComparison(null);
    } else if (comparisonSelection && !compareVersion) selectComparison(null);
  }, [
    comparisonSelection,
    compareVersion,
    documentId,
    historyVersion,
    selectVersion,
    selectComparison,
    state.documentId,
    state.versions,
    state.versionsLoading,
    state.versionsReady,
  ]);
  useEffect(() => {
    document.title = notFound ? t('scoreNotFoundDocumentTitle') : (doc?.title ?? t('appName'));
  }, [doc?.title, language, notFound, t]);
  useEffect(() => {
    if (fullscreen.active && (!doc || notFound)) fullscreen.exit();
  }, [doc, fullscreen.active, fullscreen.exit, notFound]);
  useEffect(() => {
    const element = dialog.current;
    if (!element) return;
    registerDialogFallback(element);
    if (confirm) element.showModal();
    else if (element.open) element.close();
  }, [confirm]);
  useEffect(() => {
    if (!notice) return;
    toast.show(notice, 'info');
    setNotice('');
  }, [notice, toast.show]);
  async function operate(action: () => Promise<unknown>) {
    setWorking(true);
    try {
      await action();
      await refresh();
    } catch (error) {
      onError(error);
      await refresh().catch(onError);
    } finally {
      setWorking(false);
    }
  }
  function requestRestore(version: Version) {
    const document = contextRef.current?.document;
    if (document) setConfirm({ version, document });
  }
  async function restore() {
    const pending = confirm;
    setConfirm(null);
    if (!pending) return;
    const current = pending.document;
    const version = pending.version;
    if (!current.headVersionId) {
      onError(new Error('Restore requires a current document version'));
      return;
    }
    const baseVersionId = current.headVersionId;
    await operate(async () => {
      const job = await api.restore(current.documentId, {
        versionId: version.versionId,
        baseVersionId,
        expectedSourceHash: current.sourceHash,
        discardCurrentEdit: true,
        author: 'user',
        summary: t('restoreSummary', { version: version.seq }),
        waitMs: null,
      });
      await api.waitJob(job);
      selectVersion(null);
      selectComparison(null);
      setNotice(t('restoredVersion', { version: version.seq }));
    });
  }
  const render = state.context?.render;
  const stale = !!doc && !!render && doc.sourceHash !== render.manifest.sourceHash;
  const viewKey = `${documentId ?? 'none'}:${historyVersion ?? 'draft'}`;
  // A previously current version can become historical while the score is closed.
  const pinnedBase = comparisonSelection?.baseId;
  const comparisonHistory = !comparisonSelection
    ? historyVersion
    : !compareVersion || pinnedBase === 'draft' || (!historyVersion && pinnedBase === baseId)
      ? null
      : comparisonSelection.baseId;
  const versionRender = useVersionRender(api, documentId ?? null, comparisonHistory);
  const historyRender = historyVersion ? versionRender.render : null;
  const targetRender = historyVersion ? historyRender : (render ?? null);
  const drawing = useDrawing(api, documentId, targetRender?.renderKey, historyVersion);
  drawingDirty.current = drawing.dirty;
  const nextMemory = useLibraryMemory(
    api,
    documentId,
    historyVersion,
    targetRender?.renderKey,
    targetRender?.manifest.sourceHash,
    onError,
  );
  const loadedMemory = drawing.renderKey === targetRender?.renderKey ? nextMemory : null;
  // Keep the canvas and playback together while the next render's memory loads.
  const previous = useRef<{
    key: string;
    memory: typeof loadedMemory;
    render: typeof targetRender;
  } | null>(null);
  useLayoutEffect(() => {
    if (loadedMemory)
      previous.current = { key: viewKey, memory: loadedMemory, render: targetRender };
    else if (previous.current?.key !== viewKey) previous.current = null;
  }, [loadedMemory, viewKey, targetRender]);
  const prior = previous.current?.key === viewKey ? previous.current : null;
  const memory = loadedMemory ?? prior?.memory;
  const activeRender = loadedMemory ? targetRender : (prior?.render ?? null);
  const viewMemory = useScoreViewMemory(
    memory ? (documentId ?? null) : null,
    historyVersion,
    memory?.store,
  );
  const { layout, zoom, initialPan, setLayout, setZoom, savePan } = viewMemory;
  const comparison = useComparisonSession(api, documentId ?? null, {
    viewedId: historyVersion,
    baseHistoryId: comparisonHistory,
    targetId: compareVersion,
    viewedHistory: versionRender,
    currentRender: stale ? null : (render ?? null),
    currentVersion: draftAvailable ? null : latestVersion,
    versions: state.versions,
  });
  const jobs =
    state.status?.jobs.filter(
      (job) => job.documentId === documentId && ['queued', 'running'].includes(job.state),
    ) ?? [];
  const renderPending =
    !render &&
    (jobs.some(isPendingRenderJob) || (!!doc?.lastCheck && isPendingRenderJob(doc.lastCheck)));
  const connected = state.connection === 'connected';
  const agentEditing =
    connected && !historyVersion && !compareVersion && doc?.editState === 'active';
  const drawingAvailable =
    connected &&
    !!activeRender &&
    !!loadedMemory &&
    !agentEditing &&
    !compareVersion &&
    !working &&
    drawing.ready;
  const annotationAvailable =
    connected &&
    !agentEditing &&
    !stale &&
    !working &&
    !!render &&
    render.manifest.sourceHash === doc?.sourceHash &&
    !historyVersion &&
    !compareVersion;
  const playbackEnabled =
    connected &&
    !agentEditing &&
    !working &&
    !compareVersion &&
    (historyVersion ? !!historyRender : annotationAvailable);
  const selectedMeasure = historyVersion
    ? undefined
    : selection.selected.findLast((target) => target.kind === 'measure')?.locator.measureStart;
  const playback = useScorePlayback(
    api,
    activeRender,
    memory ? documentId : undefined,
    viewKey,
    playbackEnabled && !!scoreSettings.settings,
    onError,
    scoreSettings.settings,
    selectedMeasure,
    undefined,
    memory?.store,
  );
  const [loadedPlayback, setLoadedPlayback] = useState<{
    key: string;
    timeline: Pick<ScorePlayback, 'parts' | 'notes'>;
  } | null>(null);
  const settingsRenderKey = playback.render?.renderKey;
  const settingsPlayback = settingsRenderKey
    ? loadedPlayback?.key === settingsRenderKey
      ? loadedPlayback.timeline
      : null
    : { parts: [], notes: [] };
  useEffect(() => {
    let live = true;
    setLoadedPlayback(null);
    if (settingsRenderKey) {
      void loadScorePlayback(api, settingsRenderKey)
        .then((timeline) => {
          if (live) setLoadedPlayback({ key: settingsRenderKey, timeline });
        })
        .catch(() => {
          if (live)
            setLoadedPlayback({ key: settingsRenderKey, timeline: { parts: [], notes: [] } });
        });
    }
    return () => {
      live = false;
    };
  }, [api, settingsRenderKey]);
  const tools = useScoreInteraction({
    playback,
    playbackEnabled,
    fullscreen,
    drawingAvailable,
    annotationAvailable,
    annotationMode,
    setAnnotationMode,
  });
  const exportVersionId = historyVersion ?? doc?.headVersionId ?? null;
  const viewingVersion =
    state.versions.find((version) => version.versionId === historyVersion) ?? null;
  const documentHint = doc
    ? formatDocumentHint({
        doc,
        editActivity: state.context?.editActivity,
        stale: stale && !compareVersion,
        jobs,
        language,
        t,
      })
    : '';
  const showFeatureToolbar =
    agentEditing ||
    annotationAvailable ||
    (viewingVersion && connected && !working) ||
    fullscreen.active;
  return (
    <ScoreAppearance documentId={memory ? (documentId ?? null) : null} store={memory?.store}>
      <ScoreReader
        tools={tools}
        className="app"
        showTools={!compareVersion && !!showFeatureToolbar}
        editing={agentEditing}
        onRestoreVersion={
          !lanReader && viewingVersion ? () => requestRestore(viewingVersion) : undefined
        }
        onStylusOnly={(enabled) =>
          toast.show(enabled ? t('drawingStylusEnabled') : t('drawingTouchEnabled'))
        }
        notice={
          doc &&
          !notFound &&
          !compareVersion &&
          drawing.error && (
            <ScoreNotice>
              <span role="alert">
                <button type="button" className="score-drawing-error" onClick={drawing.retry}>
                  {t('drawingSaveFailed')}
                </button>
              </span>
            </ScoreNotice>
          )
        }
        header={(toolbar) => (
          <ScorePageHeader
            api={api}
            doc={doc}
            notFound={notFound}
            versions={state.versions}
            draftAvailable={draftAvailable}
            historyVersion={historyVersion}
            comparison={comparison}
            compareVersion={compareVersion}
            render={render ?? null}
            documentHint={documentHint}
            exportVersionId={exportVersionId}
            onSelectDocument={selectDocument}
            onViewVersion={selectVersion}
            onCompare={selectComparison}
            onClearNotice={() => setNotice('')}
            featureToolbar={toolbar}
            drawing={drawing}
            webBaseUrl={state.status?.runtime.webBaseUrl ?? null}
            scoreSettings={scoreSettings}
            settingsPlayback={settingsPlayback}
            onError={onError}
            onRefreshVersions={refresh}
          />
        )}
      >
        <EditorWorkspace
          draftHint={documentHint}
          api={api}
          doc={doc}
          notFound={notFound}
          connected={connected}
          stale={stale}
          historyVersion={historyVersion}
          comparison={comparison}
          compareVersion={compareVersion}
          render={render ?? null}
          renderPending={renderPending}
          agentEditing={agentEditing}
          editFocus={agentEditing ? state.context?.editActivity?.focus : undefined}
          layout={layout}
          onLayoutChange={setLayout}
          zoom={zoom}
          onZoomChange={setZoom}
          selection={
            historyVersion
              ? { ...selection, annotations: memory?.memory.annotations ?? [] }
              : selection
          }
          playback={playback}
          versionRender={versionRender}
          annotationMode={tools.annotationActive}
          onAnnotationMode={setAnnotationMode}
          viewKey={viewKey}
          initialPan={
            memory?.pendingPosition && zoom !== null
              ? panAt(memory.pendingPosition, { layout, zoom })
              : initialPan
          }
          onPanChange={savePan}
          showHitBoxes={showHitBoxes}
          debugAgentRing={debugFlags.has('ring')}
          drawing={drawing}
          {...tools.options}
        />
        <RestoreDialog
          dialogRef={dialog}
          onCancel={() => setConfirm(null)}
          onConfirm={() => void restore()}
        />
        <ToastRegion toasts={toast.toasts} onDismiss={toast.dismiss} />
      </ScoreReader>
    </ScoreAppearance>
  );
}
