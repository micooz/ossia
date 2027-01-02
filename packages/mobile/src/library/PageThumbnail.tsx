import { FileMusic } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';

import type { Entry } from '../bridge.ts';
import { loadThumbnail } from './thumbnail.ts';

/** Defer the browser preview until its row enters the viewport. */
export function PageThumbnail({ entry }: { entry: Entry }) {
  const ref = useRef<HTMLSpanElement>(null);
  const [image, setImage] = useState<string | null>(null);
  const { id, savedAt } = entry;
  useEffect(() => {
    const controller = new AbortController();
    const observer = new IntersectionObserver(([row]) => {
      if (!row?.isIntersecting) return;
      observer.disconnect();
      void loadThumbnail({ id, savedAt }, controller.signal).then(setImage);
    });
    observer.observe(ref.current!);
    return () => {
      observer.disconnect();
      controller.abort();
    };
  }, [id, savedAt]);
  return (
    <span ref={ref} className="library-thumbnail" aria-hidden>
      {image ? <img alt="" src={'data:image/png;base64,' + image} /> : <FileMusic />}
    </span>
  );
}
