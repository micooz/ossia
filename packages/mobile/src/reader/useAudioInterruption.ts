import type { useScorePlayback } from '@ossia/viewer/hooks/useScorePlayback.ts';
import type { ScoreAudio } from '@ossia/viewer/scoreAudio.ts';
import { useEffect } from 'react';

/** Rebuild playback on the next user gesture after losing the audio session. */
export function useAudioInterruption(
  audio: ScoreAudio,
  playback: ReturnType<typeof useScorePlayback>,
) {
  const {
    interrupt,
    phase,
    available,
    tempo: { clicking },
  } = playback;
  useEffect(() => {
    const onVisibility = () => {
      if (document.hidden) interrupt();
    };
    document.addEventListener('visibilitychange', onVisibility);
    window.addEventListener('pagehide', interrupt);
    return () => {
      document.removeEventListener('visibilitychange', onVisibility);
      window.removeEventListener('pagehide', interrupt);
    };
  }, [interrupt]);

  useEffect(() => {
    // Don't construct the audio context just to read a score. The transport
    // creates it on a user gesture before loading the first sample bank.
    if (!clicking && !(available && (phase === 'playing' || phase === 'loading'))) return;
    const clock = audio.audioClock();
    // While play or the metronome is starting, WebKit can still report the
    // previous interruption until the user-triggered resume() resolves.
    let started = phase === 'playing';
    const check = () => {
      if (clock.state === 'running') started = true;
      if (document.hidden || (started && clock.state !== 'running')) interrupt();
    };
    clock.addEventListener('statechange', check);
    check();
    return () => clock.removeEventListener('statechange', check);
  }, [audio, available, clicking, interrupt, phase]);
}
