import { useCallback, useEffect, useMemo, useRef, useState } from 'react';

import type {
  GeometryElement,
  UnpitchedSound,
  PlaybackNoteGroup,
  PlaybackColumn,
  RenderReference,
  ScorePlayback,
  ScoreSettings,
} from '../generated/protocol.ts';
import { useI18n } from '../i18n.tsx';
import { scoreAudio as defaultAudio } from '../scoreAudio.ts';
import type { ScoreMemoryStore } from '../scoreMemory.ts';
import type { ScoreSource } from '../utils/api.ts';
import { reportBrowserFailure } from '../utils/diagnostics.ts';
import { staffPlayback } from '../utils/loopStaff.ts';
import { Metronome, nextBeat } from '../utils/metronome.ts';
import {
  includesStaff,
  loopAttacks,
  loopPosition,
  loopWindow,
  type PlaybackLoop,
} from '../utils/playbackLoop.ts';
import { attackTiming, prepareWindow, scheduleWindow } from '../utils/playbackSchedule.ts';
import {
  auditionAttacks,
  scorePerformance,
  scoreMix,
  playbackInstrument,
  soundingDuration,
} from '../utils/playbackSounds.ts';
import {
  adjacentAuditionGroup,
  auditionMembers,
  combinedAuditionGroup,
  groupAt,
  measureSpanAt,
  playbackVisit,
  playheadColumnAt,
  playheadOnset,
  simultaneousGroups,
} from '../utils/playbackTimeline.ts';
import { loadScorePlayback, peekScorePlayback } from '../utils/renderCache.ts';
import {
  defaultTempo,
  readTempo,
  rememberTempo,
  type TempoPreferences,
} from '../utils/tempoMemory.ts';
import { usePlaybackLoop } from './usePlaybackLoop.ts';

export type PlaybackPhase = 'idle' | 'loading' | 'playing' | 'paused' | 'unavailable';

interface PlaybackState {
  phase: PlaybackPhase;
  available: boolean;
  timeline: ScorePlayback | null;
  position: number;
  activeGroup: PlaybackNoteGroup | null;
  activeSounds: UnpitchedSound[];
  playheadGroup: PlaybackNoteGroup | null;
  column: PlaybackColumn | null;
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
  column: null,
  playhead: false,
};

const LOOKAHEAD_SECONDS = 0.18;
const START_LEAD_SECONDS = 0.03;
const START_BUFFER_SECONDS = 1.25;
const PREFETCH_SECONDS = 4;

function soundSettingsKey(settings: ScoreSettings | null) {
  return JSON.stringify(settings?.instruments ?? {});
}

/** Own score playback timing, audio scheduling, audition state and the playhead. */
export function useScorePlayback(
  api: ScoreSource,
  latestRender: RenderReference | null,
  documentId: string | undefined,
  viewKey: string,
  enabled: boolean,
  onError: (error: unknown) => void,
  settings: ScoreSettings | null,
  selectedMeasure?: number,
  scoreAudio = defaultAudio,
  store?: ScoreMemoryStore,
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
  const mixRef = useRef<ReturnType<typeof scoreMix>>(new Map());
  const timelineRef = useRef<ScorePlayback | null>(null);
  const activeBanks = useRef(settings);
  const settingsRef = useRef(settings);
  settingsRef.current = settings;
  const phaseRef = useRef<PlaybackPhase>('idle');
  const positionRef = useRef(0);
  // Audio scheduling starts slightly early; the playhead must never paint before the selected note.
  const positionFloorRef = useRef(0);
  const anchorRef = useRef(0);
  const [preferences, setPreferences] = useState(() => readTempo(documentId, store));
  const { rate, volume, bpm, accents } = preferences;
  const rateRef = useRef(rate);
  const [clicking, setClicking] = useState(false);
  const [pulse, setPulse] = useState(0);
  const beatFrame = useRef<HTMLDivElement>(null);
  const [swing, setSwing] = useState(false);
  const click = useRef<Metronome | null>(null);
  useEffect(() => {
    const saved = readTempo(documentId, store);
    rateRef.current = saved.rate;
    scoreAudio.setVolume(saved.scoreVolume);
    setPreferences(saved);
  }, [documentId, store]);

  function adjustPreferences(patch: Partial<TempoPreferences>) {
    const next = { ...preferences, ...patch };
    setPreferences(next);
    rememberTempo(documentId, next, store);
  }

  const loopRef = useRef<PlaybackLoop | null>(null);
  const attacksRef = useRef<ReturnType<typeof loopAttacks>>([]);
  const queuedUntil = useRef(0);
  const preparedUntil = useRef(0);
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
  const startingOffset = useRef(0);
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
    const group = groupAt(timeline, position);
    const loop = loopRef.current;
    const onset = group && playheadOnset(group);
    let playheadGroup = group ?? playheadGroupRef.current;
    // Don't carry the previous pass through a rest at the start of the loop.
    if (loop && (onset === null || onset < loop.start || onset >= loop.end)) playheadGroup = null;
    playheadGroupRef.current = playheadGroup;
    setState((current) => ({
      ...current,
      position,
      playheadGroup,
      column: playheadColumnAt(timeline, position, loop),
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
      click.current?.free(rateRef.current);
      // The playhead rewinds, but a running click keeps the final meter and tempo.
      const position = natural && click.current ? (timelineRef.current?.durationSeconds ?? 0) : 0;
      playheadGroupRef.current = null;
      positionRef.current = position;
      positionFloorRef.current = 0;
      scheduledIndexRef.current = 0;
      seekRef.current = null;
      seekTargetRef.current = null;
      resumeReadyRef.current = false;
      setSession(null);
      setState((current) => ({
        ...current,
        phase: 'idle',
        position,
        playheadGroup: null,
        column: null,
        playhead: false,
      }));
      phaseRef.current = 'idle';
    },
    [clearScheduler],
  );

  const loopSamples = useCallback(
    (loop: PlaybackLoop, from: number, until: number, banks: ScoreSettings | null) =>
      loopWindow(attacksRef.current, loop, from, until).map(({ event: { note, offset } }) => ({
        note,
        offset,
        pitch: note.pitch,
        instrument: playbackInstrument(note.instrument, note.partId, banks),
      })),
    [],
  );

  const prepareLoop = useCallback(
    (loop: PlaybackLoop, from: number, until: number) => {
      preparedUntil.current = Math.max(from, until);
      return loopSamples(loop, from, until, activeBanks.current);
    },
    [loopSamples],
  );

  const schedule = useCallback(
    (retimeAt?: number) => {
      const timeline = timelineRef.current;
      if (!timeline || phaseRef.current !== 'playing') return;
      const now = scoreAudio.now();
      const position = (now - anchorRef.current) * rateRef.current;
      const loop = loopRef.current;
      if (!loop && position >= timeline.durationSeconds + 0.02) {
        finish();
        return;
      }
      const rate = rateRef.current;
      const horizon = position + LOOKAHEAD_SECONDS * rate;
      // Two decodes per key can evict the beginning of a long lookahead window.
      const prefetch = scoreAudio.usesPianoLayers ? START_BUFFER_SECONDS : PREFETCH_SECONDS;
      const until = position + prefetch * rate;
      let upcoming;
      if (loop) {
        const attacks = attacksRef.current;
        for (const {
          event: { note, offset },
          time,
          end,
        } of loopWindow(attacks, loop, Math.max(position, queuedUntil.current), horizon)) {
          const instrument = playbackInstrument(note.instrument, note.partId, activeBanks.current);
          void scoreAudio
            .play(
              [note.pitch],
              anchorRef.current + time / rate,
              (soundingDuration(note, instrument) - offset) / rate,
              instrument,
              !!offset || !!note.ornamentAnchor,
              offset / rate,
              note,
              anchorRef.current + end / rate,
              scorePerformance(note, instrument, mixRef.current.get(note), rate),
            )
            .catch(onError);
        }
        queuedUntil.current = Math.max(queuedUntil.current, horizon);
        upcoming = { attacks: prepareLoop(loop, Math.max(position, preparedUntil.current), until) };
      } else {
        const batch = scheduleWindow(
          timeline.notes,
          scheduledIndexRef.current,
          position,
          horizon,
          retimeAt === undefined
            ? undefined
            : {
                position: retimeAt,
                strict: !!click.current,
                settings: activeBanks.current,
              },
        );
        for (const note of batch.notes) {
          const instrument = playbackInstrument(note.instrument, note.partId, activeBanks.current);
          const timing = attackTiming(note, instrument, !!click.current);
          void scoreAudio
            .play(
              [note.pitch],
              anchorRef.current + timing.start / rateRef.current,
              timing.duration / rateRef.current,
              instrument,
              !!note.ornamentAnchor,
              0,
              note,
              undefined,
              scorePerformance(note, instrument, mixRef.current.get(note), rate),
            )
            .catch(onError);
        }
        scheduledIndexRef.current = batch.nextIndex;
        upcoming = prepareWindow(timeline, activeBanks.current, preloadIndexRef.current, until);
        preloadIndexRef.current = upcoming.nextIndex;
      }
      if (upcoming.attacks.length) {
        const run = transport.current;
        void scoreAudio.preload(upcoming.attacks).catch((error) => {
          if (transport.current !== run) return;
          finish(false);
          onError(error);
        });
      }
      timerRef.current = window.setTimeout(schedule, 60);
    },
    [finish, onError, prepareLoop],
  );

  const tick = useCallback(() => {
    if (phaseRef.current !== 'playing') return;
    const position = Math.max(
      positionFloorRef.current,
      (scoreAudio.now() - anchorRef.current) * rateRef.current,
    );
    publishPosition(loopPosition(position, loopRef.current));
    frameRef.current = window.requestAnimationFrame(tick);
  }, [publishPosition]);

  const beginAt = useCallback(
    async (offset: number) => {
      const timeline = timelineRef.current;
      if (!timeline || !enabled) return;
      const run = generation.current;
      activeBanks.current = settingsRef.current;
      const request = ++transport.current;
      clearScheduler();
      scoreAudio.stopAll();
      const loop = loopRef.current;
      if (loop && (offset < loop.start || offset >= loop.end)) offset = loop.start;
      const safeOffset = Math.min(
        Math.max(0, Number.isFinite(offset) ? offset : 0),
        timeline.durationSeconds,
      );
      const until = safeOffset + START_BUFFER_SECONDS * rateRef.current;
      const initial = prepareWindow(
        timeline,
        settingsRef.current,
        0,
        loop ? safeOffset : until,
        safeOffset,
      );
      let held = initial.attacks;
      if (loop) {
        // A fresh seek restores held samples. Subsequent passes use the loop's own held attacks.
        held = initial.attacks.filter((a) => a.offset && safeOffset > loop.start);
        initial.attacks = [...held, ...prepareLoop(loop, safeOffset, until)];
        queuedUntil.current = safeOffset;
      }
      try {
        const start = performance.now();
        const [, stats] = await Promise.all([
          scoreAudio.resume(),
          scoreAudio.preload(initial.attacks),
        ]);
        const durationMs = Math.round(performance.now() - start);
        if (durationMs >= 1000 && request === transport.current)
          reportBrowserFailure('playback-slow', undefined, { ...stats, durationMs });
      } catch (error) {
        if (request !== transport.current) return;
        finish(false);
        throw error;
      }
      if (request !== transport.current || run !== generation.current) return;
      scoreAudio.prepareReverb(settingsRef.current?.reverb);
      mixRef.current = scoreMix(timeline.notes, activeBanks.current);
      preloadIndexRef.current = initial.nextIndex;
      anchorRef.current = scoreAudio.now() + START_LEAD_SECONDS - safeOffset / rateRef.current;
      if (timeline.beats?.length)
        click.current?.follow(timeline.beats, anchorRef.current, rateRef.current, safeOffset, loop);
      positionFloorRef.current = safeOffset;
      scheduledIndexRef.current = initial.firstOnset;
      resumeReadyRef.current = false;
      publishPosition(safeOffset);
      for (const { note, pitch, instrument, offset } of held) {
        if (!offset) break;
        const timing = attackTiming(note, instrument, !!loop || !!click.current, offset);
        void scoreAudio
          .play(
            [pitch],
            anchorRef.current + timing.start / rateRef.current,
            timing.duration / rateRef.current,
            instrument,
            !!timing.offset || !!note.ornamentAnchor,
            timing.offset / rateRef.current,
            note,
            loop ? anchorRef.current + loop.end / rateRef.current : undefined,
            scorePerformance(note, instrument, mixRef.current.get(note), rateRef.current),
          )
          .catch(onError);
      }
      setPhase('playing');
      schedule();
      tick();
    },
    [
      clearScheduler,
      enabled,
      finish,
      onError,
      prepareLoop,
      publishPosition,
      schedule,
      setPhase,
      tick,
    ],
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
        const selectedSpan =
          selectedMeasure === undefined
            ? undefined
            : timeline.systems.find(
                (span) =>
                  span.measureStart <= selectedMeasure && span.measureEnd >= selectedMeasure,
              );
        const fallbackOffset = wasPaused
          ? positionRef.current
          : (auditionRef.current ?? loopRef.current?.start ?? selectedSpan?.startSeconds ?? 0);
        startingOffset.current = fallbackOffset;
        setPhase('loading');
        await scoreAudio.load(
          timeline.notes.map((note) =>
            playbackInstrument(note.instrument, note.partId, settingsRef.current),
          ),
          language,
        );
        if (run !== generation.current) return;
        if (wasPaused && resumeReadyRef.current) {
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
    const position = Math.max(
      positionFloorRef.current,
      (scoreAudio.now() - anchorRef.current) * rateRef.current,
    );
    clearScheduler();
    publishPosition(loopPosition(position, loopRef.current));
    resumeReadyRef.current = !click.current;
    setPhase('paused');
    if (click.current) {
      scoreAudio.stopAll();
      click.current.free(rateRef.current);
    } else await scoreAudio.suspend().catch(onError);
  }, [clearScheduler, onError, publishPosition, setPhase]);

  // A host losing its audio session cannot rely on the old clock or queued
  // voices surviving. Keep the timeline and loop, but rebuild on explicit play.
  const interrupt = useCallback(() => {
    generation.current++;
    transport.current++;
    starting.current = null;
    seekRef.current = null;
    seekTargetRef.current = null;
    click.current?.stop();
    click.current = null;
    setClicking(false);
    if (phaseRef.current === 'playing') {
      // pause publishes the loop-aware position synchronously before suspending.
      void pause();
    } else {
      if (phaseRef.current === 'loading') {
        publishPosition(startingOffset.current);
        setPhase('paused');
      }
      void scoreAudio.suspend().catch(onError);
    }
    resumeReadyRef.current = false;
    scoreAudio.stopAll();
  }, [onError, pause, publishPosition, scoreAudio, setPhase]);

  const reverb = settings?.reverb;
  useEffect(() => {
    if (phaseRef.current === 'playing' || resumeReadyRef.current) scoreAudio.prepareReverb(reverb);
  }, [reverb]);

  // Keep the current voices and transport running while the next bank warms up.
  // Already scheduled attacks finish on the original bank, including during loops.
  const settingsKey = soundSettingsKey(settings);
  useEffect(() => {
    const timeline = timelineRef.current;
    const next = settingsRef.current;
    if (!timeline || soundSettingsKey(activeBanks.current) === settingsKey) return;
    if (phaseRef.current !== 'playing') {
      if (resumeReadyRef.current) {
        scoreAudio.stopAll();
        resumeReadyRef.current = false;
      }
      return;
    }
    let cancelled = false;
    const run = transport.current;
    const stale = () => cancelled || run !== transport.current || timelineRef.current !== timeline;
    const update = async () => {
      await scoreAudio.load(
        timeline.notes.map((note) => playbackInstrument(note.instrument, note.partId, next)),
        language,
      );
      if (stale()) return;
      const loop = loopRef.current;
      const now = (scoreAudio.now() - anchorRef.current) * rateRef.current;
      const until = now + START_BUFFER_SECONDS * rateRef.current;
      const attacks = loop
        ? loopSamples(loop, Math.max(now, queuedUntil.current), until, next)
        : prepareWindow(timeline, next, scheduledIndexRef.current, until).attacks;
      await scoreAudio.preload(attacks);
      if (stale()) return;
      activeBanks.current = next;
      mixRef.current = scoreMix(timeline.notes, next);
      preloadIndexRef.current = scheduledIndexRef.current;
      preparedUntil.current = queuedUntil.current;
    };
    void update().catch((error) => {
      if (!stale()) onError(error);
    });
    return () => {
      cancelled = true;
    };
  }, [settingsKey, state.phase, language, onError, loopSamples]);

  const clearAuditionHighlight = useCallback(() => {
    setState((current) =>
      current.activeGroup ? { ...current, activeGroup: null, activeSounds: [] } : current,
    );
  }, []);

  const elementGroup = useCallback((id: string) => {
    const timeline = timelineRef.current;
    if (!timeline) return;
    const groups = timeline.groups.filter((g) => g.elementIds.includes(id));
    return playbackVisit(timeline, groups, positionRef.current);
  }, []);

  const cueMeasure = useCallback(
    (page: number, measure: number) => {
      if (!enabled || phaseRef.current === 'loading') return;
      const timeline = timelineRef.current;
      if (!timeline) return;
      const span = playbackVisit(
        timeline,
        timeline.systems.filter(
          (candidate) =>
            candidate.page === page &&
            candidate.measureStart <= measure &&
            candidate.measureEnd >= measure,
        ),
        positionRef.current,
      );
      if (!span) return;
      positionRef.current = span.startSeconds;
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
      const staff = loopRef.current?.staffRange;
      if (staff != null && !includesStaff(staff, group.staffIndex)) return;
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
        setState((current) => ({ ...current, position: start }));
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

  const activateNote = useCallback(
    (element: GeometryElement, simultaneous: boolean) => {
      const target = element.region.target;
      if (!target || target.kind !== 'element') return;
      const group = elementGroup(target.elementId);
      if (group)
        void audition(group, {
          simultaneous,
          highlightElementId: target.elementId,
        });
    },
    [elementGroup, audition],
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
        Math.max(
          positionFloorRef.current,
          (scoreAudio.now() - anchorRef.current) * rateRef.current,
        );
      const loop = loopRef.current;
      const current = measureSpanAt(timeline, loopPosition(requested, loop));
      if (!current) return false;
      const index = timeline.systems.indexOf(current);
      let target = timeline.systems[index + (direction === 'next' ? 1 : -1)];
      if (loop && (!target || target.startSeconds < loop.start || target.startSeconds >= loop.end))
        target = direction === 'next' ? loop.first : loop.last;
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
    click.current?.stop();
    click.current = null;
    setClicking(false);
    loopRef.current = null;
    attacksRef.current = [];
    timelineRef.current = null;
    mixRef.current.clear();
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
        column: null,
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
          column: null,
          playhead: false,
        });
      })
      .catch((error) => {
        if (!live) return;
        setUnavailableReason(error instanceof Error ? error.message : null);
        if (!(error instanceof Error && 'code' in error) || error.code !== 'unsupported-source') {
          reportBrowserFailure('playback-load', error);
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
      for (const group of simultaneousGroups(timelineRef.current ?? state.timeline, onset)) {
        if (!group.partId || !unpitchedParts.has(group.partId)) continue;
        for (const id of group.elementIds) heads.add(id);
      }
      return heads;
    }
    return new Set(state.activeGroup?.elementIds ?? []);
  }, [state.activeGroup, state.phase, state.timeline, state.playheadGroup, unpitchedParts]);
  // Previously published scores have no engraved column track.
  const legacyGroup = state.timeline?.columns?.length ? null : state.playheadGroup;
  const playheadElementIds = useMemo(
    () => new Set(state.column ? [state.column.elementId] : (legacyGroup?.elementIds ?? [])),
    [state.column, legacyGroup],
  );

  const beats = state.timeline?.beats;
  const beat = beats?.[Math.max(0, nextBeat(beats, state.position) - 1)];

  useEffect(() => {
    if (beat && (state.phase === 'idle' || state.phase === 'paused')) click.current?.cue(beat);
  }, [beat, state.phase]);

  function changeBpm(value: number | null) {
    if (!beat || !beats) return;
    const fixed = value === null ? null : { ...beat, bpm: value };
    adjustPreferences({ bpm: value });
    const running = click.current;
    if (!running) return;
    running.setTempo(fixed ?? beat, fixed ? null : rateRef.current);
    if (!fixed && phaseRef.current === 'playing') {
      running.follow(
        beats,
        anchorRef.current,
        rateRef.current,
        positionFloorRef.current,
        loopRef.current,
      );
    }
  }

  function toggleClick() {
    if (click.current) {
      click.current.stop();
      click.current = null;
      setClicking(false);
      return;
    }
    if (!beat || !beats || !enabled) return;
    if (resumeReadyRef.current) {
      scoreAudio.stopAll();
      resumeReadyRef.current = false;
    }
    try {
      const context = scoreAudio.audioClock();
      const metronome = new Metronome(
        context,
        bpm === null ? beat : { ...beat, bpm },
        bpm === null ? rateRef.current : null,
        volume,
        accents,
      );
      metronome.onPulse = (index, accented, intervalMs) => {
        setPulse(index);
        setSwing((previous) => !previous);
        // Use the scheduled click even at zero volume, with no independent visual timer.
        const frame = beatFrame.current;
        if (!frame) return;
        const touch =
          matchMedia('(pointer: coarse), (hover: none)').matches &&
          !matchMedia('(prefers-reduced-motion: reduce)').matches;
        if (touch) {
          const opacity = accented ? 1 : 0.76;
          frame.animate([{ opacity }, { opacity, offset: 0.2 }, { opacity: 0 }], {
            duration: Math.min(260, intervalMs * 0.8),
          });
        } else {
          frame.animate([{ opacity: accented ? 0.95 : 0.56 }, { opacity: 0 }], {
            duration: 190,
            easing: 'ease-out',
          });
        }
      };
      click.current = metronome;
      if (phaseRef.current === 'playing') {
        metronome.follow(
          beats,
          anchorRef.current,
          rateRef.current,
          positionFloorRef.current,
          loopRef.current,
        );
      } else metronome.free(rateRef.current);
      setClicking(true);
      void context.resume().catch((error) => {
        if (click.current !== metronome) return;
        metronome.stop();
        click.current = null;
        setClicking(false);
        onError(error);
      });
    } catch (error) {
      click.current?.stop();
      click.current = null;
      setClicking(false);
      onError(error);
    }
  }

  function changeRate(value: number) {
    const next = Math.min(2, Math.max(0.25, value));
    const previous = rateRef.current;
    if (!Number.isFinite(next) || previous === next) return;
    const timeline = timelineRef.current;
    rateRef.current = next;
    adjustPreferences({ rate: next });
    if (phaseRef.current !== 'playing' || !timeline) {
      if (resumeReadyRef.current) {
        scoreAudio.stopAll();
        resumeReadyRef.current = false;
      }
      click.current?.free(next);
      return;
    }
    const now = scoreAudio.now();
    const position = (now - anchorRef.current) * previous;
    anchorRef.current = now - position / next;
    scoreAudio.retime(now, previous / next);
    if (loopRef.current) {
      queuedUntil.current = Math.max(positionFloorRef.current, position + 1e-8);
    }
    if (beats?.length)
      click.current?.follow(
        beats,
        anchorRef.current,
        next,
        positionFloorRef.current,
        loopRef.current,
      );
    window.clearTimeout(timerRef.current ?? undefined);
    schedule(position);
  }

  const hasMeasures = useMemo(
    () => state.timeline?.systems.some((span) => span.endSeconds > span.startSeconds),
    [state.timeline],
  );
  const loop = usePlaybackLoop(
    enabled && state.timeline?.renderKey === renderKey && state.available ? state.timeline : null,
    viewKey,
    !!hasMeasures && enabled && state.available && state.phase !== 'loading',
    (range) => {
      const playing = phaseRef.current === 'playing';
      const position = playing
        ? loopPosition(
            Math.max(
              positionFloorRef.current,
              (scoreAudio.now() - anchorRef.current) * rateRef.current,
            ),
            loopRef.current,
          )
        : positionRef.current;
      const offset = range?.start ?? position;
      loopRef.current = range;
      // Transport, seek, preload and audition all use the same scoped timeline.
      timelineRef.current =
        state.timeline && range?.staffRange != null
          ? staffPlayback(state.timeline, range.staffRange)
          : state.timeline;
      attacksRef.current =
        range && timelineRef.current ? loopAttacks(timelineRef.current.notes, range) : [];
      auditionRequest.current++;
      auditionRef.current = offset;
      auditionGroupRef.current = null;
      playheadGroupRef.current = null;
      clearAuditionHighlight();
      resumeReadyRef.current = false;
      if (playing) void beginAt(offset).catch(onError);
      else {
        scoreAudio.stopAll();
        publishPosition(offset);
      }
    },
    store,
  );
  return {
    preferences,
    loop,
    repeatPasses:
      state.timeline && state.phase === 'playing'
        ? measureSpanAt(state.timeline, state.position)?.repeatPasses
        : undefined,
    tempo: {
      rate,
      beat,
      bpm: bpm ?? Math.round((beat?.bpm ?? 0) * rate),
      linked: bpm === null,
      changeBpm,
      pulse,
      visual: preferences.visual,
      toggleVisual: () => adjustPreferences({ visual: !preferences.visual }),
      scoreVolume: preferences.scoreVolume,
      scoreVolumeBeforeMute: preferences.scoreVolumeBeforeMute ?? defaultTempo.scoreVolume,
      changeScoreVolume: (value: number) => {
        if (value === preferences.scoreVolume) return;
        adjustPreferences({
          scoreVolume: value,
          scoreVolumeBeforeMute: value === 0 ? preferences.scoreVolume : undefined,
        });
        scoreAudio.setVolume(value);
      },
      volume,
      volumeBeforeMute: preferences.volumeBeforeMute ?? defaultTempo.volume,
      clicking,
      swing,
      toggleClick,
      accents,
      toggleAccent: (index: number) => {
        const next = accents.includes(index)
          ? accents.filter((n) => n !== index)
          : [...accents, index];
        adjustPreferences({ accents: next });
        click.current?.setAccents(next);
      },
      changeRate,
      changeVolume: (value: number) => {
        if (value === volume) return;
        adjustPreferences({ volume: value, volumeBeforeMute: value === 0 ? volume : undefined });
        click.current?.volume(value);
      },
    },
    beatFrame,
    render,
    unavailableReason,
    ...state,
    toggle: async () => {
      if (loop.anchor) {
        loop.commit(loop.anchor, loop.anchor);
        if (phaseRef.current === 'playing') return;
      }
      await toggle();
    },
    activateNote,
    cueMeasure,
    auditionAdjacent,
    seekMeasure,
    clearAuditionHighlight,
    interrupt,
    stop,
    canToggle: state.available && enabled,
    activeElementIds,
    playheadElementIds,
    playheadColumn: state.column,
  };
}
