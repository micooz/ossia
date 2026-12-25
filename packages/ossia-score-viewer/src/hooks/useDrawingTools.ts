import { useEffect, useState } from 'react';

import type { DrawingColor } from '../generated/protocol.ts';
import { isEditableKeyboardTarget } from '../utils/annotationInput.ts';
import {
  DEFAULT_ERASER_SIZE,
  DEFAULT_PEN_COLOR,
  DEFAULT_PEN_SIZE,
  DRAWING_PALETTE,
  ERASER_SIZES,
  PEN_SIZES,
} from '../utils/drawing.ts';
import type { DrawingMode } from './useDrawingInput.ts';

function savedDrawingSize(key: string, sizes: number[], fallback: number) {
  try {
    const value = Number(localStorage.getItem(key));
    return sizes.includes(value) ? value : fallback;
  } catch {
    return fallback;
  }
}

/** Shared drawing preferences, modifier state and tool shortcuts. */
export function useDrawingTools(
  drawingAvailable: boolean,
  setAnnotationMode?: (enabled: boolean) => void,
) {
  const [drawingMode, setDrawingMode] = useState<DrawingMode>(null);
  const [drawingModifier, setDrawingModifier] = useState(false);
  // Virtual digitizers can report touch points on mouse-only desktops.
  const [showStylusOnly, setShowStylusOnly] = useState(
    () => matchMedia('(pointer: coarse)').matches,
  );
  const [stylusOnly, setStylusOnly] = useState(() => {
    try {
      return localStorage.getItem('ossia:stylus-only') === 'true';
    } catch {
      return false;
    }
  });
  const [penSize, setPenSize] = useState(() =>
    savedDrawingSize('ossia:pen-size', PEN_SIZES, DEFAULT_PEN_SIZE),
  );
  const [eraserSize, setEraserSize] = useState(() =>
    savedDrawingSize('ossia:eraser-size', ERASER_SIZES, DEFAULT_ERASER_SIZE),
  );
  const [penColor, setPenColor] = useState<DrawingColor>(() => {
    try {
      const value = localStorage.getItem('ossia:pen-color');
      return DRAWING_PALETTE.find((color) => color === value) ?? DEFAULT_PEN_COLOR;
    } catch {
      return DEFAULT_PEN_COLOR;
    }
  });
  useEffect(() => {
    try {
      localStorage.setItem('ossia:stylus-only', String(stylusOnly));
      localStorage.setItem('ossia:pen-size', String(penSize));
      localStorage.setItem('ossia:eraser-size', String(eraserSize));
      localStorage.setItem('ossia:pen-color', penColor);
    } catch {
      // Keep the selected settings for this session when storage is unavailable.
    }
  }, [penSize, eraserSize, penColor, stylusOnly]);
  useEffect(() => {
    const update = (event: KeyboardEvent) => setDrawingModifier(event.metaKey || event.ctrlKey);
    const clear = () => setDrawingModifier(false);
    window.addEventListener('keydown', update);
    window.addEventListener('keyup', update);
    window.addEventListener('blur', clear);
    return () => {
      window.removeEventListener('keydown', update);
      window.removeEventListener('keyup', update);
      window.removeEventListener('blur', clear);
    };
  }, []);
  useEffect(() => {
    if (!drawingAvailable) setDrawingMode(null);
  }, [drawingAvailable]);
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (
        !drawingAvailable ||
        event.defaultPrevented ||
        event.isComposing ||
        event.repeat ||
        event.metaKey ||
        event.ctrlKey ||
        event.altKey ||
        event.shiftKey ||
        document.querySelector('dialog[open]') ||
        isEditableKeyboardTarget(event.target)
      )
        return;
      const key = event.key.toLowerCase();
      if (key !== 'd' && key !== 'r') return;
      event.preventDefault();
      setAnnotationMode?.(false);
      const mode = key === 'd' ? 'pen' : 'eraser';
      setDrawingMode((current) => (current === mode ? null : mode));
    };
    document.addEventListener('keydown', onKeyDown);
    return () => document.removeEventListener('keydown', onKeyDown);
  }, [drawingAvailable, setAnnotationMode]);

  const mode = drawingAvailable ? drawingMode : null;
  const options = { drawingMode: mode, penSize, eraserSize, penColor, stylusOnly };
  return {
    options,
    setDrawingMode,
    setShowStylusOnly,
    toolbar: {
      ...options,
      drawingAvailable,
      sizingMode: mode === 'pen' && drawingModifier ? ('eraser' as const) : mode,
      onDrawingMode: (next: DrawingMode) => {
        setAnnotationMode?.(false);
        setDrawingMode(next);
      },
      showStylusOnly,
      onPenColor: setPenColor,
      onStylusOnly: setStylusOnly,
      onPenSize: setPenSize,
      onEraserSize: setEraserSize,
    },
  };
}
