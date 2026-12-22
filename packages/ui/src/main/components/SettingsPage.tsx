import type {
  ManagementPreferences,
  StartupAction,
  StorageCacheLimit,
  StorageCleanupReport,
  StorageStatus,
  TrayClickAction,
  UiLanguage,
  UiTheme,
} from '../../generated/protocol.ts';
import { useI18n } from '../../i18n.tsx';
import { Segmented, formatBytes } from './ui.tsx';

export function SettingsPage({
  native,
  preferences,
  busy,
  platform,
  onTheme,
  onLanguage,
  onStartup,
  onTrayClick,
  onAutostart,
  onStorageLimit,
  onCleanup,
  onOpenLogs,
  exportingLogs,
  onExportLogs,
  onAutoCleanup,
  onLanAccess,
  onLanScoreCopy,
  pendingLanAccess,
  onConfirmLanAccess,
  onCancelLanAccess,
  accessUrl,
  runtimeRunning,
  storage,
  storageBusy,
  storageResult,
}: {
  native: boolean;
  preferences: ManagementPreferences | null;
  busy: boolean;
  platform: string;
  onTheme: (theme: UiTheme) => void;
  onLanguage: (language: UiLanguage) => void;
  onStartup: (action: StartupAction) => void;
  onTrayClick: (action: TrayClickAction) => void;
  onAutostart: (enabled: boolean) => void;
  onStorageLimit: (limit: StorageCacheLimit) => void;
  onCleanup: () => void;
  onOpenLogs: () => void;
  exportingLogs: boolean;
  onExportLogs: () => void;
  onAutoCleanup: (enabled: boolean) => void;
  onLanScoreCopy: (enabled: boolean) => void;
  onLanAccess: (enabled: boolean) => void;
  pendingLanAccess: boolean | null;
  onConfirmLanAccess: () => void;
  onCancelLanAccess: () => void;
  accessUrl: string | null;
  runtimeRunning: boolean;
  storage: StorageStatus | null;
  storageBusy: boolean;
  storageResult: StorageCleanupReport | null;
}) {
  const { language, t } = useI18n();
  const disabled = !native || !preferences || busy;
  const trayEditable = preferences?.trayClickActionEditable ?? platform !== 'linux';
  const autostartEditable = preferences?.launchAtLoginEditable ?? false;

  return (
    <section className="page-section settings-page" aria-labelledby="general-title">
      <h1 id="general-title">{t('general')}</h1>
      <div className="settings-groups">
        <section className="settings-group" aria-labelledby="appearance-title">
          <h2 className="settings-group-title" id="appearance-title">
            {t('appearance')}
          </h2>
          <div className="settings-list">
            <div className="settings-row">
              <span className="setting-label">{t('theme')}</span>
              <Segmented
                ariaLabel={t('theme')}
                value={preferences?.theme ?? 'system'}
                disabled={disabled}
                options={[
                  { value: 'system', label: t('system') },
                  { value: 'light', label: t('light') },
                  { value: 'dark', label: t('dark') },
                ]}
                onChange={(value) => onTheme(value as UiTheme)}
              />
            </div>
            <label className="settings-row">
              <span className="setting-label">{t('language')}</span>
              <select
                className="settings-select"
                value={language}
                disabled={disabled}
                onChange={(event) => onLanguage(event.target.value as UiLanguage)}
              >
                <option value="en-US">English</option>
                <option value="zh-CN">简体中文</option>
              </select>
            </label>
          </div>
        </section>
        <section className="settings-group" aria-labelledby="behavior-title">
          <h2 className="settings-group-title" id="behavior-title">
            {t('behavior')}
          </h2>
          <div className="settings-list">
            <div className="settings-row">
              <span className="setting-label">{t('startupAction')}</span>
              <Segmented
                ariaLabel={t('startupAction')}
                value={preferences?.startupAction ?? 'window'}
                disabled={disabled}
                options={[
                  { value: 'window', label: t('startupWindow') },
                  { value: 'tray', label: t('startupTray') },
                ]}
                onChange={(value) => onStartup(value as StartupAction)}
              />
            </div>
            <div className="settings-row" data-unavailable={!trayEditable || undefined}>
              <div className="setting-copy">
                <span className="setting-label">{t('trayClickAction')}</span>
                <span className="setting-note">
                  {t('closeToTrayNote')} {t('quitStopsRuntime')}
                </span>
                {platform === 'linux' && (
                  <span className="setting-note">{t('trayLinuxUnsupported')}</span>
                )}
              </div>
              <Segmented
                ariaLabel={t('trayClickAction')}
                value={preferences?.trayClickAction ?? 'menu'}
                disabled={disabled || !trayEditable}
                options={[
                  { value: 'menu', label: t('trayMenu') },
                  { value: 'window', label: t('trayWindow') },
                ]}
                onChange={(value) => onTrayClick(value as TrayClickAction)}
              />
            </div>
            <div className="settings-row">
              <div className="setting-copy">
                <span className="setting-label">{t('launchAtLogin')}</span>
                {preferences && !autostartEditable && (
                  <span className="setting-note">{t('launchAtLoginDebug')}</span>
                )}
              </div>
              <button
                className="switch"
                type="button"
                role="switch"
                aria-checked={preferences?.launchAtLogin ?? false}
                disabled={disabled || !autostartEditable}
                data-unavailable={!autostartEditable || undefined}
                onClick={() => onAutostart(!preferences?.launchAtLogin)}
              >
                <span />
              </button>
            </div>
            <div className="settings-row">
              <div className="setting-copy">
                <span className="setting-label">{t('lanAccess')}</span>
                <span className="setting-note">{t('lanAccessNote')}</span>
                {preferences?.lanAccess && (
                  <span className="setting-note">
                    {accessUrl ? <code>{accessUrl}</code> : t('lanAccessRequiresService')}
                  </span>
                )}
              </div>
              <button
                className="switch"
                type="button"
                role="switch"
                aria-label={t('lanAccess')}
                aria-checked={preferences?.lanAccess ?? false}
                disabled={disabled}
                onClick={() => onLanAccess(!(preferences?.lanAccess ?? false))}
              >
                <span />
              </button>
            </div>
            <div className="settings-row">
              <div className="setting-copy">
                <span className="setting-label">{t('allowLanScoreCopy')}</span>
                <span className="setting-note">{t('allowLanScoreCopyNote')}</span>
              </div>
              <button
                className="switch"
                type="button"
                role="switch"
                aria-label={t('allowLanScoreCopy')}
                aria-checked={preferences?.allowLanScoreCopy ?? false}
                disabled={disabled}
                onClick={() => onLanScoreCopy(!preferences?.allowLanScoreCopy)}
              >
                <span />
              </button>
            </div>
          </div>
          {pendingLanAccess !== null && (
            <div
              className={`confirm-card settings-lan-confirm${pendingLanAccess ? ' is-enabling' : ''}`}
              role="alertdialog"
              aria-labelledby="lan-confirm-title"
            >
              <strong id="lan-confirm-title">
                {t(pendingLanAccess ? 'lanEnableTitle' : 'lanDisableTitle')}
              </strong>
              <p>
                {pendingLanAccess
                  ? t(runtimeRunning ? 'lanRestartBody' : 'lanEnableBody')
                  : t(runtimeRunning ? 'lanDisableRestartBody' : 'lanDisableBody')}
              </p>
              <div className="action-row">
                <button type="button" onClick={onCancelLanAccess}>
                  {t('cancel')}
                </button>
                <button
                  className={pendingLanAccess ? 'primary' : 'danger'}
                  type="button"
                  disabled={disabled}
                  onClick={onConfirmLanAccess}
                >
                  {t(pendingLanAccess ? 'lanApply' : 'lanDisableAction')}
                </button>
              </div>
            </div>
          )}
        </section>
        <section className="settings-group" aria-labelledby="storage-title">
          <h2 className="settings-group-title" id="storage-title">
            {t('storage')}
          </h2>
          <div className="settings-list">
            <div className="settings-row">
              <div className="setting-copy">
                <span className="setting-label">{t('storageUsage')}</span>
                <span className="setting-note">
                  {storage
                    ? `${t('storageSummary', {
                        core: formatBytes(storage.coreBytes),
                        cache: formatBytes(storage.cacheBytes),
                        transient: formatBytes(storage.transientBytes),
                      })}${storage.soundsBytes > 0 ? ` · ${t('sounds')} ${formatBytes(storage.soundsBytes)}` : ''}`
                    : runtimeRunning
                      ? t('loading')
                      : t('storageServiceRequired')}
                </span>
                {storage && (
                  <span className="setting-note">
                    {t('storageRecords', {
                      jobs: storage.jobCount,
                      renders: storage.renderCount,
                    })}
                  </span>
                )}
                {storage?.coreWarning && (
                  <span className="setting-note" data-tone="warn">
                    {t('storageCoreWarning')}
                  </span>
                )}
              </div>
            </div>
            <div className="settings-row">
              <div className="setting-copy">
                <span className="setting-label">{t('storageCacheLimit')}</span>
                <span className="setting-note">{t('storageNeverDelete')}</span>
              </div>
              <Segmented
                ariaLabel={t('storageCacheLimit')}
                value={preferences?.storageCacheLimit ?? 'gib1'}
                disabled={disabled}
                options={[
                  { value: 'mib512', label: '512 MiB' },
                  { value: 'gib1', label: '1 GiB' },
                  { value: 'gib3', label: '3 GiB' },
                  { value: 'gib10', label: '10 GiB' },
                ]}
                onChange={(value) => onStorageLimit(value as StorageCacheLimit)}
              />
            </div>
            <div className="settings-row">
              <div className="setting-copy">
                <span className="setting-label">{t('storageCleanup')}</span>
                <span className="setting-note">
                  {!runtimeRunning
                    ? t('storageServiceRequired')
                    : storage && !storage.idle
                      ? t('storageBusyTasks')
                      : storageResult
                        ? t('storageCleanupCompleted')
                        : preferences?.storageAutoCleanup === false
                          ? t('storageAutoCleanupOff')
                          : t('storageCleanupNote')}
                </span>
              </div>
              <div className="storage-actions">
                <div className="action-row">
                  <button
                    className="text-action"
                    type="button"
                    disabled={disabled || !runtimeRunning || !storage?.idle || storageBusy}
                    onClick={onCleanup}
                  >
                    {storageBusy ? t('working') : t('storageCleanupAction')}
                  </button>
                </div>
                <button
                  className="switch"
                  type="button"
                  role="switch"
                  aria-label={t('storageCleanup')}
                  aria-checked={preferences?.storageAutoCleanup ?? true}
                  disabled={disabled}
                  onClick={() => onAutoCleanup(!(preferences?.storageAutoCleanup ?? true))}
                >
                  <span />
                </button>
              </div>
            </div>
          </div>
        </section>
        <section className="settings-group" aria-labelledby="logs-title">
          <h2 className="settings-group-title" id="logs-title">
            {t('logs')}
          </h2>
          <div className="settings-list">
            <div className="settings-row">
              <div className="setting-copy">
                <span className="setting-label">{t('diagnosticLogs')}</span>
                <span className="setting-note">{t('diagnosticLogsDescription')}</span>
              </div>
              <button
                className="secondary-button"
                type="button"
                disabled={!native}
                onClick={onOpenLogs}
              >
                {t('openLogDirectory')}
              </button>
            </div>
            <div className="settings-row">
              <div className="setting-copy">
                <span className="setting-label">{t('diagnosticsArchive')}</span>
                <span className="setting-note">{t('diagnosticsArchiveDescription')}</span>
              </div>
              <button
                className="secondary-button"
                type="button"
                disabled={!native || exportingLogs}
                onClick={onExportLogs}
              >
                {exportingLogs ? t('working') : t('exportDiagnostics')}
              </button>
            </div>
          </div>
        </section>
      </div>
    </section>
  );
}
