import {
  LoaderCircle,
  Eraser,
  Hand,
  Maximize2,
  Minimize2,
  Pause,
  Play,
  Pencil,
  Repeat,
  RotateCcw,
  SquareDashedMousePointer,
} from 'lucide-react';
import { useEffect, useLayoutEffect, useRef, useState, type RefObject } from 'react';

import type { DrawingColor } from '../generated/protocol.ts';
import type { DrawingMode } from '../hooks/useDrawingInput.ts';
import type { PlaybackPhase, useScorePlayback } from '../hooks/useScorePlayback.ts';
import { useTouchOnlyInput } from '../hooks/useTouchOnlyInput.ts';
import { useI18n } from '../i18n.tsx';
import type { MessageKey } from '../i18n.tsx';
import { resolveAnnotationModifier } from '../utils/annotationInput.ts';
import { DRAWING_COLORS, DRAWING_PALETTE, ERASER_SIZES, PEN_SIZES } from '../utils/drawing.ts';
import { TempoControls } from './TempoControls.tsx';
import { TooltipHint } from './ui/tooltip.tsx';

const COLOR_LABELS: Record<DrawingColor, MessageKey> = {
  black: 'drawingColorBlack',
  blue: 'drawingColorBlue',
  green: 'drawingColorGreen',
  yellow: 'drawingColorYellow',
  red: 'drawingColorRed',
};

export function ScoreFeatureToolbar({
  editing,
  readOnly = false,
  annotationEnabled,
  annotationAvailable,
  onToggleAnnotation,
  loop,
  onToggleLoop,
  tempo,
  playbackPhase,
  playbackAvailable,
  playbackUnavailableReason,
  onTogglePlayback,
  onRestoreVersion,
  fullscreen,
  onToggleFullscreen,
  fullscreenButtonRef,
  floating,
  drawingMode,
  sizingMode,
  onDrawingMode,
  drawingAvailable,
  showStylusOnly,
  stylusOnly,
  onStylusOnly,
  penSize,
  eraserSize,
  onPenSize,
  onEraserSize,
  penColor,
  onPenColor,
}: {
  editing: boolean;
  readOnly?: boolean;
  annotationEnabled?: boolean;
  annotationAvailable?: boolean;
  onToggleAnnotation?: () => void;
  loop: ReturnType<typeof useScorePlayback>['loop'];
  onToggleLoop: () => void;
  tempo: ReturnType<typeof useScorePlayback>['tempo'];
  playbackPhase: PlaybackPhase;
  playbackAvailable: boolean;
  playbackUnavailableReason: string | null;
  onTogglePlayback: () => void;
  onRestoreVersion?: () => void;
  fullscreen: boolean;
  onToggleFullscreen: () => void;
  fullscreenButtonRef: RefObject<HTMLButtonElement | null>;
  floating: boolean;
  drawingMode?: DrawingMode;
  sizingMode?: DrawingMode;
  onDrawingMode?: (mode: DrawingMode) => void;
  drawingAvailable?: boolean;
  showStylusOnly?: boolean;
  stylusOnly?: boolean;
  onStylusOnly?: (enabled: boolean) => void;
  penSize?: number;
  eraserSize?: number;
  onPenSize?: (size: number) => void;
  onEraserSize?: (size: number) => void;
  penColor?: DrawingColor;
  onPenColor?: (color: DrawingColor) => void;
}) {
  const { t } = useI18n();
  const [tempoOpen, setTempoOpen] = useState(false);
  const modifier = resolveAnnotationModifier();
  const label = annotationEnabled ? t('annotationClose') : t('annotationOpen');
  const tooltip = annotationEnabled
    ? t('annotationCloseTooltip', { modifier })
    : t('annotationOpenTooltip', { modifier });
  const playing = playbackPhase === 'playing';
  const loading = playbackPhase === 'loading';
  const lockedTooltip = editing ? t('scoreEditingToolsUnavailable') : undefined;
  const playbackReason = playbackUnavailableReason?.includes('unsupported Scheme reader syntax')
    ? t('playbackUnsupportedScheme')
    : playbackUnavailableReason?.includes('playback does not support LilyPond \\book')
      ? t('playbackUnsupportedBook')
      : null;
  const playbackLabel = loading
    ? t('playbackLoading')
    : playing
      ? t('playbackPause')
      : t('playbackPlay');
  const playbackTooltip =
    lockedTooltip ??
    (loading
      ? t('playbackLoading')
      : !playbackAvailable
        ? (playbackReason ?? t('playbackUnavailable'))
        : playing
          ? t('playbackPauseTooltip')
          : t('playbackPlayTooltip'));
  const range = loop.range;
  const loopLabel = t('loopPlayback');
  const staff = range?.staffRange;
  const scope = staff
    ? (loop.staffName ??
      t('loopStaff', {
        number: staff.top === staff.bottom ? staff.top + 1 : `${staff.top + 1}–${staff.bottom + 1}`,
      }))
    : null;
  const loopStatus = range
    ? (scope ? loopLabel + ' · ' + scope : loopLabel) +
      ' · ' +
      t(range.first === range.last ? 'measure' : 'loopMeasures', {
        start: range.first.measureStart,
        end: range.last.measureEnd,
      })
    : loopLabel;
  const touchOnly = useTouchOnlyInput();
  const [toolHint, setToolHint] = useState<{ text: string }>();
  useEffect(() => {
    if (!toolHint) return;
    const timeout = window.setTimeout(() => setToolHint(undefined), 3000);
    return () => window.clearTimeout(timeout);
  }, [toolHint]);
  const loopHint =
    loop.staves.size > 1 && !loop.anchor
      ? t('loopStaffHint')
      : touchOnly
        ? t(loop.anchor ? 'loopTouchEndHint' : 'loopTouchHint')
        : t(loop.anchor ? 'loopEndHint' : 'loopHint');
  const choosing = loop.active && (!range || !!loop.anchor);
  const [hintVisible, setHintVisible] = useState(false);
  useEffect(() => {
    if (!choosing) return;
    setHintVisible(true);
    const timeout = window.setTimeout(() => setHintVisible(false), 3000);
    return () => window.clearTimeout(timeout);
  }, [choosing, loop.anchor]);
  const activeTool = useRef<HTMLButtonElement>(null);
  const drawingPanel = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const button = activeTool.current;
    const panel = drawingPanel.current;
    const toolbar = panel?.parentElement;
    if (!button || !panel || !toolbar) return;

    // Keep the panel under its tool, shifting it only at the viewport edges.
    const position = () => {
      const anchor = button.getBoundingClientRect();
      const center = anchor.left + anchor.width / 2;
      const margin = panel.getBoundingClientRect().width / 2 + 8;
      const x = Math.max(margin, Math.min(center, document.documentElement.clientWidth - margin));
      panel.style.left = `${x - toolbar.getBoundingClientRect().left}px`;
    };
    position();
    const observer = new ResizeObserver(position);
    observer.observe(toolbar);
    observer.observe(panel);
    window.addEventListener('resize', position);
    return () => {
      observer.disconnect();
      window.removeEventListener('resize', position);
    };
  }, [sizingMode, tempoOpen, drawingAvailable, floating]);

  const panelOpen = tempoOpen
    ? !editing && playbackAvailable
    : (!!sizingMode && drawingAvailable) || (choosing && hintVisible);
  const playbackDisabled = editing || !playbackAvailable || loading;
  return (
    <div
      className={`score-feature-toolbar${floating ? ' is-floating' : ''}`}
      aria-label={t('scoreTools')}
    >
      <TooltipHint
        label={!playing && !playbackDisabled && range ? t('loopPlayTooltip') : playbackTooltip}
        side="bottom"
        suppressed={panelOpen}
      >
        <button
          type="button"
          className="score-feature-toggle score-playback-toggle"
          aria-label={playbackDisabled ? playbackTooltip : playbackLabel}
          aria-pressed={playing}
          aria-disabled={playbackDisabled}
          onClick={() => {
            if (!playbackDisabled) onTogglePlayback();
          }}
        >
          {loading ? (
            <LoaderCircle className="score-playback-spinner" aria-hidden="true" size={17} />
          ) : playing ? (
            <Pause aria-hidden="true" size={17} fill="currentColor" strokeWidth={1.8} />
          ) : (
            <Play aria-hidden="true" size={17} fill="currentColor" strokeWidth={1.8} />
          )}
        </button>
      </TooltipHint>
      <TooltipHint
        label={
          loop.enabled
            ? loopStatus + ' (L)'
            : playbackDisabled
              ? playbackTooltip
              : t('measureRangeUnavailable')
        }
        side="bottom"
        suppressed={panelOpen}
      >
        <button
          type="button"
          className="score-feature-toggle score-loop-toggle"
          aria-label={loopLabel}
          aria-keyshortcuts="L"
          aria-pressed={loop.active}
          aria-disabled={!loop.enabled}
          onClick={onToggleLoop}
        >
          <Repeat size={17} aria-hidden="true" />
        </button>
      </TooltipHint>
      <span role="status" className="score-loop-status">
        {loop.active ? (loop.anchor || !range ? loopHint : loopStatus) : ''}
      </span>
      {toolHint && !tempoOpen && (
        <span className="score-loop-hint" role="status" key={toolHint.text}>
          {toolHint.text}
        </span>
      )}
      {!toolHint && choosing && hintVisible && !tempoOpen && (
        <span key={loop.anchor ? 'end' : 'start'} className="score-loop-hint" aria-hidden="true">
          {loopHint}
        </span>
      )}
      <TempoControls
        tempo={tempo}
        disabled={editing || !playbackAvailable}
        suppressTooltip={panelOpen}
        open={tempoOpen}
        onOpenChange={setTempoOpen}
      />
      {(annotationAvailable || editing || readOnly) && (
        <TooltipHint
          label={readOnly ? t('viewerAgent') : (lockedTooltip ?? tooltip)}
          side="bottom"
          suppressed={panelOpen}
        >
          <button
            type="button"
            className="score-feature-toggle score-annotation-toggle"
            aria-label={label}
            aria-pressed={annotationEnabled}
            aria-disabled={editing || readOnly}
            onClick={() => {
              if (readOnly) {
                if (touchOnly) setToolHint({ text: t('viewerAgent') });
              } else if (!editing) onToggleAnnotation?.();
            }}
          >
            <SquareDashedMousePointer aria-hidden="true" size={17} strokeWidth={2.1} />
          </button>
        </TooltipHint>
      )}
      {(drawingAvailable || editing || readOnly) &&
        (['pen', 'eraser'] as const).map((mode) => {
          const Icon = mode === 'pen' ? Pencil : Eraser;
          const label = mode === 'pen' ? t('drawingPen') : t('drawingEraser');
          return (
            <TooltipHint
              key={mode}
              label={
                readOnly
                  ? label + ' · ' + t('viewerInstall')
                  : (lockedTooltip ??
                    (sizingMode ? undefined : `${label} (${mode === 'pen' ? 'D' : 'R'})`))
              }
              side="bottom"
              suppressed={panelOpen}
            >
              <button
                ref={sizingMode === mode ? activeTool : undefined}
                type="button"
                className="score-feature-toggle"
                aria-label={label}
                aria-pressed={sizingMode === mode}
                aria-disabled={editing || readOnly}
                onClick={() => {
                  if (readOnly) {
                    if (touchOnly) setToolHint({ text: label + ' · ' + t('viewerInstall') });
                  } else if (!editing) onDrawingMode?.(drawingMode === mode ? null : mode);
                }}
              >
                <Icon aria-hidden="true" size={17} />
              </button>
            </TooltipHint>
          );
        })}
      <TooltipHint
        label={fullscreen ? t('exitFullscreen') : t('fullscreenAction')}
        side="bottom"
        suppressed={panelOpen}
      >
        <button
          ref={fullscreenButtonRef}
          type="button"
          className="score-feature-toggle score-fullscreen-toggle"
          aria-label={fullscreen ? t('exitFullscreen') : t('fullscreenAction')}
          aria-pressed={fullscreen}
          onClick={onToggleFullscreen}
        >
          {fullscreen ? (
            <Minimize2 aria-hidden="true" size={17} strokeWidth={2.1} />
          ) : (
            <Maximize2 aria-hidden="true" size={17} strokeWidth={2.1} />
          )}
        </button>
      </TooltipHint>
      {onRestoreVersion && (
        <TooltipHint label={t('restoreVersion')} side="bottom" suppressed={panelOpen}>
          <button
            type="button"
            className="score-feature-toggle score-restore-toggle"
            aria-label={t('restoreVersion')}
            onClick={onRestoreVersion}
          >
            <RotateCcw aria-hidden="true" size={17} strokeWidth={2.1} />
          </button>
        </TooltipHint>
      )}
      {!tempoOpen && sizingMode && drawingAvailable && (
        <div ref={drawingPanel} className="score-drawing-options">
          <div className="score-drawing-tools">
            <div
              className="score-drawing-sizes"
              role="group"
              aria-label={sizingMode === 'pen' ? t('drawingPenSize') : t('drawingEraserSize')}
            >
              {(sizingMode === 'pen' ? PEN_SIZES : ERASER_SIZES).map((size, index) => (
                <button
                  key={size}
                  type="button"
                  className="score-drawing-size"
                  aria-label={`${sizingMode === 'pen' ? t('drawingPenSize') : t('drawingEraserSize')} ${index + 1}`}
                  aria-pressed={(sizingMode === 'pen' ? penSize : eraserSize) === size}
                  onClick={() => (sizingMode === 'pen' ? onPenSize?.(size) : onEraserSize?.(size))}
                >
                  <span style={{ width: 4 + index * 4, height: 4 + index * 4 }} />
                </button>
              ))}
            </div>
            {sizingMode === 'pen' && showStylusOnly && (
              <TooltipHint label={t('drawingStylusOnly')} side="bottom">
                <button
                  type="button"
                  className="score-stylus-only"
                  aria-label={t('drawingStylusOnly')}
                  aria-pressed={stylusOnly}
                  onClick={() => onStylusOnly?.(!stylusOnly)}
                >
                  <Hand aria-hidden="true" size={18}>
                    {stylusOnly && <path d="M2 2l20 20" />}
                  </Hand>
                </button>
              </TooltipHint>
            )}
          </div>
          {sizingMode === 'pen' && (
            <div className="score-drawing-colors" role="group" aria-label={t('drawingColor')}>
              {DRAWING_PALETTE.map((color) => (
                <button
                  key={color}
                  type="button"
                  className="score-drawing-color"
                  aria-label={t(COLOR_LABELS[color])}
                  aria-pressed={penColor === color}
                  onClick={() => onPenColor?.(color)}
                >
                  <span
                    style={{ backgroundColor: DRAWING_COLORS[color], color: DRAWING_COLORS[color] }}
                  />
                </button>
              ))}
            </div>
          )}
        </div>
      )}
    </div>
  );
}
