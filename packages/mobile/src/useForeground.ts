import { useEffect, useEffectEvent } from 'react';

/** Resume tasks when the app is visible and its connection may have changed. */
export function useForeground(callback: () => void) {
  const resume = useEffectEvent(callback);
  useEffect(() => {
    const wake = () => {
      if (!document.hidden) resume();
    };
    document.addEventListener('visibilitychange', wake);
    window.addEventListener('online', wake);
    return () => {
      document.removeEventListener('visibilitychange', wake);
      window.removeEventListener('online', wake);
    };
  }, []);
}
