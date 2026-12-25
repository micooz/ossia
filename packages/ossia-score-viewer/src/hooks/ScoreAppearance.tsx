import { createContext, useContext, useEffect, useState } from 'react';
import type { ReactNode } from 'react';

import {
  controlsKey,
  minimapKey,
  readAppearance,
  rememberAppearance,
} from '../utils/appearanceMemory.ts';

function useFlag(key: string | null) {
  const [stored, setStored] = useState(() => ({ key, value: readAppearance(key) }));
  if (stored.key !== key) setStored({ key, value: readAppearance(key) });
  useEffect(() => {
    function sync(event: StorageEvent) {
      if (event.key === key || event.key === null) setStored({ key, value: readAppearance(key) });
    }
    window.addEventListener('storage', sync);
    return () => window.removeEventListener('storage', sync);
  }, [key]);
  return [
    stored.value,
    (value: boolean) => {
      setStored({ key, value });
      rememberAppearance(key, value);
    },
  ] as const;
}

const Appearance = createContext<{
  controls: ReturnType<typeof useFlag>;
  minimap: ReturnType<typeof useFlag>;
} | null>(null);

/** Visibility belongs to the browser, expansion belongs to the score across revisions. */
export function ScoreAppearance({
  documentId,
  children,
}: {
  documentId: string | null;
  children: ReactNode;
}) {
  const controls = useFlag(controlsKey);
  const minimap = useFlag(minimapKey(documentId));
  return <Appearance.Provider value={{ controls, minimap }}>{children}</Appearance.Provider>;
}

/** Each comparison pane inherits the document preference once and never writes it back. */
export function PaneAppearance({ children }: { children: ReactNode }) {
  const { controls, minimap: initial } = useScoreAppearance();
  const minimap = useState(initial[0]);
  return <Appearance.Provider value={{ controls, minimap }}>{children}</Appearance.Provider>;
}

/** Read shared appearance preferences from the score workspace. */
export function useScoreAppearance() {
  const appearance = useContext(Appearance);
  if (!appearance) throw new Error('Missing score appearance provider');
  return appearance;
}
