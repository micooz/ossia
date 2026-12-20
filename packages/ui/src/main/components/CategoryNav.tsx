import { useEffect, useRef, useState, type MutableRefObject, type ReactNode } from 'react';

export interface CategoryNavItem<T extends string> {
  id: T;
  label: string;
}

/** Sticky horizontal section navigation that tracks and scrolls to page groups. */
export function CategoryNav<T extends string>({
  items,
  sections,
  label,
  toolbarClassName,
  navClassName,
  actions,
}: {
  items: readonly CategoryNavItem<T>[];
  sections: MutableRefObject<Partial<Record<T, HTMLElement | null>>>;
  label: string;
  toolbarClassName?: string;
  navClassName?: string;
  actions?: ReactNode;
}) {
  const [active, setActive] = useState<T | undefined>(() => items[0]?.id);
  const navRef = useRef<HTMLElement>(null);
  const scrollTarget = useRef<T | null>(null);
  const scrollTimer = useRef<number | undefined>(undefined);
  const idsKey = items.map((item) => item.id).join('\0');
  const labelsKey = items.map((item) => item.label).join('\0');

  const resolvedActive = active && items.some((item) => item.id === active) ? active : items[0]?.id;

  useEffect(() => {
    const nav = navRef.current;
    const current = nav?.querySelector<HTMLElement>('[aria-current="location"]');
    if (!nav || !current) return;
    const reveal = () => {
      const bounds = nav.getBoundingClientRect();
      const item = current.getBoundingClientRect();
      const offset =
        item.left < bounds.left ? item.left - bounds.left : Math.max(0, item.right - bounds.right);
      if (offset) nav.scrollLeft += offset;
    };
    reveal();
    const observer = new ResizeObserver(reveal);
    observer.observe(nav);
    observer.observe(current);
    return () => observer.disconnect();
  }, [resolvedActive, idsKey, labelsKey]);

  useEffect(() => {
    const container = items
      .map((item) => sections.current[item.id])
      .find((node): node is HTMLElement => node != null)
      ?.closest('.page-content');
    if (!container || items.length === 0) return;
    const ids = items.map((item) => item.id);
    const update = () => {
      if (scrollTarget.current) {
        window.clearTimeout(scrollTimer.current);
        scrollTimer.current = window.setTimeout(() => {
          scrollTarget.current = null;
        }, 150);
        return;
      }
      if (
        container.scrollHeight > container.clientHeight + 2 &&
        container.scrollHeight - container.scrollTop - container.clientHeight < 2
      ) {
        const last = ids[ids.length - 1];
        if (last) setActive(last);
        return;
      }
      const top = container.getBoundingClientRect().top;
      let current = ids[0];
      for (const id of ids) {
        const node = sections.current[id];
        if (
          node &&
          node.getBoundingClientRect().top <=
            top + parseFloat(getComputedStyle(node).scrollMarginTop) + 2
        )
          current = id;
      }
      if (current) setActive(current);
    };
    const interrupt = () => {
      scrollTarget.current = null;
      window.clearTimeout(scrollTimer.current);
    };
    update();
    container.addEventListener('wheel', interrupt, { passive: true });
    container.addEventListener('touchstart', interrupt, { passive: true });
    container.addEventListener('keydown', interrupt);
    container.addEventListener('scroll', update, { passive: true });
    return () => {
      container.removeEventListener('scroll', update);
      container.removeEventListener('wheel', interrupt);
      container.removeEventListener('touchstart', interrupt);
      container.removeEventListener('keydown', interrupt);
      window.clearTimeout(scrollTimer.current);
    };
  }, [idsKey]);

  return (
    <div className={toolbarClassName ? `category-toolbar ${toolbarClassName}` : 'category-toolbar'}>
      <nav
        ref={navRef}
        className={navClassName ? `category-nav ${navClassName}` : 'category-nav'}
        aria-label={label}
      >
        {items.map((item) => (
          <button
            key={item.id}
            type="button"
            aria-current={resolvedActive === item.id ? 'location' : undefined}
            onClick={() => {
              const smooth = !window.matchMedia('(prefers-reduced-motion: reduce)').matches;
              setActive(item.id);
              scrollTarget.current = item.id;
              window.clearTimeout(scrollTimer.current);
              scrollTimer.current = window.setTimeout(
                () => {
                  scrollTarget.current = null;
                },
                smooth ? 1000 : 80,
              );
              sections.current[item.id]?.scrollIntoView({
                behavior: smooth ? 'smooth' : 'auto',
                block: 'start',
              });
            }}
          >
            {item.label}
          </button>
        ))}
      </nav>
      {actions}
    </div>
  );
}
