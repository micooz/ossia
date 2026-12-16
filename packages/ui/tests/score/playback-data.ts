import type { PlaybackSystemSpan, ScorePlayback } from '../../src/generated/protocol.ts';
import { hash } from './score-runtime-data.ts';

export function system(page: number, startSeconds: number, endSeconds: number): PlaybackSystemSpan {
  return {
    page,
    systemIndex: 0,
    measureStart: page,
    measureEnd: page,
    startSeconds,
    endSeconds,
    x0: page === 1 ? 10 : 20,
    x1: page === 1 ? 80 : 90,
    y0: 18,
    y1: 32,
  };
}

export function measureSpan(
  measure: number,
  startSeconds: number,
  endSeconds: number,
  x0: number,
  x1: number,
): PlaybackSystemSpan {
  return {
    page: 1,
    systemIndex: 0,
    measureStart: measure,
    measureEnd: measure,
    startSeconds,
    endSeconds,
    x0,
    x1,
    y0: 18,
    y1: 32,
  };
}

export function playback(systems: PlaybackSystemSpan[]): ScorePlayback {
  return {
    renderKey: hash,
    sourceHash: hash,
    durationSeconds: 2,
    parts: [{ id: 'part', name: 'Piano', instrument: 'piano' }],
    notes: [
      {
        partId: 'part',
        instrument: 'piano' as const,
        pitch: 60,
        startSeconds: 0,
        durationSeconds: 0.8,
      },
      {
        partId: 'part',
        instrument: 'piano' as const,
        pitch: 67,
        startSeconds: 1,
        durationSeconds: 0.8,
      },
    ],
    groups: [
      {
        partId: 'part',
        elementIds: ['first'],
        pitches: [60],
        staffIndex: 0,
        voice: 'Music',
        startSeconds: 0,
        durationSeconds: 0.8,
      },
      {
        partId: 'part',
        elementIds: ['second'],
        pitches: [67],
        staffIndex: 0,
        voice: 'Music',
        startSeconds: 1,
        durationSeconds: 0.8,
      },
    ],
    systems,
  };
}
