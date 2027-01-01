import type { StoredScoreView } from '@ossia/viewer/hooks/useScoreViewMemory.ts';
import { BASE_PAGE_WIDTH, PAGE_GAP, clampZoom } from '@ossia/viewer/utils/scoreLayout.ts';
import type { TempoPreferences } from '@ossia/viewer/utils/tempoMemory.ts';

type Display = Pick<StoredScoreView, 'layout' | 'zoom'>;

/** Only practice choices travel with the library. */
export function practiceTempo({ rate, bpm, accents }: TempoPreferences) {
  return { rate, bpm, accents };
}

/** The long axis counts page strides so a horizontal offset never pushes a vertical score sideways. */
function stride({ layout, zoom }: Display) {
  const width = (BASE_PAGE_WIDTH * (zoom ?? 100)) / 100;
  return (layout === 'horizontal' ? width : width * Math.SQRT2) + PAGE_GAP;
}

/** Use the viewer's default paper ratio as an estimate before SVG geometry is available. */
export function readingPosition(view: StoredScoreView) {
  const [across, along] = view.layout === 'horizontal' ? [view.y, view.x] : [view.x, view.y];
  return { x: across / (view.zoom ?? 100), y: along / stride(view) };
}

/** Reproject a library position after the browser has fitted its first sheet. */
export function panAt(position: Partial<StoredScoreView>, screen: Display) {
  const across = (position.x ?? 0) * (screen.zoom ?? 100);
  const along = (position.y ?? 0) * stride(screen);
  return screen.layout === 'horizontal' ? { x: along, y: across } : { x: across, y: along };
}

function displaySettings(value: Partial<StoredScoreView> | null): Display | null {
  if (!value || typeof value !== 'object' || Array.isArray(value)) return null;
  return {
    layout: value.layout === 'horizontal' ? 'horizontal' : 'vertical',
    zoom:
      typeof value.zoom === 'number' && Number.isFinite(value.zoom)
        ? clampZoom(value.zoom, 1)
        : 100,
  };
}

function audio({
  scoreVolume,
  volume,
  scoreVolumeBeforeMute,
  volumeBeforeMute,
  visual,
}: Partial<TempoPreferences>) {
  return { scoreVolume, volume, scoreVolumeBeforeMute, volumeBeforeMute, visual };
}

function read(key: string) {
  try {
    return JSON.parse(localStorage.getItem(key) ?? 'null');
  } catch {
    return null;
  }
}

function write(key: string, value: unknown) {
  try {
    localStorage.setItem(key, JSON.stringify(value));
  } catch {
    // A browser with storage disabled can still save practice changes to the library.
  }
}

/** Keep browser preferences separate from legacy keys that can seed missing library records. */
export function deviceMemory(
  names: Record<'tempo' | 'view' | 'minimap', string>,
  saved: {
    tempo?: Partial<TempoPreferences>;
    view?: Partial<StoredScoreView>;
    minimap?: boolean;
  },
) {
  const audioKey = names.tempo + ':device';
  const displayKey = names.view + ':device';
  const oldView = saved.view?.layout ? saved.view : read(names.view);
  const display = displaySettings(read(displayKey)) ?? displaySettings(oldView);
  const levels = audio(
    read(audioKey) ?? (saved.tempo?.volume !== undefined ? saved.tempo : (read(names.tempo) ?? {})),
  );
  const minimap = read(names.minimap) ?? saved.minimap;
  if (display) write(displayKey, display);
  write(audioKey, levels);
  if (typeof minimap === 'boolean') write(names.minimap, minimap);

  const view = saved.view;
  const position = view?.layout
    ? readingPosition({
        layout: view.layout,
        zoom: clampZoom(view.zoom ?? 100, 1),
        x: view.x ?? 0,
        y: view.y ?? 0,
      })
    : view;
  return {
    tempo: { ...saved.tempo, ...levels },
    minimap,
    view: display ? { ...display, ...panAt(position ?? {}, display) } : undefined,
    pendingPosition: display ? undefined : position,
    saveTempo(value: TempoPreferences) {
      write(audioKey, audio(value));
      return practiceTempo(value);
    },
    saveView(value: StoredScoreView) {
      write(displayKey, { layout: value.layout, zoom: value.zoom });
      return readingPosition(value);
    },
    saveMinimap(value: boolean) {
      write(names.minimap, value);
    },
  };
}
