import * as Popover from '@radix-ui/react-popover';
import { invoke } from '@tauri-apps/api/core';
import { ExternalLink, QrCode } from 'lucide-react';
import { useEffect, useState } from 'react';

import type { UiLanguage, UpdateSource } from '../../generated/protocol.ts';
import { useI18n } from '../../i18n.tsx';

type Copy = Record<UiLanguage, string>;
type Qr = { type: 'qrcode'; image: string; name?: Copy; hint?: Copy };
type Channel = {
  id: string;
  title: Copy;
  description?: Copy;
  startsAt?: number;
  expiresAt?: number;
} & (Qr | { type: 'link'; url: string; label: string });

const refreshInterval = 5 * 60_000;

type DirectoryCache = {
  channels?: Channel[];
  refreshAt: number;
  pending?: Promise<Channel[] | null>;
  images: Map<string, { data?: string; pending?: Promise<string> }>;
};

// The management window retains only verified entries between visits to About.
const directories: Record<UpdateSource, DirectoryCache> = {
  github: { refreshAt: 0, images: new Map() },
  ossia: { refreshAt: 0, images: new Map() },
};

function refresh(source: UpdateSource) {
  const cache = directories[source];
  if (!cache.pending) {
    cache.pending = invoke<Channel[] | null>('refresh_community_channels', { source })
      .then((next) => {
        if (next === null) return null;
        cache.channels = next;
        const paths = new Set(next.flatMap((c) => (c.type === 'qrcode' ? [c.image] : [])));
        for (const path of cache.images.keys()) if (!paths.has(path)) cache.images.delete(path);
        return next;
      })
      .finally(() => {
        cache.pending = undefined;
      });
  }
  return cache.pending;
}

function QrImage({
  channel,
  source,
  alt,
}: {
  channel: Channel & Qr;
  source: UpdateSource;
  alt: string;
}) {
  const { t } = useI18n();
  const { id, image: path } = channel;
  const images = directories[source].images;
  const [attempt, retry] = useState(0);
  const [image, setImage] = useState<string | null | undefined>(() => images.get(path)?.data);
  useEffect(() => {
    let current = true;
    const entry = images.get(path) ?? {};
    if (entry.data) {
      setImage(entry.data);
      return;
    }
    images.set(path, entry);
    entry.pending ??= invoke<string>('get_community_qrcode', { source, id })
      .then((data) => {
        entry.data = data;
        return data;
      })
      .finally(() => {
        entry.pending = undefined;
      });
    void entry.pending.then(
      (data) => {
        if (current) setImage(data);
      },
      () => {
        if (current) setImage(null);
      },
    );
    return () => {
      current = false;
    };
  }, [source, id, path, images, attempt]);
  if (image === null)
    return (
      <div className="community-qr-state" role="alert">
        {t('communityQrFailed')}
        <button
          type="button"
          className="secondary-button"
          onClick={() => {
            setImage(undefined);
            retry(attempt + 1);
          }}
        >
          {t('retry')}
        </button>
      </div>
    );
  if (!image)
    return (
      <div className="community-qr-state" role="status">
        {t('loading')}
      </div>
    );
  return (
    <img
      src={image}
      alt={alt}
      onError={() => {
        images.delete(path);
        setImage(null);
      }}
    />
  );
}

function QrButton({ channel, source }: { channel: Channel & Qr; source: UpdateSource }) {
  const { t, language } = useI18n();
  const title = (channel.name ?? channel.title)[language];
  return (
    <Popover.Root>
      <Popover.Trigger
        className="icon-button community-qr-trigger"
        aria-label={t('communityShowQr')}
      >
        <QrCode aria-hidden="true" />
      </Popover.Trigger>
      <Popover.Portal>
        <Popover.Content
          className="community-qr"
          aria-label={title}
          side="left"
          sideOffset={12}
          collisionPadding={12}
        >
          <QrImage
            key={channel.image}
            channel={channel}
            source={source}
            alt={channel.hint?.[language] ?? title}
          />
          {channel.expiresAt !== undefined && (
            <span className="setting-note">
              {t('communityExpiry', {
                date: new Date(channel.expiresAt).toLocaleString(language, {
                  year: 'numeric',
                  month: 'short',
                  day: 'numeric',
                  hour: '2-digit',
                  minute: '2-digit',
                }),
              })}
            </span>
          )}
        </Popover.Content>
      </Popover.Portal>
    </Popover.Root>
  );
}

export function CommunitySection({
  source,
  onOpenExternal,
}: {
  source?: UpdateSource;
  onOpenExternal: (url: string) => void;
}) {
  const { t, language } = useI18n();
  const [channels, setChannels] = useState<Channel[] | undefined>(() =>
    source ? directories[source].channels : undefined,
  );
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    if (!source) return;
    const cache = directories[source];
    let current = true;
    let timer: number;
    let loading = false;
    let resumePending = false;
    const visible = () => current && document.visibilityState === 'visible';

    async function load(selected: UpdateSource) {
      if (!cache.channels && !cache.pending && !cache.refreshAt) {
        try {
          const saved = await invoke<Channel[]>('get_community_channels', { source: selected });
          if (!current) return;
          cache.channels ??= saved;
          setChannels(cache.channels);
          setNow(Date.now());
        } catch {
          // First launch has no verified directory on disk.
        }
      }
      if (!visible()) return;
      if (Date.now() >= cache.refreshAt) {
        try {
          const next = await refresh(selected);
          // A hidden native window skipped the request. Resume on focus or visibility.
          if (next === null) return;
          if (current) {
            setNow(Date.now());
            setChannels(next);
          }
        } catch {
          // Retain the last verified list or built-in links while offline.
        }
        cache.refreshAt = Date.now() + refreshInterval;
      }
      if (visible())
        timer = window.setTimeout(syncRefresh, Math.max(0, cache.refreshAt - Date.now()));
    }
    function syncRefresh() {
      clearTimeout(timer);
      if (!source || !visible()) return;
      if (loading) {
        // A focus event can precede the native window's skipped-refresh reply.
        resumePending = true;
        return;
      }
      resumePending = false;
      loading = true;
      void load(source).finally(() => {
        loading = false;
        if (resumePending && visible()) syncRefresh();
      });
    }
    document.addEventListener('visibilitychange', syncRefresh);
    window.addEventListener('focus', syncRefresh);
    syncRefresh();
    return () => {
      current = false;
      clearTimeout(timer);
      document.removeEventListener('visibilitychange', syncRefresh);
      window.removeEventListener('focus', syncRefresh);
    };
  }, [source]);

  useEffect(() => {
    const sync = () => setNow(Date.now());
    const boundary = Math.min(
      ...(channels ?? [])
        .flatMap((c) => [c.startsAt ?? Infinity, c.expiresAt ?? Infinity])
        .filter((time) => time > now),
    );
    if (!Number.isFinite(boundary)) return;
    const timer = window.setTimeout(sync, Math.min(2147483647, Math.max(0, boundary - Date.now())));
    document.addEventListener('visibilitychange', sync);
    return () => {
      clearTimeout(timer);
      document.removeEventListener('visibilitychange', sync);
    };
  }, [channels, now]);

  const visible = channels?.filter(
    (c) =>
      (c.startsAt === undefined || c.startsAt <= now) &&
      (c.expiresAt === undefined || now < c.expiresAt),
  );
  if (visible?.length === 0) return null;
  function link(title: string, label: string, url: string, id: string, note?: string) {
    return (
      <div className="settings-row" key={id}>
        <div className="setting-copy">
          <span className="setting-label">{title}</span>
          {note && <span className="setting-note">{note}</span>}
        </div>
        <button
          className="text-button"
          type="button"
          disabled={!source}
          onClick={() => onOpenExternal(url)}
        >
          {label}
          <span className="update-action-icon" aria-hidden="true">
            <ExternalLink />
          </span>
        </button>
      </div>
    );
  }
  return (
    <section className="settings-group" aria-labelledby="community-title">
      <h2 id="community-title" className="settings-group-title">
        {t('communityTitle')}
      </h2>
      <div className="settings-list">
        {visible ? (
          visible.map((c) =>
            c.type === 'link' ? (
              link(c.title[language], c.label, c.url, c.id, c.description?.[language])
            ) : (
              <div className="settings-row" key={c.id}>
                <div className="setting-copy">
                  <span className="setting-label">{c.title[language]}</span>
                  {c.description && <span className="setting-note">{c.description[language]}</span>}
                </div>
                {source && <QrButton channel={c} source={source} />}
              </div>
            ),
          )
        ) : (
          <>
            {link(
              t('communityWebsite'),
              'https://ossia.apporz.com',
              'https://ossia.apporz.com/',
              'website',
            )}
            {link(t('community'), 'GitHub', 'https://github.com/micooz/ossia', 'github')}
          </>
        )}
      </div>
    </section>
  );
}
