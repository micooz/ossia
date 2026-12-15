import { useCallback, useEffect, useMemo, useRef, useState } from 'react';

import type {
  UnpitchedSound,
  PlaybackNoteGroup,
  RenderReference,
  ScorePlayback,
  ScoreSettings,
} from '../../generated/protocol.ts';
import { useI18n } from '../../i18n.tsx';
import { scoreAudio } from '../scoreAudio.ts';
import { ApiError } from '../utils/api.ts';
import type { Api } from '../utils/api.ts';
import { prepareWindow, scheduleWindow } from '../utils/playbackSchedule.ts';
import { auditionAttacks, playbackInstrument } from '../utils/playbackSounds.ts';
import {
  adjacentAuditionGroup,
  auditionMembers,
  combinedAuditionGroup,
  groupAt,
  measureSpanAt,
  playheadOnset,
  simultaneousGroups,
} from '../utils/playbackTimeline.ts';
import { loadScorePlayback, peekScorePlayback } from '../utils/renderCache.ts';

export type PlaybackPhase = 'idle' | 'loading' | 'playing' | 'paused' | 'unavailable';

interface PlaybackState {
  phase: PlaybackPhase;
  available: boolean;
  timeline: ScorePlayback | null;
  position: number;
  activeGroup: PlaybackNoteGroup | null;
  activeSounds: UnpitchedSound[];
  playheadGroup: PlaybackNoteGroup | null;
  playhead: boolean;
}

const EMPTY_STATE: PlaybackState = {
  phase: 'idle',
  available: false,
  timeline: null,
  position: 0,
  activeGroup: null,
  activeSounds: [],
  playheadGroup: null,
  playhead: false,
};

const LOOKAHEAD_SECONDS = 0.18;
const START_LEAD_SECONDS = 0.03;
const START_BUFFER_SECONDS = 1.25;
const PREFETCH_SECONDS = 4;

/** Own score playback timing, audio scheduling, audition state and the playhead. */
export function useScorePlayback(
  api: Api,
  latestRender: RenderReference | null,
  viewKey: string,
  enabled: boolean,
  onError: (error: unknown) => void,
  settings: ScoreSettings | null,
  selectedMeasure?: number,
) {
  const { language } = useI18n();
  const [state, setState] = useState<PlaybackState>(EMPTY_STATE);
  const [session, setSession] = useState<{ viewKey: string; render: RenderReference } | null>(null);
  const [unavailableReason, setUnavailableReason] = useState<string | null>(null);
  // A pause keeps the same render so the playhead and timeline stay aligned when resuming.
  const render =
    enabled &&
    session?.viewKey === viewKey &&
    session.render.manifest.sourceHash === latestRender?.manifest.sourceHash
      ? session.render
      : latestRender;
  const timelineRef = useRef<ScorePlayback | null>(null);
  const settingsRef = useRef(settings);
  settingsRef.current = settings;
  const phaseRef = useRef<PlaybackPhase>('idle');
  const positionRef = useRef(0);
  // Audio scheduling starts slightly early; the playhead must never paint before the selected note.
  const positionFloorRef = useRef(0);
  const anchorRef = useRef(0);
  const scheduledIndexRef = useRef(0);
  const preloadIndexRef = useRef(0);
  const transport = useRef(0);
  const auditionRef = useRef<number | null>(null);
  const auditionGroupRef = useRef<PlaybackNoteGroup | null>(null);
  const auditionRequest = useRef(0);
  const playheadGroupRef = useRef<PlaybackNoteGroup | null>(null);
  const resumeReadyRef = useRef(false);
  const timerRef = useRef<number | null>(null);
  const frameRef = useRef<number | null>(null);
  const starting = useRef<Promise<void> | null>(null);
  const generation = useRef(0);
  const seekRef = useRef<Promise<void> | null>(null);
  const seekTargetRef = useRef<number | null>(null);

  const setPhase = useCallback((phase: PlaybackPhase) => {
    phaseRef.current = phase;
    setState((current) => ({ ...current, phase }));
  }, []);

  const publishPosition = useCallback((position: number) => {
    positionRef.current = position;
    const timeline = timelineRef.current;
    if (!timeline) {
      setState((current) => ({ ...current, position, playhead: false }));
      return;
    }
    const playheadGroup = groupAt(timeline, position) ?? playheadGroupRef.current;
    playheadGroupRef.current = playheadGroup;
    setState((current) => ({
      ...current,
      position,
      playheadGroup,
      playhead: true,
    }));
  }, []);

  const clearScheduler = useCallback(() => {
    if (timerRef.current !== null) {
      window.clearTimeout(timerRef.current);
      timerRef.current = null;
    }
    if (frameRef.current !== null) {
      window.cancelAnimationFrame(frameRef.current);
      frameRef.current = null;
    }
  }, []);

  const finish = useCallback(
    (natural = true) => {
      clearScheduler();
      transport.current++;
      scoreAudio.stopAll(natural);
      playheadGroupRef.current = null;
      positionRef.current = 0;
      positionFloorRef.current = 0;
      scheduledIndexRef.current = 0;
      seekRef.current = null;
      seekTargetRef.current = null;
      resumeReadyRef.current = false;
      setSession(null);
      setState((current) => ({
        ...current,
        phase: 'idle',
        position: 0,
        playheadGroup: null,
        playhead: false,
      }));
      phaseRef.current = 'idle';
    },
    [clearScheduler],
  );

  const schedule = useCallback(() => {
    const timeline = timelineRef.current;
    if (!timeline || phaseRef.current !== 'playing') return;
    const now = scoreAudio.now();
    const position = now - anchorRef.current;
    if (position >= timeline.durationSeconds + 0.02) {
      finish();
      return;
    }
    const horizon = position + LOOKAHEAD_SECONDS;
    const batch = scheduleWindow(timeline.notes, scheduledIndexRef.current, position, horizon);
    for (const note of batch.notes) {
      void scoreAudio
        .play(
          [note.pitch],
          anchorRef.current + note.startSeconds,
          note.durationSeconds,
          playbackInstrument(note.instrument, note.partId, settingsRef.current),
          !!note.ornamentAnchor,
          0,
          note,
        )
        .catch(onError);
    }
    scheduledIndexRef.current = batch.nextIndex;
    const upcoming = prepareWindow(
      timeline,
      settingsRef.current,
      preloadIndexRef.current,
      position + PREFETCH_SECONDS,
    );
    preloadIndexRef.current = upcoming.nextIndex;
    if (upcoming.attacks.length) {
      const run = transport.current;
      void scoreAudio.preload(upcoming.attacks).catch((error) => {
        if (transport.current !== run) return;
        finish(false);
        onError(error);
      });
    }
    timerRef.current = window.setTimeout(schedule, 60);
  }, [finish, onError]);

  const tick = useCallback(() => {
    if (phaseRef.current !== 'playing') return;
    const position = Math.max(positionFloorRef.current, scoreAudio.now() - anchorRef.current);
    publishPosition(position);
    frameRef.current = window.requestAnimationFrame(tick);
  }, [publishPosition]);

  const beginAt = useCallback(
    async (offset: number) => {
      const timeline = timelineRef.current;
      if (!timeline || !enabled) return;
      const run = generation.current;
      const instruments = JSON.stringify(settingsRef.current?.instruments ?? {});
      const request = ++transport.current;
      clearScheduler();
      scoreAudio.stopAll();
      const safeOffset = Math.min(
        Math.max(0, Number.isFinite(offset) ? offset : 0),
        timeline.durationSeconds,
      );
      const initial = prepareWindow(
        timeline,
        settingsRef.current,
        0,
        safeOffset + START_BUFFER_SECONDS,
        safeOffset,
      );
      try {
        await Promise.all([scoreAudio.resume(), scoreAudio.preload(initial.attacks)]);
      } catch (error) {
        if (request !== transport.current) return;
        finish(false);
        throw error;
      }
      if (request !== transport.current || run !== generation.current) return;
      if (instruments !== JSON.stringify(settingsRef.current?.instruments ?? {})) {
        setPhase('paused');
        return;
      }
      preloadIndexRef.current = initial.nextIndex;
      anchorRef.current = scoreAudio.now() + START_LEAD_SECONDS - safeOffset;
      positionFloorRef.current = safeOffset;
      scheduledIndexRef.current = initial.firstOnset;
      resumeReadyRef.current = false;
      publishPosition(safeOffset);
      for (const { note, pitch, instrument, offset } of initial.attacks) {
        if (!offset) break;
        void scoreAudio
          .play(
            [pitch],
            anchorRef.current + safeOffset,
            note.durationSeconds - offset,
            instrument,
            true,
            offset,
            note,
          )
          .catch(onError);
      }
      setPhase('playing');
      schedule();
      tick();
    },
    [clearScheduler, enabled, finish, onError, publishPosition, schedule, setPhase, tick],
  );

  const play = useCallback(async () => {
    if (starting.current) return starting.current;
    const timeline = timelineRef.current;
    if (!timeline || !enabled || !render) return;
    const run = generation.current;
    setSession({ viewKey, render });
    auditionRequest.current++;
    const playing = (async () => {
      try {
        const wasPaused = phaseRef.current === 'paused';
        const canResume = resumeReadyRef.current;
        const selectedSpan =
          selectedMeasure === undefined
            ? undefined
            : timeline.systems.find(
                (span) =>
                  span.measureStart <= selectedMeasure && span.measureEnd >= selectedMeasure,
              );
        const fallbackOffset = wasPaused
          ? positionRef.current
          : (auditionRef.current ?? selectedSpan?.startSeconds ?? 0);
        const instruments = JSON.stringify(settingsRef.current?.instruments ?? {});
        setPhase('loading');
        await scoreAudio.load(
          timeline.notes.map((note) =>
            playbackInstrument(note.instrument, note.partId, settingsRef.current),
          ),
          language,
        );
        if (run !== generation.current) return;
        if (instruments !== JSON.stringify(settingsRef.current?.instruments ?? {})) {
          publishPosition(fallbackOffset);
          setPhase('paused');
          return;
        }
        if (wasPaused && canResume) {
          await scoreAudio.resume();
          if (run !== generation.current) return;
          setPhase('playing');
          schedule();
          tick();
        } else {
          await beginAt(fallbackOffset);
        }
      } catch (error) {
        if (run !== generation.current) return;
        setSession(null);
        setPhase('idle');
        onError(error);
      }
    })();
    const tracked = playing.finally(() => {
      if (starting.current === tracked) starting.current = null;
    });
    starting.current = tracked;
    return tracked;
  }, [
    beginAt,
    enabled,
    language,
    onError,
    publishPosition,
    render,
    schedule,
    selectedMeasure,
    setPhase,
    tick,
    viewKey,
  ]);

  const pause = useCallback(async () => {
    if (phaseRef.current !== 'playing') return;
    transport.current++;
    const position = Math.max(positionFloorRef.current, scoreAudio.now() - anchorRef.current);
    clearScheduler();
    publishPosition(position);
    resumeReadyRef.current = true;
    setPhase('paused');
    await scoreAudio.suspend().catch(onError);
  }, [clearScheduler, onError, publishPosition, setPhase]);

  const instrumentSettingsKey = JSON.stringify(settings?.instruments ?? {});
  const previousSettingsKey = useRef(instrumentSettingsKey);
  useEffect(() => {
    if (previousSettingsKey.current === instrumentSettingsKey) return;
    previousSettingsKey.current = instrumentSettingsKey;
    auditionRequest.current++;
    if (phaseRef.current === 'playing') void pause();
    scoreAudio.stopAll();
    resumeReadyRef.current = false;
  }, [instrumentSettingsKey, pause]);

  const clearAuditionHighlight = useCallback(() => {
    setState((current) =>
      current.activeGroup ? { ...current, activeGroup: null, activeSounds: [] } : current,
    );
  }, []);

  const cueMeasure = useCallback(
    (page: number, measure: number) => {
      if (!enabled || phaseRef.current === 'loading') return;
      const span = timelineRef.current?.systems.find(
        (candidate) =>
          candidate.page === page &&
          candidate.measureStart <= measure &&
          candidate.measureEnd >= measure,
      );
      if (!span) return;
      auditionRef.current = span.startSeconds;
      auditionGroupRef.current = null;
      playheadGroupRef.current = null;
      clearAuditionHighlight();
      if (phaseRef.current === 'playing') {
        void beginAt(span.startSeconds).catch(onError);
      } else {
        resumeReadyRef.current = false;
        scoreAudio.stopAll();
        publishPosition(span.startSeconds);
      }
    },
    [beginAt, clearAuditionHighlight, enabled, onError, publishPosition],
  );

  const toggle = useCallback(async () => {
    if (!timelineRef.current || !enabled) return;
    if (phaseRef.current === 'playing') {
      await pause();
      return;
    }
    if (phaseRef.current === 'loading') return;
    await play();
  }, [enabled, pause, play]);

  const audition = useCallback(
    async (
      group: PlaybackNoteGroup,
      options?: { simultaneous?: boolean; highlightElementId?: string },
    ) => {
      if (!enabled) return;
      const run = generation.current;
      // Repeated clicks may address the same group while the catalog is loading.
      const request = ++auditionRequest.current;
      const current = () =>
        run === generation.current &&
        request === auditionRequest.current &&
        auditionGroupRef.current === group;
      const members = auditionMembers(timelineRef.current, group, options?.simultaneous ?? false);
      const combined = combinedAuditionGroup(members, group);
      const activeGroup =
        options?.highlightElementId && !options.simultaneous
          ? { ...combined, elementIds: [options.highlightElementId] }
          : combined;
      auditionGroupRef.current = group;
      const sounds = auditionAttacks(timelineRef.current, members, settingsRef.current);
      const activeSounds = sounds.flatMap(({ note }) => (note?.unpitched ? [note.unpitched] : []));
      setState((current) => ({ ...current, activeGroup, activeSounds }));
      const start = group.startSeconds;
      if (start !== null) {
        auditionRef.current = start;
        if (phaseRef.current === 'playing') {
          await beginAt(start).catch(onError);
          return;
        }
        transport.current++;
        resumeReadyRef.current = false;
        scoreAudio.stopAll();
        positionRef.current = start;
      } else if (phaseRef.current === 'paused') {
        resumeReadyRef.current = false;
        scoreAudio.stopAll();
      }
      if (sounds.length) {
        try {
          await scoreAudio.load(
            sounds.map((sound) => sound.instrument),
            language,
            true,
          );
          if (!current()) return;
          await Promise.all([scoreAudio.preload(sounds), scoreAudio.resume()]);
          if (!current()) return;
          const now = scoreAudio.now();
          await Promise.all(
            sounds.map(({ pitch, duration, instrument, note }) =>
              scoreAudio.play([pitch], now, duration, instrument, !!note?.ornamentAnchor, 0, note),
            ),
          );
        } catch (error) {
          if (current()) onError(error);
        }
      }
    },
    [beginAt, enabled, language, onError],
  );

  const auditionAdjacent = useCallback(
    (direction: 'previous' | 'next', options?: { simultaneous?: boolean }) => {
      const timeline = timelineRef.current;
      if (!enabled || !timeline || !timeline.groups.length) return false;
      const simultaneous = options?.simultaneous ?? false;
      const next = adjacentAuditionGroup(
        timeline,
        auditionGroupRef.current,
        direction,
        simultaneous,
      );
      if (next) void audition(next, { simultaneous });
      return true;
    },
    [audition, enabled],
  );

  const seekMeasure = useCallback(
    (direction: 'previous' | 'next') => {
      const timeline = timelineRef.current;
      if (!enabled || !timeline || phaseRef.current !== 'playing') return false;
      const requested =
        seekTargetRef.current ??
        Math.max(positionFloorRef.current, scoreAudio.now() - anchorRef.current);
      const current = measureSpanAt(timeline, requested);
      if (!current) return false;
      const index = timeline.systems.indexOf(current);
      const target = timeline.systems[index + (direction === 'next' ? 1 : -1)];
      if (!target) return true;
      seekTargetRef.current = target.startSeconds;
      const previous = seekRef.current ?? Promise.resolve();
      const run = generation.current;
      let tracked: Promise<void>;
      tracked = previous
        .catch(() => {})
        .then(() => {
          if (run === generation.current) return beginAt(target.startSeconds);
        })
        .catch(onError)
        .finally(() => {
          if (run !== generation.current) return;
          if (seekTargetRef.current === target.startSeconds) seekTargetRef.current = null;
          if (seekRef.current === tracked) seekRef.current = null;
        });
      seekRef.current = tracked;
      return true;
    },
    [beginAt, enabled, onError],
  );

  const stop = useCallback(() => {
    generation.current++;
    transport.current++;
    starting.current = null;
    clearScheduler();
    scoreAudio.stopAll();
    timelineRef.current = null;
    auditionRef.current = null;
    auditionGroupRef.current = null;
    playheadGroupRef.current = null;
    positionRef.current = 0;
    positionFloorRef.current = 0;
    scheduledIndexRef.current = 0;
    seekRef.current = null;
    seekTargetRef.current = null;
    resumeReadyRef.current = false;
    phaseRef.current = 'idle';
    setSession(null);
    setState(EMPTY_STATE);
  }, [clearScheduler]);

  useEffect(() => {
    const invalidate = () => scoreAudio.invalidateCatalog();
    window.addEventListener('focus', invalidate);
    return () => {
      window.removeEventListener('focus', invalidate);
      stop();
    };
  }, [stop]);

  const renderKey = render?.renderKey ?? null;
  useEffect(() => {
    setUnavailableReason(null);
    if (!enabled || !renderKey) {
      stop();
      setState((current) => ({ ...current, available: false, phase: 'unavailable' }));
      return;
    }
    let live = true;
    stop();
    const cached = peekScorePlayback(renderKey);
    if (cached) {
      timelineRef.current = cached;
      setState({
        phase: 'idle',
        available: cached.notes.length > 0,
        timeline: cached,
        position: 0,
        activeGroup: null,
        activeSounds: [],
        playheadGroup: null,
        playhead: false,
      });
      return;
    }
    setState((current) => ({ ...current, phase: 'loading', available: false }));
    loadScorePlayback(api, renderKey)
      .then((timeline) => {
        if (!live) return;
        timelineRef.current = timeline;
        setState({
          phase: 'idle',
          available: timeline.notes.length > 0,
          timeline,
          position: 0,
          activeGroup: null,
          activeSounds: [],
          playheadGroup: null,
          playhead: false,
        });
      })
      .catch((error) => {
        if (!live) return;
        setUnavailableReason(error instanceof Error ? error.message : null);
        if (!(error instanceof ApiError) || error.code !== 'unsupported-source') {
          onError(error);
        }
        setState({
          ...EMPTY_STATE,
          phase: 'unavailable',
        });
      });
    return () => {
      live = false;
    };
  }, [api, enabled, onError, renderKey, stop, viewKey]);

  // The sounding bank can be a substitute. Highlight by the written sound.
  const unpitchedParts = useMemo(() => {
    const ids = new Set<string>();
    for (const note of state.timeline?.notes ?? []) {
      if (note.unpitched) ids.add(note.partId);
    }
    return ids;
  }, [state.timeline]);
  const activeElementIds = useMemo(() => {
    const onset = state.playheadGroup && playheadOnset(state.playheadGroup);
    if (state.phase === 'playing' && state.timeline && onset !== null && unpitchedParts.size) {
      const heads = new Set<string>();
      for (const group of simultaneousGroups(state.timeline, onset)) {
        if (!group.partId || !unpitchedParts.has(group.partId)) continue;
        for (const id of group.elementIds) heads.add(id);
      }
      return heads;
    }
    return new Set(state.activeGroup?.elementIds ?? []);
  }, [state.activeGroup, state.phase, state.timeline, state.playheadGroup, unpitchedParts]);
  const playheadElementIds = useMemo(
    () => new Set(state.playheadGroup?.elementIds ?? []),
    [state.playheadGroup],
  );

  return {
    render,
    unavailableReason,
    ...state,
    toggle,
    cueMeasure,
    audition,
    auditionAdjacent,
    seekMeasure,
    clearAuditionHighlight,
    stop,
    canToggle: state.available && enabled,
    activeElementIds,
    playheadElementIds,
  };
}
