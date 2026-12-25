import type { useScorePlayback } from '../hooks/useScorePlayback.ts';
import { useI18n } from '../i18n.tsx';

/** Follow repeat passes, the metronome pulse and unpitched auditions. */
export function PlaybackIndicators({
  playback,
  hideSounds,
}: {
  playback: ReturnType<typeof useScorePlayback>;
  hideSounds?: boolean;
}) {
  const { t, language } = useI18n();
  return (
    <>
      {playback.repeatPasses?.length ? (
        <span role="status" className="score-repeat-passes">
          {t('repeatPasses', {
            passes: playback.repeatPasses.map(({ pass, count }) => pass + '/' + count).join(' › '),
          })}
        </span>
      ) : null}
      {playback.tempo.visual && playback.tempo.clicking && (
        <div ref={playback.beatFrame} className="score-beat-frame" aria-hidden="true" />
      )}
      {playback.activeSounds.length > 0 && playback.phase !== 'playing' && !hideSounds && (
        <output className="score-sound-label">
          {playback.activeSounds
            .map((sound) => (language === 'zh-CN' ? (sound.nameZh ?? sound.name) : sound.name))
            .join(' · ')}
        </output>
      )}
    </>
  );
}
